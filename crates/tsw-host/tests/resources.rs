use tsw::TrapKind;
use tsw_host::{
    Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Res, Resource, Run, Ticket,
};

const SRC: &str = r#"
declare class Counter {
  bump(by: i64): i64;
}
declare function counter(start: i64): Counter;
declare function later(f: () => i64): void;
declare function load(k: i64): Promise<i64>;
declare function close(c: Counter): void;
export function make(n: i64): Counter {
  return counter(n);
}
export function use(c: Counter): i64 {
  return c.bump(1);
}
export function give(c: Counter): void {
  drop(c);
}
export function arm(n: i64): void {
  const c = counter(n);
  later(() => c.bump(1));
}
export function closeThenUse(n: i64): i64 {
  const c = counter(n);
  close(c);
  return c.bump(1);
}
export async function waitWith(n: i64): Promise<i64> {
  const c = counter(n);
  const v = await load(n);
  return c.bump(v);
}
"#;

struct Counter {
    n: i64,
}

impl Resource for Counter {
    fn name() -> String {
        "Counter".into()
    }
}

#[derive(Default)]
struct St {
    kept: Vec<Kept<(), i64>>,
    tickets: Vec<Ticket>,
}

fn program(e: Engine) -> Program<St> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<St>::new(e);
    h.func(
        "counter",
        |cx: &mut Cx<'_, St>, n: i64| -> Result<Res<Counter>, Error> { cx.new_res(Counter { n }) },
    );
    h.func(
        "[method]Counter.bump",
        |cx: &mut Cx<'_, St>, c: Res<Counter>, by: i64| -> Result<i64, Error> {
            let c = cx.res(c)?;
            c.n += by;
            Ok(c.n)
        },
    );
    h.func(
        "later",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h.func(
        "close",
        |cx: &mut Cx<'_, St>, c: Res<Counter>| -> Result<(), Error> {
            assert!(cx.drop_res(c), "the counter is live");
            assert!(cx.take_res(c).is_none(), "the counter is gone");
            Ok(())
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, St>, _: i64| -> Result<Answer<i64>, Error> {
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    );
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn freed(e: Engine, err: &Error, h: u32) {
    let t = err
        .trap()
        .unwrap_or_else(|| panic!("{e:?}: not a trap: {err}"));
    assert!(
        t.message
            .contains(&format!("Counter handle {h}, which was freed")),
        "{e:?}: {err}"
    );
    assert_eq!(
        t.site.as_ref().map(|s| s.kind),
        Some(TrapKind::Call),
        "{e:?}: {err}"
    );
}

#[test]
fn the_host_takes_and_drops_resources() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let c = p.call::<(i64,), Res<Counter>>("make", (5,)).expect("make");
        assert_eq!(
            p.call::<(Res<Counter>,), i64>("use", (c,)).expect("use"),
            6,
            "{e:?}"
        );
        let taken = p.take_res(c).unwrap_or_else(|| panic!("{e:?}: take"));
        assert_eq!(taken.n, 6, "{e:?}");
        assert_eq!(p.resources(), 0, "{e:?}");
        assert!(p.take_res(c).is_none(), "{e:?}: taken twice");
        let d = p.call::<(i64,), Res<Counter>>("make", (1,)).expect("make");
        assert!(p.drop_res(d), "{e:?}: drop");
        assert!(!p.drop_res(d), "{e:?}: dropped twice");
        assert_eq!(p.resources(), 0, "{e:?}");
    }
}

#[test]
fn a_freed_handle_stops_the_program_at_its_use() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let c = p.call::<(i64,), Res<Counter>>("make", (5,)).expect("make");
        assert!(p.drop_res(c), "{e:?}");
        let err = p
            .call::<(Res<Counter>,), i64>("use", (c,))
            .expect_err("freed use");
        freed(*e, &err, c.handle());
        assert_eq!(
            err.trap().and_then(|t| t.site.as_ref()).map(|s| s.line),
            SRC.lines()
                .position(|l| l.contains("return c.bump(1);"))
                .map(|i| i + 1),
            "{e:?}"
        );
        let err = p
            .call::<(Res<Counter>,), ()>("give", (c,))
            .expect_err("freed drop");
        freed(*e, &err, c.handle());
    }
}

