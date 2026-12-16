use wasmtime::{Engine, ExternType, Module, StoreLimits, StoreLimitsBuilder};

const SRC: &str = "export function fill(n: i64): i64 {
  const xs: i64[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(i);
  }
  return xs.length;
}

export function big(n: i64): i64 {
  return \"ab\".repeat(n).length;
}
";

const MIB: usize = 1 << 20;

fn wasm() -> Vec<u8> {
    tsw::compile(SRC).expect("compiles").wasm
}

fn wasmtime_run(limit: Option<usize>, name: &str, n: i64) -> Result<i64, String> {
    let engine = Engine::default();
    let module = Module::new(&engine, wasm()).expect("valid module");
    let limits = match limit {
        Some(bytes) => StoreLimitsBuilder::new().memory_size(bytes).build(),
        None => StoreLimits::default(),
    };
    let mut store = wasmtime::Store::new(&engine, limits);
    store.limiter(|l| l);
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&mut store, name)
        .expect("exports the function");
    f.call(&mut store, n).map_err(|e| e.to_string())
}

fn wasmi_run(limit: Option<usize>, name: &str, n: i64) -> Result<i64, String> {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &wasm()[..]).expect("valid module");
    let limits = match limit {
        Some(bytes) => wasmi::StoreLimitsBuilder::new().memory_size(bytes).build(),
        None => wasmi::StoreLimits::default(),
    };
    let mut store = wasmi::Store::new(&engine, limits);
    store.limiter(|l| l);
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<i64, i64>(&store, name)
        .expect("exports the function");
    f.call(&mut store, n).map_err(|e| e.to_string())
}

type Run = fn(Option<usize>, &str, i64) -> Result<i64, String>;

const ENGINES: [(&str, Run); 2] = [("wasmtime", wasmtime_run), ("wasmi", wasmi_run)];

#[test]
fn the_module_allows_the_whole_4_gib() {
    let module = Module::new(&Engine::default(), wasm()).expect("valid module");
    match module.get_export("memory") {
        Some(ExternType::Memory(m)) => assert_eq!(m.maximum(), Some(65_536)),
        other => panic!("memory export is {other:?}"),
    }
}

#[test]
fn the_host_limit_stops_a_program_that_keeps_allocating() {
    for (engine, run) in ENGINES {
        assert!(run(Some(MIB), "fill", 1_000_000).is_err(), "{engine}");
        assert_eq!(
            run(Some(64 * MIB), "fill", 1_000_000),
            Ok(1_000_000),
            "{engine}"
        );
        assert_eq!(run(Some(MIB), "fill", 100), Ok(100), "{engine}");
    }
}

#[test]
fn without_a_host_limit_a_program_grows_past_256_mib() {
    let n = 150_000_000;
    for (engine, run) in ENGINES {
        assert_eq!(run(None, "big", n), Ok(2 * n), "{engine}");
        assert!(run(Some(256 * MIB), "big", n).is_err(), "{engine}");
    }
}

#[test]
fn a_string_past_the_longest_length_traps() {
    for (engine, run) in ENGINES {
        assert_eq!(run(None, "big", 268_435_444), Ok(536_870_888), "{engine}");
        assert!(run(None, "big", 268_435_445).is_err(), "{engine}");
    }
}
