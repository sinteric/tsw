use harness::{Export, Mode, Outcome, Runner, Scalar, Value};

const SRC: &str = "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

function keep(n: i64): void {
  later(() => n);
}

export async function arm(k: i64): Promise<i64> {
  keep(k);
  const n = await loadNum(k);
  return n;
}
";

#[test]
fn a_wait_after_a_handoff_keeps_the_function() {
    let out = tsw::compile(SRC).expect("compiles");
    let runner = Runner::new().expect("wasmtime starts");
    let ex = Export {
        name: "arm".into(),
        params: vec![Scalar::I64],
        ret: Scalar::I64,
        is_async: true,
    };
    let mut prog = runner.load(&out.wasm).expect("loads");
    let ready = prog.call(&ex, &[Value::I64(3)], Mode::Ready);
    assert!(matches!(ready, Ok(Outcome::Value(_))), "{ready:?}");
    let ready_later = prog.take_later();
    let suspended = prog.call(&ex, &[Value::I64(3)], Mode::Suspend);
    assert!(matches!(suspended, Ok(Outcome::Value(_))), "{suspended:?}");
    assert_eq!(prog.take_later(), ready_later);
    assert_eq!(ready_later, [Outcome::Value(Value::I64(3))]);
}
