use tsw::{BUDGET_GLOBAL, SITE_GLOBAL, TrapKind};

#[derive(Debug, PartialEq)]
enum Ran {
    Returned(i64, i64),
    Stopped(Option<TrapKind>, String, i64),
}

fn wasmtime_run(wasm: &[u8], budget: Option<i64>, arg: i64) -> (Result<i64, ()>, i32, i64) {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmtime::Store::new(&engine, ());
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiates");
    let b = inst
        .get_global(&mut store, BUDGET_GLOBAL)
        .expect("exports the budget global");
    if let Some(n) = budget {
        b.set(&mut store, wasmtime::Val::I64(n)).expect("sets");
    }
    let f = inst
        .get_typed_func::<i64, i64>(&mut store, "run")
        .expect("exports run");
    let r = f.call(&mut store, arg).map_err(|_| ());
    let site = inst
        .get_global(&mut store, SITE_GLOBAL)
        .expect("exports the site global")
        .get(&mut store)
        .i32()
        .unwrap();
    let left = b.get(&mut store).i64().unwrap();
    (r, site, left)
}

fn wasmi_run(wasm: &[u8], budget: Option<i64>, arg: i64) -> (Result<i64, ()>, i32, i64) {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmi::Store::new(&engine, ());
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let b = inst
        .get_global(&store, BUDGET_GLOBAL)
        .expect("exports the budget global");
    if let Some(n) = budget {
        b.set(&mut store, wasmi::Val::I64(n)).expect("sets");
    }
    let f = inst
        .get_typed_func::<i64, i64>(&store, "run")
        .expect("exports run");
    let r = f.call(&mut store, arg).map_err(|_| ());
    let site = inst
        .get_global(&store, SITE_GLOBAL)
        .expect("exports the site global")
        .get(&store)
        .i32()
        .unwrap();
    let left = b.get(&store).i64().unwrap();
    (r, site, left)
}

fn both(src: &str, budget: Option<i64>, arg: i64) -> Ran {
    let wasm = tsw::compile(src).expect("compiles").wasm;
    let ran = |(r, site, left): (Result<i64, ()>, i32, i64)| match r {
        Ok(v) => Ran::Returned(v, left),
        Err(()) => {
            let at = tsw::trap_site(&wasm, site as u32);
            let kind = at.as_ref().map(|s| s.kind);
            let text = at.map_or(String::new(), |s| src[s.start..s.end].to_owned());
            Ran::Stopped(kind, text, left)
        }
    };
    let wt = ran(wasmtime_run(&wasm, budget, arg));
    let wi = ran(wasmi_run(&wasm, budget, arg));
    assert_eq!(wt, wi, "wasmtime and wasmi differ on\n{src}");
    wt
}

const SPIN: &str = "export function run(n: i64): i64 {
  let k = 0;
  while (k < n) {
    k = k + 1;
  }
  return k;
}
";

#[test]
fn a_loop_spends_one_unit_each_time_round() {
    assert_eq!(both(SPIN, Some(1_000), 100), Ran::Returned(100, 899));
    assert_eq!(both(SPIN, Some(101), 100), Ran::Returned(100, 0));
}

#[test]
fn without_a_budget_nothing_stops() {
    assert_eq!(
        both(SPIN, None, 1_000_000),
        Ran::Returned(1_000_000, -1_000_002)
    );
}

#[test]
fn a_loop_past_its_budget_stops_at_the_loop() {
    let lp = "while (k < n) {\n    k = k + 1;\n  }";
    assert_eq!(
        both(SPIN, Some(100), 100),
        Ran::Stopped(Some(TrapKind::Budget), lp.into(), 0)
    );
    assert_eq!(
        both(SPIN, Some(0), 5),
        Ran::Stopped(Some(TrapKind::Budget), lp.into(), 0)
    );
}