#[test]
fn a_kept_function_holds_its_resources_until_it_is_let_go() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), ()>("arm", (10,)).expect("arm");
        p.call::<(i64,), ()>("arm", (20,)).expect("arm");
        let kept = std::mem::take(&mut p.data_mut().kept);
        assert_eq!(p.resources(), 2, "{e:?}");
        assert_eq!(kept[0].holds().len(), 1, "{e:?}");
        assert_eq!(kept[1].holds().len(), 1, "{e:?}");
        let first = kept[0].holds()[0];
        let second = kept[1].holds()[0];
        assert_ne!(first, second, "{e:?}");
        let host_own = p.call::<(i64,), Res<Counter>>("make", (7,)).expect("make");
        p.compact().expect("compact");
        assert_eq!(
            p.unheld(),
            Vec::<u32>::new(),
            "{e:?}: everything still held"
        );
        let b = kept[1].clone();
        drop(kept);
        p.compact().expect("compact");
        assert_eq!(p.unheld(), vec![first], "{e:?}: the first block let go");
        assert_eq!(p.unheld(), Vec::<u32>::new(), "{e:?}: read once");
        assert_eq!(p.resources(), 3, "{e:?}: tsw-host frees nothing itself");
        assert!(p.drop_handle(first), "{e:?}");
        assert!(!p.drop_handle(first), "{e:?}: dropped twice");
        assert_eq!(p.run(&b, ()).expect("run"), 21, "{e:?}");
        assert_eq!(p.res(host_own).expect("host's own").n, 7, "{e:?}");
        drop(b);
        p.compact().expect("compact");
        assert_eq!(
            p.unheld(),
            vec![second],
            "{e:?}: the host's own is not listed"
        );
        assert!(p.drop_handle(second), "{e:?}");
        assert_eq!(p.resources(), 1, "{e:?}: only the host's own is left");
    }
}

#[test]
fn a_waiting_task_holds_its_resources() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let Run::Waiting(task) = p
            .call_async::<(i64,), i64>("waitWith", (3,))
            .expect("start")
        else {
            panic!("{e:?}: did not wait");
        };
        let first = task.holds().to_vec();
        assert_eq!(first.len(), 1, "{e:?}");
        p.compact().expect("compact while waiting");
        assert_eq!(
            p.unheld(),
            Vec::<u32>::new(),
            "{e:?}: the task still holds it"
        );
        let done = p
            .complete(task.waits()[0].ticket(), task, 4_i64)
            .expect("complete")
            .done();
        assert_eq!(done, Some(7), "{e:?}");
        let Run::Waiting(task) = p
            .call_async::<(i64,), i64>("waitWith", (3,))
            .expect("start")
        else {
            panic!("{e:?}: did not wait");
        };
        let second = task.holds().to_vec();
        drop(task);
        p.compact().expect("compact");
        let mut both = [first, second].concat();
        both.sort_unstable();
        assert_eq!(
            p.unheld(),
            both,
            "{e:?}: the finished and the dropped task let go"
        );
        assert_eq!(p.resources(), 2, "{e:?}: tsw-host frees nothing itself");
    }
}

#[test]
fn a_host_function_frees_a_resource_during_a_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let err = p
            .call::<(i64,), i64>("closeThenUse", (1,))
            .expect_err("used after close");
        let h = err
            .trap()
            .and_then(|t| t.message.split("handle ").nth(1))
            .and_then(|r| r.split(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{e:?}: {err}"));
        freed(*e, &err, h);
        assert_eq!(p.resources(), 0, "{e:?}");
    }
}

#[test]
fn dropped_tasks_trigger_auto_compaction_and_report_unheld() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut dropped = Vec::new();
        for i in 0..8 {
            let Run::Waiting(task) = p
                .call_async::<(i64,), i64>("waitWith", (i,))
                .expect("start")
            else {
                panic!("{e:?}: did not wait");
            };
            dropped.extend_from_slice(task.holds());
            drop(task);
        }
        dropped.sort_unstable();
        let c = p.call::<(i64,), Res<Counter>>("make", (1,)).expect("make");
        assert_eq!(p.unheld(), dropped, "{e:?}");
        assert!(p.drop_res(c), "{e:?}");
    }
}
