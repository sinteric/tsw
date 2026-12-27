use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, Host, Run, Ticket};

const SRC: &str = r#"
declare function tick(i: i64): i64;
declare function later(k: i64): Promise<i64>;
export function spin(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + i;
  }
  return x;
}
export function calls(n: i64): i64 {
  let x = 0;
  let i = 0;
  while (i < n) {
    x = x + tick(i);
    i = i + 1;
  }
  return x;
}
function fib(n: i64): i64 {
  if (n < 2) {
    return n;
  }
  return fib(n - 1) + fib(n - 2);
}
export function deep(n: i64): i64 {
  return fib(n);
}
export async function waits(n: i64): Promise<i64> {
  let x = 0;
  for (let i = 0; i < n; i++) {
    const v = await later(i);
    x = x + v;
  }
  return x;
}
"#;

#[derive(Default)]
struct St {
    ticks: i64,
    tickets: Vec<(Ticket, i64)>,
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "tick",
        |cx: &mut Cx<'_, St>, i: i64| -> Result<i64, Error> {
            cx.data_mut().ticks += 1;
            Ok(i)
        },
    );
    h.func_async(
        "later",
        |cx: &mut Cx<'_, St>, k: i64| -> Result<Answer<i64>, Error> {
            let t = cx.defer();
            cx.data_mut().tickets.push((t, k));
            Ok(Answer::Later(t))
        },
    );
    h
}

fn build() -> tsw::Output {
    tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn stopped_at(e: &Error) -> (TrapKind, String) {
    let t = e.trap().unwrap_or_else(|| panic!("not a trap: {e}"));
    let s = t.site.as_ref().expect("a site");
    (
        s.kind,
        SRC[s.start..s.end].lines().next().unwrap_or("").to_owned(),
    )
}

#[test]
fn without_a_budget_nothing_is_limited() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        assert_eq!(p.budget(), None, "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("spin", (100_000,)).expect("spin"),
            4_999_950_000,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), None, "{e:?}");
    }
}

#[test]
fn each_check_of_a_loop_takes_one_off_and_each_call_starts_full() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        p.set_budget(Some(100));
        assert_eq!(
            p.call::<(i64,), i64>("spin", (10,)).expect("spin"),
            45,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), Some(89), "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("spin", (30,)).expect("spin"),
            435,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), Some(69), "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("spin", (99,)).expect("spin"),
            4851,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), Some(0), "{e:?}");
    }
}

#[test]
fn a_call_past_its_budget_stops_at_the_loop() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        p.set_budget(Some(5));
        let err = p.call::<(i64,), i64>("spin", (10,)).expect_err("stops");
        let (kind, at) = stopped_at(&err);
        assert_eq!(kind, TrapKind::Budget, "{e:?}");
        assert!(at.starts_with("for (let i = 0"), "{e:?}: {at}");
        assert_eq!(p.budget_left().expect("left"), Some(0), "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("spin", (4,)).expect("spin"),
            6,
            "{e:?}"
        );
        p.set_budget(None);
        assert_eq!(p.budget(), None, "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("spin", (1000,)).expect("spin"),
            499_500,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), None, "{e:?}");
    }
}

#[test]
fn host_calls_inside_a_call_share_its_budget() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        p.set_budget(Some(3));
        let err = p.call::<(i64,), i64>("calls", (10,)).expect_err("stops");
        assert_eq!(stopped_at(&err).0, TrapKind::Budget, "{e:?}");
        assert_eq!(p.data().ticks, 3, "{e:?}");
    }
}

#[test]
fn a_function_that_calls_itself_spends_on_each_entry() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        p.set_budget(Some(1000));
        assert_eq!(
            p.call::<(i64,), i64>("deep", (10,)).expect("deep"),
            55,
            "{e:?}"
        );
        assert_eq!(p.budget_left().expect("left"), Some(1000 - 177), "{e:?}");
        let err = p.call::<(i64,), i64>("deep", (20,)).expect_err("stops");
        let (kind, at) = stopped_at(&err);
        assert_eq!(kind, TrapKind::Budget, "{e:?}");
        assert!(at.starts_with("function fib"), "{e:?}: {at}");
    }
}

#[test]
fn each_stretch_between_awaits_gets_the_whole_budget() {
    let out = build();
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiate");
        p.set_budget(Some(2));
        let mut run = p.call_async::<(i64,), i64>("waits", (6,)).expect("start");
        let mut answered = 0;
        let v = loop {
            match run {
                Run::Done(v) => break v,
                Run::Waiting(task) => {
                    let (_, k) = p.data_mut().tickets.pop().expect("a ticket");
                    answered += 1;
                    run = p
                        .complete(task.waits()[0].ticket(), task, k)
                        .expect("complete");
                }
            }
        };
        assert_eq!((v, answered), (15, 6), "{e:?}");
    }
}
