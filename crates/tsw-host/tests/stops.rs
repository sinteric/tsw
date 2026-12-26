use tsw::TrapKind;
use tsw_host::{Cx, Engine, Error, GuestFn, Host, Program, Res, Resource, Stop};

const SRC: &str = r#"
declare class Counter {
  bump(by: i64): i64;
}
declare function counter(start: i64): Counter;
declare function close(c: Counter): void;
declare function again(f: () => i64): i64;
declare function fail(n: i64): i64;
export function spin(n: i64): i64 {
  let s = 0;
  for (let i = 0; i < n; i++) {
    s = s + i;
  }
  return s;
}
export function grow(n: i64): i64 {
  const a: i64[] = [];
  for (let i = 0; i < n; i++) {
    a.push(i);
  }
  return a.length;
}
export function filled(n: i64): i64 {
  return new Array(n).fill(n).length;
}
function down(n: i64): i64 {
  return down(n + 1) + 1;
}
export function deep(n: i64): i64 {
  return down(n);
}
export function reenter(): i64 {
  return again(() => reenter());
}
export function check(n: i64): i64 {
  assert(n > 0);
  return n;
}
export function div(a: i64, b: i64): i64 {
  return idiv(a, b);
}
export function closeThenUse(n: i64): i64 {
  const c = counter(n);
  close(c);
  return c.bump(1);
}
export function callFail(n: i64): i64 {
  return fail(n);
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

#[derive(Debug)]
struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("refused")
    }
}

impl std::error::Error for Refused {}

fn program(e: Engine, sites: bool) -> Program<()> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let wasm = if sites {
        out.wasm
    } else {
        tsw::strip_sites(&out.wasm)
    };
    let mut h = Host::<()>::new(e);
    h.max_memory(2 << 20);
    h.func(
        "counter",
        |cx: &mut Cx<'_, ()>, n: i64| -> Result<Res<Counter>, Error> { cx.new_res(Counter { n }) },
    );
    h.func(
        "[method]Counter.bump",
        |cx: &mut Cx<'_, ()>, c: Res<Counter>, by: i64| -> Result<i64, Error> {
            let c = cx.res(c)?;
            c.n += by;
            Ok(c.n)
        },
    );
    h.func(
        "close",
        |cx: &mut Cx<'_, ()>, c: Res<Counter>| -> Result<(), Error> {
            cx.drop_res(c);
            Ok(())
        },
    );
    h.func(
        "again",
        |cx: &mut Cx<'_, ()>, f: GuestFn<(), i64>| -> Result<i64, Error> { cx.call(&f, ()) },
    );
    h.func("fail", |_: &mut Cx<'_, ()>, _: i64| -> Result<i64, Error> {
        Err(Error::host(Refused))
    });
    h.instantiate_wasm(&wasm, ())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn stop_of(p: &mut Program<()>, f: &str, a: &[i64], budget: Option<u64>) -> (Stop, String) {
    p.set_budget(budget);
    let r = match a {
        [x] => p.call::<(i64,), i64>(f, (*x,)),
        [x, y] => p.call::<(i64, i64), i64>(f, (*x, *y)),
        _ => p.call::<(), i64>(f, ()),
    };
    p.set_budget(None);
    let err = r.expect_err(f);
    let t = err
        .trap()
        .unwrap_or_else(|| panic!("{f}: not a trap: {err}"));
    (t.stop, t.message.clone())
}

const CASES: &[(&str, &[i64], Option<u64>, Stop)] = &[
    ("spin", &[1_000_000], Some(50), Stop::Budget),
    ("grow", &[10_000_000], None, Stop::Memory),
    ("filled", &[1 << 61], None, Stop::Memory),
    ("filled", &[-1], None, Stop::Memory),
    ("deep", &[0], None, Stop::Stack),
    ("reenter", &[], None, Stop::Nested),
    ("check", &[0], None, Stop::Guest(TrapKind::Assert)),
    ("div", &[1, 0], None, Stop::Guest(TrapKind::Divide)),
    ("closeThenUse", &[3], None, Stop::Freed),
];

#[test]
fn each_stop_is_named_with_and_without_sites() {
    for sites in [true, false] {
        for e in Engine::ALL {
            let mut p = program(*e, sites);
            for &(f, a, budget, want) in CASES {
                let (got, message) = stop_of(&mut p, f, a, budget);
                assert_eq!(got, want, "{e:?} sites={sites} {f}: {message}");
                if want == Stop::Freed {
                    assert!(
                        message.contains("Counter handle"),
                        "{e:?} sites={sites} {f}: {message}"
                    );
                } else if want == Stop::Nested {
                    assert!(
                        message.contains("more than 16 levels deep"),
                        "{e:?} sites={sites} {f}: {message}"
                    );
                } else {
                    assert_eq!(message, want.message(), "{e:?} sites={sites} {f}");
                }
            }
            assert_eq!(
                p.call::<(i64,), i64>("spin", (10,))
                    .unwrap_or_else(|err| panic!("{e:?}: {err}")),
                45,
                "{e:?} sites={sites}: the program runs again after each stop"
            );
        }
    }
}

#[test]
fn both_engines_report_the_same_message() {
    for sites in [true, false] {
        for &(f, a, budget, _) in CASES {
            let got: Vec<(Stop, String)> = Engine::ALL
                .iter()
                .map(|e| {
                    let (stop, m) = stop_of(&mut program(*e, sites), f, a, budget);
                    let m = m.split(" handle ").next().unwrap_or_default().to_owned();
                    (stop, m)
                })
                .collect();
            assert!(
                got.windows(2).all(|w| w[0] == w[1]),
                "sites={sites} {f}: {got:?}"
            );
        }
    }
}

#[test]
fn a_kept_site_names_the_place_of_the_stop() {
    for e in Engine::ALL {
        let mut p = program(*e, true);
        p.set_budget(Some(50));
        let err = p
            .call::<(i64,), i64>("spin", (1_000_000,))
            .expect_err("budget");
        let t = err.trap().unwrap_or_else(|| panic!("{e:?}: {err}"));
        assert_eq!(
            t.site.as_ref().map(|s| s.kind),
            Some(TrapKind::Budget),
            "{e:?}"
        );
        p.set_budget(None);
        let err = p.call::<(i64,), i64>("check", (0,)).expect_err("assert");
        let t = err.trap().unwrap_or_else(|| panic!("{e:?}: {err}"));
        assert_eq!(t.site.as_ref().map(|s| s.line), Some(36), "{e:?}");
    }
}

#[test]
fn a_failed_host_function_stays_a_host_error() {
    for sites in [true, false] {
        for e in Engine::ALL {
            let mut p = program(*e, sites);
            let err = p.call::<(i64,), i64>("callFail", (1,)).expect_err("fail");
            let Error::Host(inner) = &err else {
                panic!("{e:?} sites={sites}: not a host error: {err}");
            };
            assert!(
                inner.error.downcast_ref::<Refused>().is_some(),
                "{e:?}: {err}"
            );
            assert_eq!(
                inner.site.as_ref().map(|s| (s.line, s.col, s.kind)),
                sites.then_some((48, 10, TrapKind::Call)),
                "{e:?}"
            );
            let text = if sites {
                "the host function called at main.ts:48:10 failed: refused"
            } else {
                "host function failed: refused"
            };
            assert_eq!(err.to_string(), text, "{e:?}");
        }
    }
}
