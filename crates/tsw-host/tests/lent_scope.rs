use std::cell::RefCell;
use std::rc::Rc;

use tsw_host::{Answer, Async, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Scope};

const SRC: &str = r#"
declare function note(label: string): void;
declare function busy(on: boolean): void;
declare function pick(): Promise<i64>;
declare function onPress(f: () => Promise<i64>): void;
declare function relend(f: () => i64): i64;
declare function holdAndCall(f: () => i64): i64;
declare function boom(): void;
export function build(): void {
  note("Save");
  busy(true);
}
export async function onOpen(): Promise<i64> {
  busy(true);
  note("Before");
  const v = await pick();
  busy(false);
  note("After");
  return v;
}
export function arm(): void {
  onPress(async () => {
    note("Pressed");
    const v = await pick();
    note("Picked");
    return v + 1;
  });
}
export function nested(): i64 {
  return relend(() => {
    note("Inner");
    return 3;
  });
}
export function hidden(): i64 {
  return holdAndCall(() => {
    note("Hidden");
    return 4;
  });
}
export function explode(): void {
  boom();
}
"#;

struct Notes<'a> {
    labels: &'a mut Vec<String>,
}

#[derive(Default)]
struct App {
    busy: bool,
    flips: u32,
}

struct Build;

impl Scope for Build {
    type Cx<'a> = (&'a mut Notes<'a>, &'a mut App);
}

#[derive(Default)]
struct St {
    kept: Option<Kept<(), Async<i64>>>,
}

type Shared = Rc<RefCell<Vec<String>>>;

fn compiled() -> tsw::Output {
    tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"))
}

fn common(h: &mut Host<St>) {
    h.func_async(
        "pick",
        |cx: &mut Cx<'_, St>| -> Result<Answer<i64>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.func(
        "onPress",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), Async<i64>>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept = Some(k);
            Ok(())
        },
    );
}

fn lent_program(e: Engine) -> Program<St> {
    let mut h = Host::<St>::new(e);
    common(&mut h);
    h.func(
        "note",
        |cx: &mut Cx<'_, St>, label: String| -> Result<(), Error> {
            cx.lent::<Build, _>(|(log, _), _| log.labels.push(label))
        },
    );
    h.func(
        "busy",
        |cx: &mut Cx<'_, St>, on: bool| -> Result<(), Error> {
            cx.lent::<Build, _>(|(_, app), _| {
                app.busy = on;
                app.flips += 1;
            })
        },
    );
    h.func(
        "relend",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<i64, Error> {
            cx.lent::<Build, _>(|v, cx| cx.lend::<Build, _>(v, |cx| cx.call(&f, ())))?
        },
    );
    h.func(
        "holdAndCall",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<i64, Error> {
            cx.lent::<Build, _>(|_, cx| cx.call(&f, ()))?
        },
    );
    h.func("boom", |cx: &mut Cx<'_, St>| -> Result<(), Error> {
        cx.lent::<Build, _>(|_, _| panic!("a host function panics while it holds the scope"))
    });
    h.instantiate_wasm(&compiled().wasm, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn owned_program(e: Engine) -> Program<St> {
    let mut h = Host::<St>::new(e);
    common(&mut h);
    h.func(
        "note",
        |cx: &mut Cx<'_, St>, label: String| -> Result<(), Error> {
            cx.scope::<Shared>()?.borrow_mut().push(label);
            Ok(())
        },
    );
    h.func(
        "busy",
        |cx: &mut Cx<'_, St>, on: bool| -> Result<(), Error> {
            cx.scope::<Shared>()?
                .borrow_mut()
                .push(format!("busy {on}"));
            Ok(())
        },
    );
    for name in ["relend", "holdAndCall"] {
        h.func(
            name,
            |_: &mut Cx<'_, St>, _: GuestFn<(), i64>| -> Result<i64, Error> { Ok(0) },
        );
    }
    h.func("boom", |_: &mut Cx<'_, St>| -> Result<(), Error> { Ok(()) });
    h.instantiate_wasm(&compiled().wasm, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn with_ui<R>(
    labels: &mut Vec<String>,
    app: &mut App,
    f: impl FnOnce(&mut <Build as Scope>::Cx<'_>) -> R,
) -> R {
    let mut log = Notes { labels };
    let mut v = (&mut log, &mut *app);
    f(&mut v)
}

fn waiting<R>(e: Engine, run: Result<Run<R>, Error>) -> tsw_host::Task<R> {
    match run.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Waiting(t) => t,
        Run::Done(_) => panic!("{e:?}: the call should wait on pick"),
    }
}

fn done<R>(e: Engine, run: Result<Run<R>, Error>) -> R {
    match run.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Done(v) => v,
        Run::Waiting(t) => panic!("{e:?}: still waiting on {}", t.waits()[0].import()),
    }
}

#[test]
fn a_borrowed_builder_and_app_state_are_lent_for_one_call() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut labels = vec!["Title".to_owned()];
        let mut app = App::default();
        for _ in 0..2 {
            with_ui(&mut labels, &mut app, |v| {
                p.call_in::<Build, (), ()>(v, "build", ())
            })
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        }
        assert_eq!(labels, ["Title", "Save", "Save"], "{e:?}");
        assert!(app.busy, "{e:?}");
        assert_eq!(app.flips, 2, "{e:?}");
        let err = p.call::<(), ()>("build", ()).expect_err("no scope");
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        assert!(err.to_string().contains("scope"), "{e:?}: {err}");
    }
}

