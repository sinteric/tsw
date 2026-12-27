use std::sync::Arc;

use tsw_host::{Answer, Async, Cx, Engine, Error, FuncRef, GuestFn, Host, HostFn, Kept, Run, Val};

#[derive(Default)]
struct Data {
    calls: u32,
    kept: Vec<Kept<(), i64>>,
}

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}\n{src}"))
}

fn plus(n: i64) -> HostFn<(i64,), i64> {
    HostFn::new(move |cx: &mut Cx<'_, Data>, v: i64| -> Result<i64, Error> {
        cx.data_mut().calls += 1;
        Ok(v + n)
    })
}

fn host(e: Engine) -> Host<Data> {
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h.func(
        "applyNow",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), i64>, v: i64| -> Result<i64, Error> {
            cx.call(&f, (v,))
        },
    );
    h.func(
        "scale",
        |_: &mut Cx<'_, Data>, k: i64| -> Result<HostFn<(i64,), i64>, Error> {
            Ok(HostFn::new(
                move |_: &mut Cx<'_, Data>, v: i64| -> Result<i64, Error> { Ok(v * k) },
            ))
        },
    );
    h
}

const DECLS: &str = "declare function later(f: () => i64): void;
declare function applyNow(f: (v: i64) => i64, v: i64): i64;
declare function scale(k: i64): (v: i64) => i64;
type Op = (v: i64) => i64;
";

