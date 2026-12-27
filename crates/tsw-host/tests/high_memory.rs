use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Ticket};

#[derive(Default)]
struct State {
    kept: Vec<Kept<(), i64>>,
    tickets: Vec<Ticket>,
}

const SRC: &str = r#"
declare function later(f: () => i64): void;
declare function load(k: i64): Promise<i64>;
export function setup(n: i64, k: i64): i64 {
  const s = "x".repeat(n);
  later(() => {
    later(() => s.length + k + 100);
    return s.length + k;
  });
  return s.length;
}
export async function wait(k: i64): Promise<i64> {
  const parts: string[] = ["a", "b"];
  const v = await load(k);
  return v + parts.length;
}
export function small(n: i64): i64 { return n + 1; }
"#;

fn host(e: Engine) -> Host<State> {
    let mut h = Host::<State>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, State>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, State>, _k: i64| -> Result<Answer<i64>, Error> {
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    );
    h
}

fn instantiate(e: Engine) -> Program<State> {
    let out = tsw::compile(SRC).unwrap_or_else(|x| panic!("compile: {x:?}"));
    host(e)
        .instantiate(&out, State::default())
        .expect("instantiate")
}

fn keep_blocks(p: &mut Program<State>, e: Engine, size: i64, count: i64) {
    for k in 0..count {
        let n = p
            .call::<(i64, i64), i64>("setup", (size, k))
            .expect("setup");
        assert_eq!(n, size, "{e:?}");
    }
}

fn held_above_2_gib(e: Engine) {
    let size = 450_000_000;
    let mut p = instantiate(e);
    keep_blocks(&mut p, e, size, 6);
    let kept = p.data_mut().kept.clone();
    for (k, f) in (0..).zip(&kept) {
        assert_eq!(p.run(f, ()).expect("run"), size + k, "{e:?}");
    }
    let inner: Vec<_> = p.data_mut().kept.split_off(kept.len());
    for (k, f) in (0..).zip(&inner) {
        assert_eq!(p.run(f, ()).expect("run inner"), size + k + 100, "{e:?}");
    }
    let Run::Waiting(task) = p.call_async::<(i64,), i64>("wait", (5,)).expect("wait") else {
        panic!("{e:?}: `wait` should wait");
    };
    assert_eq!(
        p.call::<(i64,), i64>("small", (1,)).expect("between"),
        2,
        "{e:?}"
    );
    assert_eq!(
        p.complete(task.waits()[0].ticket(), task, 40i64)
            .expect("complete")
            .done(),
        Some(42),
        "{e:?}"
    );
}

fn compacted_above_2_gib(e: Engine) {
    let size = 450_000_000;
    let mut p = instantiate(e);
    keep_blocks(&mut p, e, size, 4);
    p.data_mut().kept.drain(..3);
    p.compact().expect("compact");
    let last = p.data_mut().kept[0].clone();
    assert_eq!(p.run(&last, ()).expect("after compact"), size + 3, "{e:?}");
}

#[test]
#[ignore = "grows guest memory past 2 GiB; run with --ignored --test-threads=1"]
fn wasmi_holds_blocks_above_2_gib() {
    held_above_2_gib(Engine::Wasmi);
}

#[test]
#[ignore = "grows guest memory past 2 GiB; run with --ignored --test-threads=1"]
fn wasmtime_holds_blocks_above_2_gib() {
    held_above_2_gib(Engine::Wasmtime);
}

#[test]
#[ignore = "grows guest memory past 2 GiB; run with --ignored --test-threads=1"]
fn wasmi_compacts_above_2_gib() {
    compacted_above_2_gib(Engine::Wasmi);
}

#[test]
#[ignore = "grows guest memory past 2 GiB; run with --ignored --test-threads=1"]
fn wasmtime_compacts_above_2_gib() {
    compacted_above_2_gib(Engine::Wasmtime);
}