#[test]
fn an_endless_loop_stops_on_every_loop_form() {
    for (src, at) in [
        (
            "export function run(n: i64): i64 {\n  let k = n;\n  while (true) {\n    k = k + 1;\n  }\n  return k;\n}\n",
            "while (true) {\n    k = k + 1;\n  }",
        ),
        (
            "export function run(n: i64): i64 {\n  let k = n;\n  for (;;) {\n    k = k + 1;\n  }\n  return k;\n}\n",
            "for (;;) {\n    k = k + 1;\n  }",
        ),
        (
            "export function run(n: i64): i64 {\n  const xs: i64[] = [n];\n  for (const x of xs) {\n    xs.push(x);\n  }\n  return 0;\n}\n",
            "for (const x of xs) {\n    xs.push(x);\n  }",
        ),
    ] {
        assert_eq!(
            both(src, Some(10_000), 1),
            Ran::Stopped(Some(TrapKind::Budget), at.into(), 0),
            "{src}"
        );
    }
}

#[test]
fn recursion_stops_at_the_function() {
    let src = "export function run(n: i64): i64 {\n  return down(n);\n}\n\nfunction down(n: i64): i64 {\n  return down(n + 1);\n}\n";
    let at = "function down(n: i64): i64 {\n  return down(n + 1);\n}";
    assert_eq!(
        both(src, Some(500), 0),
        Ran::Stopped(Some(TrapKind::Budget), at.into(), 0)
    );
}

#[test]
fn recursion_through_two_functions_stops() {
    let src = "export function run(n: i64): i64 {\n  return ping(n);\n}\n\nfunction ping(n: i64): i64 {\n  return pong(n + 1);\n}\n\nfunction pong(n: i64): i64 {\n  return ping(n + 1);\n}\n";
    let Ran::Stopped(kind, text, left) = both(src, Some(500), 0) else {
        panic!("runs forever");
    };
    assert_eq!((kind, left), (Some(TrapKind::Budget), 0));
    assert!(text.starts_with("function ping") || text.starts_with("function pong"));
}

#[test]
fn recursion_that_ends_spends_one_unit_a_call() {
    let src = "export function run(n: i64): i64 {\n  return fact(n);\n}\n\nfunction fact(n: i64): i64 {\n  return n <= 1 ? 1 : n * fact(n - 1);\n}\n";
    assert_eq!(both(src, Some(100), 10), Ran::Returned(3_628_800, 90));
}

#[test]
fn calls_that_do_not_recur_spend_nothing() {
    let src = "export function run(n: i64): i64 {\n  return twice(n + 1);\n}\n\nfunction twice(n: i64): i64 {\n  return n * 2;\n}\n";
    assert_eq!(both(src, Some(0), 1), Ran::Returned(4, 0));
    let wasm = tsw::compile(src).expect("compiles").wasm;
    assert!(
        tsw::trap_sites(&wasm)
            .iter()
            .all(|s| s.kind != TrapKind::Budget)
    );
}

#[test]
fn array_methods_spend_one_unit_a_callback() {
    let src = "export function run(n: i64): i64 {\n  const xs: i64[] = [n, n + 1, n + 2];\n  return xs.map(x => x + 1).reduce((a, x) => a + x, 0);\n}\n";
    assert_eq!(both(src, Some(10), 1), Ran::Returned(9, 4));
    assert_eq!(both(src, Some(6), 1), Ran::Returned(9, 0));
    assert_eq!(
        both(src, Some(5), 1),
        Ran::Stopped(
            Some(TrapKind::Budget),
            "xs.map(x => x + 1).reduce((a, x) => a + x, 0)".to_owned(),
            0
        )
    );
}

#[test]
fn the_library_spends_one_unit_for_each_call_of_a_function() {
    let src = "export function run(n: i64): i64 {\n  const xs = Array.from({ length: n }, (_, i) => i);\n  xs.push(...xs);\n  xs.splice(1, 2, 7);\n  return xs.findLastIndex((x) => x === 0) + xs.lastIndexOf(7);\n}\n";
    assert_eq!(both(src, Some(100), 10), Ran::Returned(25, 80));
    let copied = "export function run(n: i64): i64 {\n  const xs = new Array<i64>(n).fill(1);\n  return Array.from(xs, (x) => x * 2).length;\n}\n";
    assert_eq!(both(copied, Some(100), 10), Ran::Returned(10, 90));
    let Ran::Stopped(kind, text, left) = both(src, Some(15), 10) else {
        panic!("runs past its budget");
    };
    assert_eq!(kind, Some(TrapKind::Budget));
    assert_eq!(text, "xs.findLastIndex((x) => x === 0)");
    assert_eq!(left, 0);
}
