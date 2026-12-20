use tsw::World;
use wasmparser::{Parser, Payload, TypeRef};

const SRC: &str = "declare namespace calc {
  function scale(k: i64): i64;
  function same<T>(v: T): T;
  function load(k: i64): Promise<i64>;
}
declare namespace app {
  function scale(k: i64): i64;
}
declare function scale(k: i64): i64;

export function f(k: i64): i64 {
  return calc.scale(k) + app.scale(k) * 10 + scale(k) * 100 + calc.same(k) * 1000;
}

export async function g(k: i64): Promise<i64> {
  const v = await calc.load(k);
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
        ("calc", "scale"),
        ("calc", "same<i64>"),
        ("calc", "load"),
        ("calc", "[result]load"),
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
        "calc.scale",
        "calc.same<i64>",
        "calc.load",
        "[result]calc.load",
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
    l.func_wrap("calc", "scale", |k: i64| k * 2).expect("calc");
    l.func_wrap("calc", "same<i64>", |k: i64| k).expect("same");
    l.func_wrap("calc", "load", |_k: i64| 0i32).expect("load");
    l.func_wrap("calc", "[result]load", || 0i64)
        .expect("result");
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
    l.func_wrap("calc", "scale", |k: i64| k * 2).expect("calc");
    l.func_wrap("calc", "same<i64>", |k: i64| k).expect("same");
    l.func_wrap("calc", "load", |_k: i64| 0i32).expect("load");
    l.func_wrap("calc", "[result]load", || 0i64)
        .expect("result");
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
  import calc: interface {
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
    assert!(w.import("calc.scale").is_some());
    assert!(w.import("app.scale").is_some());
    let body = &SRC[SRC.find("export ").expect("an export")..];
    tsw::compile_for(body, &w).unwrap_or_else(|e| panic!("fits the world: {e}"));
    assert_eq!(
        w.declarations(),
        "declare function scale(k: i64): i64;\n\
         declare namespace calc {\n  \
         function scale(k: i64): i64;\n  \
         function same<T>(v: T): T;\n  \
         function load(k: i64): Promise<i64>;\n\
         }\n\
         declare namespace app {\n  \
         function scale(k: i64): i64;\n\
         }\n\
         export declare function f(a: i64): i64;\n\
         export declare function g(a: i64): Promise<i64>;\n"
    );
    let again = World::from_declarations(&w.declarations()).expect("reads back");
    assert_eq!(again.declarations(), w.declarations());
}

#[test]
fn the_world_checks_namespaced_functions() {
    let w = World::parse(WORLD).expect("parses");
    let missing = "declare namespace calc {\n  function scal(k: i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return calc.scal(k);\n}\n";
    let e = fails(
        tsw::compile_for(missing, &w),
        "calc.scal is not in the world",
    );
    assert_eq!(e.rule, Some("host-from-world"), "{e}");
    assert!(e.msg.contains("`calc.scal`"), "{e}");
    let again = "declare namespace app {\n  function scale(k: i64): f64;\n}\n\nexport function f(k: i64): i64 {\n  return k;\n}\n";
    let e = fails(tsw::compile_for(again, &w), "app.scale is the world's");
    assert_eq!(e.rule, Some("host-from-world"), "{e}");
    assert!(
        e.msg.contains("already declares function `app.scale`"),
        "{e}"
    );
    let fix = e.fix.expect("a fix");
    assert_eq!(fix.text, "");
}

#[test]
fn namespaces_hold_only_host_functions() {
    for src in [
        "namespace calc {\n  function scale(k: i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return calc.scale(k);\n}\n",
        "declare namespace calc {\n  class Node {}\n}\n\nexport function f(k: i64): i64 {\n  return k;\n}\n",
        "declare namespace calc {\n  const n: i64;\n}\n\nexport function f(k: i64): i64 {\n  return k;\n}\n",
    ] {
        match tsw::compile(src) {
            Ok(_) => panic!("compiled:\n{src}"),
            Err(e) => assert_eq!(e.rule, Some("namespace-for-host"), "{src}: {e}"),
        }
    }
}

#[test]
fn a_namespace_name_is_taken() {
    let src = "declare namespace calc {\n  function scale(k: i64): i64;\n}\n\nfunction calc(k: i64): i64 {\n  return k;\n}\n\nexport function f(k: i64): i64 {\n  return calc.scale(k) + calc(k);\n}\n";
    let e = fails(tsw::compile(src), "calc is defined twice");
    assert!(e.msg.contains("already defined"), "{e}");
    let src = "declare namespace calc {\n  function scale(k: i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return calc.scal(k);\n}\n";
    let e = fails(tsw::compile(src), "no calc.scal");
    assert!(e.msg.contains("`calc.scal`"), "{e}");
}

#[test]
fn namespaces_merge_and_reach_closures_and_files() {
    let src = "declare namespace calc {\n  function scale(k: i64): i64;\n}\ndeclare namespace calc {\n  function each(f: (v: i64) => i64): i64;\n}\n\nexport function f(k: i64): i64 {\n  return calc.each((v) => calc.scale(v) + k);\n}\n";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    wasmparser::validate(&out.wasm).expect("validates");
    let got = imports(&out.wasm);
    assert!(got.contains(&("calc".into(), "each".into())), "{got:?}");
    let files = [
        (
            "main.ts",
            "import { calc } from \"./calc.ts\";\n\nexport function f(k: i64): i64 {\n  return calc.scale(k);\n}\n",
        ),
        (
            "calc.ts",
            "export declare namespace calc {\n  function scale(k: i64): i64;\n}\n",
        ),
    ];
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, s)| s.to_string())
    };
    let out = tsw::compile_files("main.ts", &read).unwrap_or_else(|e| panic!("files: {e}"));
    assert!(imports(&out.wasm).contains(&("calc".into(), "scale".into())));
}