#[test]
fn the_code_after_an_await_gets_the_scope_its_entry_point_lends() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut first = Vec::new();
        let mut second = Vec::new();
        let mut app = App::default();
        let task = waiting(
            *e,
            with_ui(&mut first, &mut app, |v| {
                p.call_async_in::<Build, (), i64>(v, "onOpen", ())
            }),
        );
        assert!(app.busy, "{e:?}");
        let v = done(
            *e,
            with_ui(&mut second, &mut app, |v| {
                p.complete_in::<Build, i64, i64>(v, task.waits()[0].ticket(), task, 41)
            }),
        );
        assert_eq!(v, 41, "{e:?}");
        assert_eq!(first, ["Before"], "{e:?}");
        assert_eq!(second, ["After"], "{e:?}");
        assert!(!app.busy, "{e:?}");
        assert_eq!(app.flips, 2, "{e:?}");
    }
}

#[test]
fn a_waiting_task_keeps_no_scope() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut labels = Vec::new();
        let mut app = App::default();
        let task = waiting(
            *e,
            with_ui(&mut labels, &mut app, |v| {
                p.call_async_in::<Build, (), i64>(v, "onOpen", ())
            }),
        );
        let Err(err) = p.complete(task.waits()[0].ticket(), task, 1_i64) else {
            panic!("{e:?}: a resumed task without a lent scope should fail");
        };
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        assert!(err.to_string().contains("scope"), "{e:?}: {err}");
        assert_eq!(labels, ["Before"], "{e:?}");
    }
}

#[test]
fn a_kept_async_function_starts_and_resumes_with_lent_scopes() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        p.call::<(), ()>("arm", ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let k = p.data().kept.clone().expect("kept");
        let mut labels = Vec::new();
        let mut app = App::default();
        let task = waiting(
            *e,
            with_ui(&mut labels, &mut app, |v| {
                p.start_in::<Build, (), i64>(v, &k, ())
            }),
        );
        let v = done(
            *e,
            with_ui(&mut labels, &mut app, |v| {
                p.complete_in::<Build, i64, i64>(v, task.waits()[0].ticket(), task, 6)
            }),
        );
        assert_eq!(v, 7, "{e:?}");
        assert_eq!(labels, ["Pressed", "Picked"], "{e:?}");
    }
}

#[test]
fn a_shared_value_that_is_not_send_is_lent_to_every_entry_point() {
    for e in Engine::ALL {
        let mut p = owned_program(*e);
        let log = Shared::default();
        let (r, back) = p.call_with::<_, (), ()>(Rc::clone(&log), "build", ());
        r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert!(Rc::ptr_eq(&back, &log), "{e:?}");
        let (r, _) = p.call_async_with::<_, (), i64>(Rc::clone(&log), "onOpen", ());
        let task = waiting(*e, r);
        let ticket = task.waits()[0].ticket();
        let (r, _) = p.complete_with(Rc::clone(&log), ticket, task, 5_i64);
        assert_eq!(done(*e, r), 5, "{e:?}");
        p.call::<(), ()>("arm", ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let k = p.data().kept.clone().expect("kept");
        let (r, _) = p.start_with(Rc::clone(&log), &k, ());
        let task = waiting(*e, r);
        let ticket = task.waits()[0].ticket();
        let (r, _) = p.complete_with(Rc::clone(&log), ticket, task, 1_i64);
        assert_eq!(done(*e, r), 2, "{e:?}");
        assert_eq!(
            *log.borrow(),
            [
                "Save",
                "busy true",
                "busy true",
                "Before",
                "busy false",
                "After",
                "Pressed",
                "Picked"
            ],
            "{e:?}"
        );
    }
}

#[test]
fn a_host_function_lends_its_scope_again_to_a_nested_call() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut labels = Vec::new();
        let mut app = App::default();
        let got = with_ui(&mut labels, &mut app, |v| {
            p.call_in::<Build, (), i64>(v, "nested", ())
        });
        assert_eq!(got.unwrap_or_else(|err| panic!("{e:?}: {err}")), 3, "{e:?}");
        assert_eq!(labels, ["Inner"], "{e:?}");
    }
}

#[test]
fn a_nested_call_does_not_reach_a_scope_its_caller_holds() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut labels = Vec::new();
        let mut app = App::default();
        let err = with_ui(&mut labels, &mut app, |v| {
            p.call_in::<Build, (), i64>(v, "hidden", ())
        })
        .expect_err("the caller holds the scope");
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        assert!(err.to_string().contains("scope"), "{e:?}: {err}");
        assert!(labels.is_empty(), "{e:?}");
        with_ui(&mut labels, &mut app, |v| {
            p.call_in::<Build, (), ()>(v, "build", ())
        })
        .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(labels, ["Save"], "{e:?}");
    }
}

#[test]
fn a_panic_while_holding_the_scope_leaves_none_behind() {
    for e in Engine::ALL {
        let mut p = lent_program(*e);
        let mut labels = Vec::new();
        let mut app = App::default();
        let err = with_ui(&mut labels, &mut app, |v| {
            p.call_in::<Build, (), ()>(v, "explode", ())
        })
        .expect_err("the host function panicked");
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        let err = p.call::<(), ()>("build", ()).expect_err("no scope");
        assert!(err.to_string().contains("scope"), "{e:?}: {err}");
        with_ui(&mut labels, &mut app, |v| {
            p.call_in::<Build, (), ()>(v, "build", ())
        })
        .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(labels, ["Save"], "{e:?}");
    }
}

#[test]
fn a_program_stays_send() {
    fn send<X: Send>(_: &X) {}
    for e in Engine::ALL {
        send(&lent_program(*e));
    }
}