#[test]
fn the_host_gives_a_function_to_an_export() {
    let out = build(&format!(
        "{DECLS}export function twice(f: Op, v: i64): i64 {{
  return f(f(v));
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let got: i64 = p.call("twice", (plus(10), 5_i64)).expect("runs");
        assert_eq!(got, 25, "{e:?}");
        assert_eq!(p.data().calls, 2, "{e:?}");
        assert_eq!(
            p.resources(),
            0,
            "{e:?}: a function given for one call is freed after it"
        );
    }
}

#[test]
fn a_host_function_gives_a_function() {
    let out = build(&format!(
        "{DECLS}export function go(v: i64): i64 {{
  const ops: Op[] = [scale(2), scale(3), (x) => x + 1];
  let t = v;
  for (const o of ops) {{
    t = o(t);
  }}
  return t;
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let got: i64 = p.call("go", (5_i64,)).expect("runs");
        assert_eq!(got, 5 * 2 * 3 + 1, "{e:?}");
        assert_eq!(p.resources(), 0, "{e:?}");
    }
}

#[test]
fn a_host_function_goes_back_to_the_host() {
    let out = build(&format!(
        "{DECLS}export function pass(f: Op, v: i64): i64 {{
  return applyNow(f, v) + applyNow((x) => f(x) * 2, v);
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let got: i64 = p.call("pass", (plus(1), 4_i64)).expect("runs");
        assert_eq!(got, 5 + 10, "{e:?}");
        assert_eq!(p.data().calls, 2, "{e:?}");
    }
}

#[test]
fn a_kept_function_holds_a_host_function_until_it_is_let_go() {
    let out = build(&format!(
        "{DECLS}export function arm(f: Op, k: i64): void {{
  later(() => f(k) + 1);
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let token = Arc::new(());
        let held = Arc::clone(&token);
        let f = HostFn::new(move |_: &mut Cx<'_, Data>, v: i64| -> Result<i64, Error> {
            Ok(v * 100 + i64::try_from(Arc::strong_count(&held)).unwrap_or(0))
        });
        p.call::<(HostFn<(i64,), i64>, i64), ()>("arm", (f, 3))
            .expect("runs");
        assert_eq!(
            p.resources(),
            1,
            "{e:?}: the kept function holds the host's"
        );
        let k = p.data().kept[0].clone();
        assert_eq!(k.holds().len(), 1, "{e:?}");
        assert_eq!(p.run(&k, ()).expect("runs later"), 300 + 2 + 1, "{e:?}");
        p.compact().expect("compacts");
        assert_eq!(p.run(&k, ()).expect("runs after compaction"), 303, "{e:?}");
        p.data_mut().kept.clear();
        drop(k);
        p.compact().expect("compacts");
        assert_eq!(p.resources(), 0, "{e:?}: freed with the block that held it");
        assert!(
            p.unheld().is_empty(),
            "{e:?}: tsw-host frees function handles itself"
        );
        assert_eq!(
            Arc::strong_count(&token),
            1,
            "{e:?}: the closure is dropped"
        );
    }
}

#[test]
fn an_async_host_function_value_is_awaited() {
    let out = build(
        "export async function go(f: (v: i64) => Promise<i64>, v: i64): Promise<i64> {
  const a = await f(v);
  const b = await f(a);
  return a + b;
}
",
    );
    for e in Engine::ALL {
        let mut p = Host::<Data>::new(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let f = HostFn::new_async(
            |cx: &mut Cx<'_, Data>, v: i64| -> Result<Answer<i64>, Error> {
                cx.data_mut().calls += 1;
                if v < 10 {
                    Ok(Answer::Now(v * 10))
                } else {
                    Ok(Answer::Later(cx.defer()))
                }
            },
        );
        let run = p
            .call_async::<(HostFn<(i64,), Async<i64>>, i64), i64>("go", (f, 2))
            .expect("starts");
        let Run::Waiting(task) = run else {
            panic!("{e:?}: done before its second wait");
        };
        assert!(
            task.waits()[0].import().starts_with("[call-host]"),
            "{e:?}: {}",
            task.waits()[0].import()
        );
        let got = p
            .complete(task.waits()[0].ticket(), task, 7_i64)
            .expect("resumes");
        assert_eq!(got.done(), Some(20 + 7), "{e:?}");
        assert_eq!(p.data().calls, 2, "{e:?}");
        assert_eq!(p.resources(), 1, "{e:?}: the finished task held it");
        p.compact().expect("compacts");
        assert_eq!(p.resources(), 0, "{e:?}: freed at the next compaction");
    }
}

#[test]
fn a_function_an_export_gives_is_kept_and_given_back() {
    let out = build(&format!(
        "{DECLS}export function adder(n: i64): Op {{
  const label = `add ${{n}}`;
  return (v) => v + n + label.length;
}}
export function apply(f: Op, v: i64): i64 {{
  return f(v);
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let g: GuestFn<(i64,), i64> = p.call("adder", (5_i64,)).expect("runs");
        let k = p.keep(&g).expect("a function an export gives is kept");
        p.compact().expect("compacts");
        assert_eq!(p.run(&k, (1_i64,)).expect("runs"), 1 + 5 + 5, "{e:?}");
        let back: i64 = p.call("apply", (k.clone(), 10_i64)).expect("runs");
        assert_eq!(back, 10 + 5 + 5, "{e:?}");
        let host_value: i64 = p.call("apply", (plus(3), 10_i64)).expect("runs");
        assert_eq!(host_value, 13, "{e:?}");
    }
}

#[test]
fn function_values_cross_as_val() {
    let out = build(&format!(
        "{DECLS}export function twice(f: Op, v: i64): i64 {{
  return f(f(v));
}}
export function adder(n: i64): Op {{
  return (v) => v + n;
}}
"
    ));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let f = Val::Func(FuncRef::from(plus(1)));
        let got: Option<Val> = p.call("twice", vec![f, Val::S64(5)]).expect("runs");
        assert_eq!(got, Some(Val::S64(7)), "{e:?}");
        let made: Option<Val> = p.call("adder", vec![Val::S64(4)]).expect("runs");
        let Some(Val::Func(r)) = made else {
            panic!("{e:?}: {made:?}");
        };
        let got: Option<Val> = p
            .call("twice", vec![Val::Func(r), Val::S64(1)])
            .expect("runs");
        assert_eq!(got, Some(Val::S64(9)), "{e:?}");
        let wrong = p.call::<Vec<Val>, Option<Val>>(
            "twice",
            vec![
                Val::Func(FuncRef::from(HostFn::new(
                    |_: &mut Cx<'_, Data>| -> Result<i64, Error> { Ok(0) },
                ))),
                Val::S64(1),
            ],
        );
        assert!(matches!(wrong, Err(Error::Type(_))), "{e:?}: {wrong:?}");
    }
}

