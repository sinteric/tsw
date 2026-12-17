use tsw::{DEPTH_GLOBAL, Options, SITE_GLOBAL, STACK_GLOBAL, STACK_SLOTS, TrapKind, TrapSite};

struct Stopped {
    engine: &'static str,
    site: Option<TrapSite>,
    stack: Vec<TrapSite>,
    depth_after_return: Option<i32>,
}

fn with_stack(src: &str) -> Vec<u8> {
    let opts = Options {
        call_stack: true,
        ..Options::default()
    };
    tsw::compile_with(src, &opts).expect("compiles").wasm
}

fn on_wasmtime(wasm: &[u8], arg: i64, from: i32) -> Stopped {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmtime::Store::new(&engine, ());
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiates");
    let global = |store: &mut wasmtime::Store<()>, name: &str| {
        inst.get_global(&mut *store, name)
            .expect("exports the global")
    };
    let depth = global(&mut store, DEPTH_GLOBAL);
    depth
        .set(&mut store, wasmtime::Val::I32(from))
        .expect("sets the depth");
    let f = inst
        .get_typed_func::<i64, i64>(&mut store, "run")
        .expect("exports run");
    let ok = f.call(&mut store, arg).is_ok();
    let at = |store: &mut wasmtime::Store<()>, name: &str| {
        global(store, name).get(&mut *store).i32().expect("i32") as u32
    };
    let (site, stack_at, deep) = (
        at(&mut store, SITE_GLOBAL),
        at(&mut store, STACK_GLOBAL),
        at(&mut store, DEPTH_GLOBAL),
    );
    let memory = inst.get_memory(&mut store, "memory").expect("memory");
    let bytes = memory.data(&store).to_vec();
    Stopped {
        engine: "wasmtime",
        site: (!ok).then(|| tsw::trap_site(wasm, site)).flatten(),
        stack: tsw::call_stack(wasm, &bytes, stack_at, from as u32, deep),
        depth_after_return: ok.then_some(deep as i32),
    }
}

fn on_wasmi(wasm: &[u8], arg: i64, from: i32) -> Stopped {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmi::Store::new(&engine, ());
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let global = |store: &wasmi::Store<()>, name: &str| {
        inst.get_global(store, name).expect("exports the global")
    };
    global(&store, DEPTH_GLOBAL)
        .set(&mut store, wasmi::Val::I32(from))
        .expect("sets the depth");
    let f = inst
        .get_typed_func::<i64, i64>(&store, "run")
        .expect("exports run");
    let ok = f.call(&mut store, arg).is_ok();
    let at = |name: &str| global(&store, name).get(&store).i32().expect("i32") as u32;
    let (site, stack_at, deep) = (at(SITE_GLOBAL), at(STACK_GLOBAL), at(DEPTH_GLOBAL));
    let memory = inst.get_memory(&store, "memory").expect("memory");
    let bytes = memory.data(&store).to_vec();
    Stopped {
        engine: "wasmi",
        site: (!ok).then(|| tsw::trap_site(wasm, site)).flatten(),
        stack: tsw::call_stack(wasm, &bytes, stack_at, from as u32, deep),
        depth_after_return: ok.then_some(deep as i32),
    }
}

fn both(wasm: &[u8], arg: i64, from: i32) -> [Stopped; 2] {
    [on_wasmtime(wasm, arg, from), on_wasmi(wasm, arg, from)]
}

fn texts<'a>(src: &'a str, stack: &[TrapSite]) -> Vec<&'a str> {
    stack.iter().map(|s| &src[s.start..s.end]).collect()
}

const NESTED: &str = "function sq(x: i64): i64 {\n  return x * x;\n}\nfunction mid(y: i64): i64 {\n  const z = y + 1;\n  return sq(z) + 1;\n}\nexport function run(a: i64): i64 {\n  return mid(a - 1) + 2;\n}\n";

#[test]
fn a_trap_reports_every_call_that_led_to_it() {
    let wasm = with_stack(NESTED);
    for s in both(&wasm, 1 << 40, 0) {
        let site = s.site.expect("stopped");
        assert_eq!(site.kind, TrapKind::Overflow, "{}", s.engine);
        assert_eq!(&NESTED[site.start..site.end], "x * x", "{}", s.engine);
        assert_eq!(
            texts(NESTED, &s.stack),
            ["sq(z)", "mid(a - 1)"],
            "{}: innermost first",
            s.engine
        );
        assert!(
            s.stack.iter().all(|c| c.kind == TrapKind::Call),
            "{}",
            s.engine
        );
    }
}

#[test]
fn a_call_that_returns_leaves_the_depth_where_it_was() {
    let wasm = with_stack(NESTED);
    for s in both(&wasm, 3, 0) {
        assert_eq!(s.depth_after_return, Some(0), "{}", s.engine);
    }
    for s in both(&wasm, 3, 7) {
        assert_eq!(s.depth_after_return, Some(7), "{}", s.engine);
    }
}

#[test]
fn the_stack_starts_at_the_depth_the_host_gave() {
    let wasm = with_stack(NESTED);
    for s in both(&wasm, 1 << 40, 300) {
        assert_eq!(
            texts(NESTED, &s.stack),
            ["sq(z)", "mid(a - 1)"],
            "{}: only the frames of this call",
            s.engine
        );
    }
}

#[test]
fn deep_recursion_keeps_the_innermost_frames() {
    let src = "function down(n: i64): i64 {\n  return down(n + 1) + 1;\n}\nexport function run(a: i64): i64 {\n  return down(a);\n}\n";
    let wasm = with_stack(src);
    for s in both(&wasm, 0, 0) {
        assert_eq!(s.stack.len(), STACK_SLOTS as usize, "{}", s.engine);
        assert!(
            texts(src, &s.stack).iter().all(|t| *t == "down(n + 1)"),
            "{}",
            s.engine
        );
    }
}

#[test]
fn without_the_option_the_module_has_no_stack() {
    let out = tsw::compile(NESTED).expect("compiles");
    let exports: Vec<String> = wasmparser::Parser::new(0)
        .parse_all(&out.wasm)
        .filter_map(|p| match p {
            Ok(wasmparser::Payload::ExportSection(s)) => Some(
                s.into_iter()
                    .map(|e| e.expect("export").name.to_owned())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(exports.iter().any(|e| e == SITE_GLOBAL), "keeps the site");
    assert!(!exports.iter().any(|e| e == DEPTH_GLOBAL), "no depth");
    assert!(!exports.iter().any(|e| e == STACK_GLOBAL), "no stack");
    assert!(
        with_stack(NESTED).len() > out.wasm.len(),
        "the option adds code"
    );
}
