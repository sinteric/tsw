use tsw_host::{Cx, Engine, Error, GuestFn, Host, Kept, Program, Stop};

const SRC: &str = r#"
declare function button(label: string): void;
declare function later(f: () => i64): void;
declare function readNow(): i64;
declare function keepAndRead(f: () => i64): i64;
export function build(): void {
  button("Save");
  button("Open");
}
export function buildThenStop(n: i64): void {
  button("Save");
  assert(n > 0);
}
export function arm(n: i64): void {
  later(() => n * 2);
}
export function armButton(): void {
  later(() => {
    button("Late");
    return 7;
  });
}
export function armLoop(): void {
  later(() => readNow());
}
export function read(): i64 {
  return readNow() + 1;
}
export function sameCall(n: i64): i64 {
  return keepAndRead(() => n);
}
"#;

#[derive(Debug, Default, PartialEq)]
struct Build {
    labels: Vec<String>,
}

#[derive(Default)]
struct St {
    kept: Option<Kept<(), i64>>,
}

fn program(e: Engine) -> Program<St> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<St>::new(e);
    h.func(
        "button",
        |cx: &mut Cx<'_, St>, label: String| -> Result<(), Error> {
            cx.scope::<Build>()?.labels.push(label);
            Ok(())
        },
    );
    h.func(
        "later",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept = Some(k);
            Ok(())
        },
    );
    h.func("readNow", |cx: &mut Cx<'_, St>| -> Result<i64, Error> {
        let k = cx
            .data()
            .kept
            .clone()
            .ok_or_else(|| Error::host("nothing kept"))?;
        cx.run(&k, ())
    });
    h.func(
        "keepAndRead",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<i64, Error> {
            let k = cx.keep(&f)?;
            cx.run(&k, ())
        },
    );
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn a_host_function_works_on_the_scope_of_its_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let (r, scope) = p.call_with::<_, (), ()>(Build::default(), "build", ());
        r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(scope.labels, ["Save", "Open"], "{e:?}");
    }
}

#[test]
fn an_embedder_lends_its_own_state_for_one_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut ui = Build {
            labels: vec!["Title".to_owned()],
        };
        for _ in 0..2 {
            let (r, back) = p.call_with::<_, (), ()>(std::mem::take(&mut ui), "build", ());
            ui = back;
            r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        }
        assert_eq!(
            ui.labels,
            ["Title", "Save", "Open", "Save", "Open"],
            "{e:?}"
        );
    }
}

#[test]
fn the_scope_comes_back_when_the_program_stops() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let (r, scope) = p.call_with::<_, _, ()>(Build::default(), "buildThenStop", (0_i64,));
        let err = r.expect_err("assert");
        assert!(
            matches!(err.trap().map(|t| t.stop), Some(Stop::Guest(_))),
            "{e:?}: {err}"
        );
        assert_eq!(scope.labels, ["Save"], "{e:?}");
        let (r, scope) = p.call_with::<_, (), ()>(Build::default(), "build", ());
        r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(scope.labels, ["Save", "Open"], "{e:?}");
    }
}

#[test]
fn a_call_without_the_scope_is_a_host_error() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let err = p.call::<(), ()>("build", ()).expect_err("no scope");
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        assert!(err.to_string().contains("scope"), "{e:?}: {err}");
        let (r, n) = p.call_with::<_, (), ()>(5_u32, "build", ());
        let err = r.expect_err("another scope");
        assert!(matches!(err, Error::Host(_)), "{e:?}: {err}");
        assert_eq!(n, 5, "{e:?}");
        let (r, scope) = p.call_with::<_, (), ()>(Build::default(), "build", ());
        r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(scope.labels.len(), 2, "{e:?}");
    }
}

#[test]
fn a_host_function_runs_a_kept_function() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), ()>("arm", (21,))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        for _ in 0..3 {
            let got = p
                .call::<(), i64>("read", ())
                .unwrap_or_else(|err| panic!("{e:?}: {err}"));
            assert_eq!(got, 43, "{e:?}");
        }
    }
}

#[test]
fn a_kept_function_runs_with_the_scope() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(), ()>("armButton", ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let k = p.data().kept.clone().expect("kept");
        let (r, scope) = p.run_with(Build::default(), &k, ());
        assert_eq!(r.unwrap_or_else(|err| panic!("{e:?}: {err}")), 7, "{e:?}");
        assert_eq!(scope.labels, ["Late"], "{e:?}");
        let (r, scope) = p.call_with::<_, (), i64>(Build::default(), "read", ());
        assert_eq!(r.unwrap_or_else(|err| panic!("{e:?}: {err}")), 8, "{e:?}");
        assert_eq!(scope.labels, ["Late"], "{e:?}");
    }
}

#[test]
fn a_function_kept_in_the_same_call_does_not_run_yet() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let err = p
            .call::<(i64,), i64>("sameCall", (4,))
            .expect_err("not finished");
        assert!(matches!(err, Error::Type(_)), "{e:?}: {err}");
        assert!(err.to_string().contains("did not finish"), "{e:?}: {err}");
    }
}

#[test]
fn running_kept_functions_from_the_host_keeps_the_nesting_limit() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(), ()>("armLoop", ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let err = p.call::<(), i64>("read", ()).expect_err("nesting");
        assert_eq!(
            err.trap().map(|t| t.stop),
            Some(Stop::Nested),
            "{e:?}: {err}"
        );
        p.call::<(i64,), ()>("arm", (1,))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(
            p.call::<(), i64>("read", ())
                .unwrap_or_else(|err| panic!("{e:?}: {err}")),
            3,
            "{e:?}"
        );
    }
}