#[derive(tsw_host::Record, Clone, Debug)]
struct Rule {
    name: String,
    check: HostFn<(i64,), i64>,
    extra: Option<HostFn<(i64,), i64>>,
}

#[test]
fn function_values_cross_in_records_lists_and_options() {
    let out = build(
        "type Op = (v: i64) => i64;
type Rule = { name: string; check: Op; extra: Op | null };
declare function rules(): Rule[];
declare function keepAll(ops: Op[]): i64;
export function score(v: i64): i64 {
  let total: i64 = 0;
  for (const r of rules()) {
    total = total + r.check(v) + r.name.length;
    const extra = r.extra;
    if (extra !== null) {
      total = total + extra(v);
    }
  }
  const k: i64 = 1000;
  return total + keepAll([(x) => x + k, (x) => x * 2]);
}
",
    );
    for e in Engine::ALL {
        let mut h = Host::<Data>::new(*e);
        h.func(
            "rules",
            |_: &mut Cx<'_, Data>| -> Result<Vec<Rule>, Error> {
                Ok(vec![
                    Rule {
                        name: "ab".into(),
                        check: plus(1),
                        extra: None,
                    },
                    Rule {
                        name: "c".into(),
                        check: plus(10),
                        extra: Some(plus(100)),
                    },
                ])
            },
        );
        h.func(
            "keepAll",
            |cx: &mut Cx<'_, Data>, ops: Vec<GuestFn<(i64,), i64>>| -> Result<i64, Error> {
                let mut sum = 0;
                for f in &ops {
                    sum += cx.call(f, (1_i64,))?;
                }
                Ok(sum)
            },
        );
        let mut p = h.instantiate(&out, Data::default()).expect("instantiates");
        let got: i64 = p.call("score", (5_i64,)).expect("runs");
        assert_eq!(got, (6 + 2) + (15 + 1 + 105) + (1001 + 2), "{e:?}");
        assert_eq!(p.data().calls, 3, "{e:?}");
        assert_eq!(p.resources(), 0, "{e:?}");
    }
}

#[test]
fn a_waiting_call_keeps_a_held_function_through_a_compaction() {
    let out = build(&format!(
        "{DECLS}declare function load(k: i64): Promise<i64>;
export function arm(k: i64): void {{
  const label = `n${{k}}`;
  later(() => k * 10 + label.length);
}}
export async function go(f: () => i64): Promise<i64> {{
  const v = await load(1);
  return f() + v;
}}
export function fill(n: i64): i64 {{
  const s = \"x\".repeat(n);
  return s.length;
}}
"
    ));
    for e in Engine::ALL {
        let mut h = host(*e);
        h.func_async(
            "load",
            |cx: &mut Cx<'_, Data>, _k: i64| -> Result<Answer<i64>, Error> {
                Ok(Answer::Later(cx.defer()))
            },
        );
        let mut p = h.instantiate(&out, Data::default()).expect("instantiates");
        p.call::<(i64,), ()>("arm", (1,)).expect("runs");
        p.call::<(i64,), ()>("arm", (2,)).expect("runs");
        let second = p.data().kept[1].clone();
        let Run::Waiting(task) = p
            .call_async::<(Kept<(), i64>,), i64>("go", (second.clone(),))
            .expect("starts")
        else {
            panic!("{e:?}: done before its wait");
        };
        p.data_mut().kept.remove(0);
        p.compact().expect("compacts");
        assert_eq!(p.call::<(i64,), i64>("fill", (4096,)).expect("runs"), 4096);
        let got = p
            .complete(task.waits()[0].ticket(), task, 5_i64)
            .expect("resumes");
        assert_eq!(got.done(), Some(20 + 2 + 5), "{e:?}");
        assert_eq!(p.run(&second, ()).expect("runs"), 22, "{e:?}");
    }
}
