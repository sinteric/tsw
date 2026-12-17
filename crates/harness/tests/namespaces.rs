use tsw::World;
use wasmparser::{Parser, Payload, TypeRef};

const SRC: &str = "declare namespace ui {
  function scale(k: i64): i64;
  function same<T>(v: T): T;
  function load(k: i64): Promise<i64>;
}
declare namespace app {
  function scale(k: i64): i64;
}
declare function scale(k: i64): i64;

export function f(k: i64): i64 {
  return ui.scale(k) + app.scale(k) * 10 + scale(k) * 100 + ui.same(k) * 1000;
}

export async function g(k: i64): Promise<i64> {
  const v = await ui.load(k);
  return v + app.scale(1);
}
";

fn imports(wasm: &[u8]) -> Vec<(String, String)> {
    let mut out = vec![];
    for p in Parser::new(0).parse_all(wasm) {
        if let Payload::ImportSection(r) = p.expect("parses") {
            for i in r.into_imports() {
                let i = i.expect("import");
                if let TypeRef::Func(_) = i.ty {
                    out.push((i.module.to_owned(), i.name.to_owned()));
                }
            }
        }
    }
    out
}

fn fails(r: Result<tsw::Output, tsw::CompileError>, why: &str) -> tsw::CompileError {
    match r {
        Ok(_) => panic!("compiled, but {why}"),
        Err(e) => e,
    }
}

fn compiled() -> tsw::Output {
    tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"))
}

#[test]
fn each_namespace_imports_from_its_own_module() {
    let got = imports(&compiled().wasm);
    for want in [
        ("ui", "scale"),
        ("ui", "same<i64>"),
        ("ui", "load"),
        ("ui", "[result]load"),
        ("app", "scale"),
        ("host", "scale"),
    ] {
        assert!(
            got.iter().any(|(m, n)| (m.as_str(), n.as_str()) == want),
            "no import {want:?} in {got:?}"
        );
    }
}

#[test]
fn the_interface_names_functions_by_namespace() {
    let out = compiled();
    for n in [
        "ui.scale",
        "ui.same<i64>",
        "ui.load",
        "[result]ui.load",
        "app.scale",
        "scale",
    ] {
        assert!(
            out.interface.import(n).is_some(),
            "no `{n}` in the interface"
        );
    }
}

fn on_wasmtime(wasm: &[u8], k: i64) -> i64 {
    use wasmtime::{Engine, Linker, Module, Store};
    let engine = Engine::default();
    let module = Module::new(&engine, wasm).expect("valid module");
    let mut store = Store::new(&engine, ());
    let mut l = Linker::new(&engine);
    l.func_wrap("ui", "scale", |k: i64| k * 2).expect("ui");
    l.func_wrap("ui", "same<i64>", |k: i64| k).expect("same");
    l.func_wrap("ui", "load", |_k: i64| 0i32).expect("load");
    l.func_wrap("ui", "[result]load", || 0i64).expect("result");
    l.func_wrap("app", "scale", |k: i64| k * 3).expect("app");
    l.func_wrap("host", "scale", |k: i64| k * 5).expect("host");
    let inst = l.instantiate(&mut store, &module).expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&mut store, "f")
        .expect("export f");
    f.call(&mut store, k).expect("runs")
}

fn on_wasmi(wasm: &[u8], k: i64) -> i64 {
    use wasmi::{Engine, Linker, Module, Store};
    let engine = Engine::default();
    let module = Module::new(&engine, wasm).expect("valid module");
    let mut store = Store::new(&engine, ());
    let mut l = Linker::<()>::new(&engine);
    l.func_wrap("ui", "scale", |k: i64| k * 2).expect("ui");
    l.func_wrap("ui", "same<i64>", |k: i64| k).expect("same");
    l.func_wrap("ui", "load", |_k: i64| 0i32).expect("load");
    l.func_wrap("ui", "[result]load", || 0i64).expect("result");
    l.func_wrap("app", "scale", |k: i64| k * 3).expect("app");
    l.func_wrap("host", "scale", |k: i64| k * 5).expect("host");
    let inst = l
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&store, "f")
        .expect("export f");
    f.call(&mut store, k).expect("runs")
}

#[test]
fn the_same_name_in_two_namespaces_calls_two_functions() {
    let w = compiled().wasm;
    let want = 7 * 2 + 7 * 3 * 10 + 7 * 5 * 100 + 7 * 1000;
    assert_eq!(on_wasmtime(&w, 7), want);
    assert_eq!(on_wasmi(&w, 7), want);
}

const WORLD: &str = "world app {
  import ui: interface {
    scale: func(k: s64) -> s64;
    same<T>: func(v: T) -> T;
    load: async func(k: s64) -> s64;
  }
  import app: interface {
    scale: func(k: s64) -> s64;
  }
  import scale: func(k: s64) -> s64;
  export f: func(k: s64) -> s64;
  export g: async func(k: s64) -> s64;
}";

