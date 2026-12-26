use tsw::{SITE_GLOBAL, TrapKind, TrapSite};

fn wasmtime_run(wasm: &[u8], arg: i64) -> Option<i32> {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmtime::Store::new(&engine, ());
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&mut store, "run")
        .expect("exports run");
    if f.call(&mut store, arg).is_ok() {
        return Some(-1);
    }
    let g = inst
        .get_global(&mut store, SITE_GLOBAL)
        .expect("exports the site global");
    g.get(&mut store).i32()
}

fn wasmi_run(wasm: &[u8], arg: i64) -> Option<i32> {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmi::Store::new(&engine, ());
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&store, "run")
        .expect("exports run");
    if f.call(&mut store, arg).is_ok() {
        return Some(-1);
    }
    let g = inst
        .get_global(&store, SITE_GLOBAL)
        .expect("exports the site global");
    g.get(&store).i32()
}

fn stopped(wasm: &[u8], arg: i64) -> Vec<(&'static str, Option<TrapSite>)> {
    let mut out = vec![];
    let wt = wasmtime_run(wasm, arg)
        .filter(|&v| v >= 0)
        .map(|v| v as u32);
    out.push(("wasmtime", wt.and_then(|s| tsw::trap_site(wasm, s))));
    let wi = wasmi_run(wasm, arg).filter(|&v| v >= 0).map(|v| v as u32);
    out.push(("wasmi", wi.and_then(|s| tsw::trap_site(wasm, s))));
    out
}

fn check(src: &str, arg: i64, kind: TrapKind, at: &str) {
    let wasm = tsw::compile(src).expect("compiles").wasm;
    let start = src.find(at).expect("snippet is in the program");
    for (engine, site) in stopped(&wasm, arg) {
        let site = site.unwrap_or_else(|| panic!("{engine}: no site for `{at}` in\n{src}"));
        assert_eq!(site.kind, kind, "{engine}: kind for `{at}`");
        assert_eq!(&src[site.start..site.end], at, "{engine}: span for {site}");
        assert_eq!(site.start, start, "{engine}: start for `{at}`");
    }
}

#[test]
fn overflow_points_at_the_expression() {
    check(
        "export function run(a: i64): i64 {\n  const b = a + 1;\n  return b * a;\n}\n",
        1 << 40,
        TrapKind::Overflow,
        "b * a",
    );
    check(
        "export function run(a: i64): i64 {\n  return a - 1 + (a + a);\n}\n",
        i64::MAX / 2 + 1,
        TrapKind::Overflow,
        "a + a",
    );
}

#[test]
fn division_shift_conversion_and_assert() {
    check(
        "export function run(a: i64): i64 {\n  return idiv(a, a - a);\n}\n",
        3,
        TrapKind::Divide,
        "idiv(a, a - a)",
    );
    check(
        "export function run(a: i64): i64 {\n  return a % (a - a);\n}\n",
        3,
        TrapKind::Divide,
        "a % (a - a)",
    );
    check(
        "export function run(a: i64): i64 {\n  return a << (a + 61);\n}\n",
        3,
        TrapKind::Shift,
        "a << (a + 61)",
    );
    check(
        "export function run(a: i64): i64 {\n  return a << 62;\n}\n",
        3,
        TrapKind::Overflow,
        "a << 62",
    );
    check(
        "export function run(a: i64): i64 {\n  return toI64(toF64(a) * 1e30);\n}\n",
        3,
        TrapKind::Convert,
        "toI64(toF64(a) * 1e30)",
    );
    check(
        "export function run(a: i64): i64 {\n  assert(a < 0);\n  return a;\n}\n",
        3,
        TrapKind::Assert,
        "assert(a < 0)",
    );
}

#[test]
fn a_trap_in_a_callee_points_into_the_callee() {
    check(
        "function sq(x: i64): i64 {\n  return x * x;\n}\nexport function run(a: i64): i64 {\n  return sq(a) + 1;\n}\n",
        1 << 40,
        TrapKind::Overflow,
        "x * x",
    );
    check(
        "export function run(a: i64): i64 {\n  const big = decimal(\"79228162514264337593543950335\");\n  return big.add(toDecimal(a)).eq(big) ? 1 : 0;\n}\n",
        3,
        TrapKind::Call,
        "big.add(toDecimal(a))",
    );
}

#[test]
fn deep_recursion_points_at_the_call() {
    check(
        "function down(n: i64): i64 {\n  return down(n + 1) + 1;\n}\nexport function run(a: i64): i64 {\n  return down(a);\n}\n",
        0,
        TrapKind::Call,
        "down(n + 1)",
    );
}

#[test]
fn a_call_that_returns_leaves_no_stale_site() {
    let src = "function sq(x: i64): i64 {\n  return x * x;\n}\nexport function run(a: i64): i64 {\n  const s = sq(a);\n  assert(s < 100);\n  return s;\n}\n";
    check(src, 20, TrapKind::Assert, "assert(s < 100)");
}

#[test]
fn sites_name_the_file_in_a_program_of_several_files() {
    let files = [
        (
            "main.ts",
            "import { sq } from \"./sq.ts\";\nexport function run(a: i64): i64 {\n  return sq(a);\n}\n",
        ),
        (
            "sq.ts",
            "export function sq(x: i64): i64 {\n  const y = x;\n  return y * x;\n}\n",
        ),
    ];
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p.trim_start_matches("./"))
            .map(|(_, s)| (*s).to_owned())
    };
    let wasm = tsw::compile_files("main.ts", &read).expect("compiles").wasm;
    for (engine, site) in stopped(&wasm, 1 << 40) {
        let site = site.unwrap_or_else(|| panic!("{engine}: no site"));
        assert_eq!(site.kind, TrapKind::Overflow, "{engine}");
        assert_eq!(site.file.as_deref(), Some("sq.ts"), "{engine}");
        assert_eq!((site.line, site.col), (3, 10), "{engine}");
        assert_eq!(site.to_string(), "sq.ts:3:10: integer overflow", "{engine}");
    }
}

#[test]
fn every_site_reads_back_from_the_module() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/corpus/decimal.ts"
    ))
    .expect("reads the corpus file");
    let out = tsw::compile(&src).expect("compiles");
    assert!(!out.sites.is_empty(), "the program has sites");
    assert_eq!(tsw::trap_sites(&out.wasm), out.sites, "section round trip");
}

#[test]
fn a_stop_in_the_library_points_at_the_call_of_it() {
    check(
        "export function run(a: i64): i64 {\n  const xs = [a, 2];\n  return xs.with(a, 1).length;\n}\n",
        2,
        TrapKind::Stop,
        "xs.with(a, 1)",
    );
    check(
        "export function run(a: i64): i64 {\n  const xs = [1, a];\n  return xs.findLastIndex((x) => x * x > 5);\n}\n",
        1 << 40,
        TrapKind::Overflow,
        "x * x",
    );
}
