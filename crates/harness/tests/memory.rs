use harness::{Export, Mode, Outcome, Runner, Scalar, Value};
use tsw::Options;
use wasmtime::{Engine, ExternType, Module};

const SRC: &str = "export function fill(n: i64): i64 {
  const xs: i64[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(i);
  }
  return xs.length;
}
";

fn fill(pages: u32, n: i64) -> Outcome {
    let out = tsw::compile_with(
        SRC,
        &Options {
            max_memory_pages: pages,
        },
    )
    .expect("compiles");
    let runner = Runner::new().expect("wasmtime starts");
    let ex = Export {
        name: "fill".into(),
        params: vec![Scalar::I64],
        ret: Scalar::I64,
        is_async: false,
    };
    let mut prog = runner.load(&out.wasm).expect("loads");
    prog.call(&ex, &[Value::I64(n)], Mode::Ready)
        .expect("runs without a harness error")
}

fn maximum(wasm: &[u8]) -> Option<u64> {
    let module = Module::new(&Engine::default(), wasm).expect("valid module");
    match module.get_export("memory") {
        Some(ExternType::Memory(m)) => m.maximum(),
        other => panic!("memory export is {other:?}"),
    }
}

#[test]
fn a_small_cap_stops_a_program_that_keeps_allocating() {
    assert!(matches!(fill(2, 100_000), Outcome::Trap(_)));
    assert!(matches!(
        fill(64, 100_000),
        Outcome::Value(Value::I64(100_000))
    ));
    assert!(matches!(fill(2, 100), Outcome::Value(Value::I64(100))));
}

#[test]
fn the_memory_type_carries_the_cap() {
    let default = tsw::compile(SRC).expect("compiles");
    assert_eq!(maximum(&default.wasm), Some(4096));
    assert_eq!(Options::default().max_memory_pages, 4096);
    let small = tsw::compile_with(
        SRC,
        &Options {
            max_memory_pages: 2,
        },
    )
    .expect("compiles");
    assert_eq!(maximum(&small.wasm), Some(2));
}

#[test]
fn a_cap_outside_the_wasm_range_is_an_error() {
    for pages in [0, 65_537] {
        let e = tsw::compile_with(
            SRC,
            &Options {
                max_memory_pages: pages,
            },
        )
        .err()
        .expect("rejects the cap");
        assert!(e.msg.contains("max_memory_pages"), "{}", e.msg);
    }
    assert!(
        tsw::compile_with(
            SRC,
            &Options {
                max_memory_pages: 65_536,
            },
        )
        .is_ok()
    );
}