#[test]
fn a_world_interface_is_a_namespace() {
    let w = World::parse(WORLD).expect("parses");
    assert!(w.import("ui.scale").is_some());
    assert!(w.import("app.scale").is_some());
    tsw::compile_for(SRC, &w).unwrap_or_else(|e| panic!("fits the world: {e}"));
    assert_eq!(
        w.declarations(),
        "declare function scale(k: i64): i64;\n\
         declare namespace ui {\n  \
         function scale(k: i64): i64;\n  \
         function same<T>(v: T): T;\n  \
         function load(k: i64): Promise<i64>;\n\
         }\n\
         declare namespace app {\n  \
         function scale(k: i64): i64;\n\
         }\n"
    );
    let decls = format!(
        "{}\nexport function f(k: i64): i64 {{\n  return ui.scale(k) + app.scale(k);\n}}\n\nexport async function g(k: i64): Promise<i64> {{\n  return await ui.load(k);\n}}\n",
        w.declarations()
    );
    tsw::compile_for(&decls, &w).unwrap_or_else(|e| panic!("printed declarations: {e}"));
}

#[test]
fn the_world_checks_namespaced_functions() {
    let w = World::parse(WORLD).expect("parses");
    let missing = SRC
        .replace(
            "function scale(k: i64): i64;\n  function same",
            "function scal(k: i64): i64;\n  function same",
        )
        .replace("ui.scale(k)", "ui.scal(k)");
    let e = fails(
        tsw::compile_for(&missing, &w),
        "ui.scal is not in the world",
    );
    assert_eq!(e.rule, Some("host-from-world"), "{e}");
    assert!(e.msg.contains("`ui.scal`"), "{e}");
    let wrong = SRC
        .replace(
            "declare namespace app {\n  function scale(k: i64): i64;",
            "declare namespace app {\n  function scale(k: i64): f64;",
        )
        .replace("app.scale(k) * 10", "toI64(app.scale(k)) * 10")
        .replace("v + app.scale(1)", "v + toI64(app.scale(1))");
    let e = fails(tsw::compile_for(&wrong, &w), "app.scale has another shape");
    assert_eq!(e.rule, Some("host-from-world"), "{e}");
    let fix = e.fix.expect("a fix");
    assert_eq!(fix.text, "function scale(k: i64): i64;");
}

#[test]
fn namespaces_hold_only_host_functions() {
    for src in [
        "namespace ui {\n  function scale(k: i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return ui.scale(k);\n}\n",
        "declare namespace ui {\n  class Node {}\n}\n\nexport function f(k: i64): i64 {\n  return k;\n}\n",
        "declare namespace ui {\n  const n: i64;\n}\n\nexport function f(k: i64): i64 {\n  return k;\n}\n",
    ] {
        match tsw::compile(src) {
            Ok(_) => panic!("compiled:\n{src}"),
            Err(e) => assert_eq!(e.rule, Some("namespace-for-host"), "{src}: {e}"),
        }
    }
}

#[test]
fn a_namespace_name_is_taken() {
    let src = "declare namespace ui {\n  function scale(k: i64): i64;\n}\n\nfunction ui(k: i64): i64 {\n  return k;\n}\n\nexport function f(k: i64): i64 {\n  return ui.scale(k) + ui(k);\n}\n";
    let e = fails(tsw::compile(src), "ui is defined twice");
    assert!(e.msg.contains("already defined"), "{e}");
    let src = "declare namespace ui {\n  function scale(k: i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return ui.scal(k);\n}\n";
    let e = fails(tsw::compile(src), "no ui.scal");
    assert!(e.msg.contains("`ui.scal`"), "{e}");
}

#[test]
fn namespaces_merge_and_reach_closures_and_files() {
    let src = "declare namespace ui {\n  function scale(k: i64): i64;\n}\ndeclare namespace ui {\n  function each(f: (v: i64) => i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return ui.each((v) => ui.scale(v) + k);\n}\n";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    wasmparser::validate(&out.wasm).expect("validates");
    let got = imports(&out.wasm);
    assert!(got.contains(&("ui".into(), "each".into())), "{got:?}");
    let files = [
        (
            "main.ts",
            "import { ui } from \"./ui.ts\";\n\nexport function f(k: i64): i64 {\n  return ui.scale(k);\n}\n",
        ),
        (
            "ui.ts",
            "export declare namespace ui {\n  function scale(k: i64): i64;\n}\n",
        ),
    ];
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, s)| s.to_string())
    };
    let out = tsw::compile_files("main.ts", &read).unwrap_or_else(|e| panic!("files: {e}"));
    assert!(imports(&out.wasm).contains(&("ui".into(), "scale".into())));
}
