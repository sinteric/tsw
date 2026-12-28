use tsw_host::{
    Answer, Cx, Engine, Error, Generic, GuestFn, Host, Kept, Program, Record, Run, Stop, Ticket,
    Union, Val, Value, Wit,
};

#[derive(Record, Debug, Clone, PartialEq)]
struct Test {
    field: String,
    #[tsw(optional)]
    min: Option<i64>,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct All {
    and: Vec<Rule>,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Any {
    or: Vec<Rule>,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Not {
    not: Box<Rule>,
}

#[derive(Union, Debug, Clone, PartialEq)]
enum Rule {
    Not(Not),
    Test(Test),
    Any(Any),
    All(All),
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Pin {
    x: f64,
    y: f64,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Stop3 {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Named<T: Value> {
    name: T,
}

#[derive(Union, Debug, Clone, PartialEq)]
enum Spot {
    Text(String),
    Deep(Stop3),
    Flat(Pin),
    Named(Named<String>),
    Many(Vec<i64>),
}

#[derive(Union, Debug, Clone, PartialEq)]
enum Found<T: Value> {
    Value(Held<T>),
    Error(Failed),
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Held<T: Value> {
    value: T,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Failed {
    error: String,
}

#[derive(Default)]
struct St {
    tickets: Vec<Ticket>,
    kept: Vec<Kept<(Rule,), Rule>>,
    seen: Vec<Rule>,
}

fn test(field: &str) -> Rule {
    Rule::Test(Test {
        field: field.into(),
        min: None,
    })
}

fn text(rule: &Rule) -> String {
    let joined = |all: &[Rule], by: &str| all.iter().map(text).collect::<Vec<_>>().join(by);
    match rule {
        Rule::All(a) => format!("({})", joined(&a.and, "&")),
        Rule::Any(a) => format!("({})", joined(&a.or, "|")),
        Rule::Not(n) => format!("!{}", text(&n.not)),
        Rule::Test(t) => format!(
            "{}{}",
            t.field,
            t.min.map_or(String::new(), |n| n.to_string())
        ),
    }
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "show",
        |cx: &mut Cx<'_, St>, rule: Rule| -> Result<String, Error> {
            let shown = text(&rule);
            cx.data_mut().seen.push(rule);
            Ok(shown)
        },
    )
    .params(&["rule"]);
    h.func(
        "flip",
        |_: &mut Cx<'_, St>, rule: Rule| -> Result<Rule, Error> {
            Ok(match rule {
                Rule::Not(n) => *n.not,
                Rule::All(a) => Rule::Any(Any { or: a.and }),
                Rule::Any(a) => Rule::All(All { and: a.or }),
                rule => Rule::Not(Not {
                    not: Box::new(rule),
                }),
            })
        },
    )
    .params(&["rule"]);
    h.func(
        "spots",
        |_: &mut Cx<'_, St>, all: Vec<Option<Spot>>| -> Result<Vec<Option<Spot>>, Error> {
            Ok(all
                .into_iter()
                .rev()
                .map(|s| match s {
                    Some(Spot::Flat(p)) => Some(Spot::Deep(Stop3 {
                        x: p.x,
                        y: p.y,
                        z: 9.5,
                    })),
                    Some(Spot::Deep(p)) => Some(Spot::Flat(Pin { x: p.z, y: p.x })),
                    s => s,
                })
                .collect())
        },
    )
    .params(&["all"]);
    h.func(
        "each",
        |cx: &mut Cx<'_, St>, f: GuestFn<(Rule,), Rule>| -> Result<Rule, Error> {
            let kept = cx.keep(&f)?;
            cx.data_mut().kept.push(kept);
            cx.call(&f, (test("host"),))
        },
    )
    .params(&["f"]);
    h.func_async(
        "load",
        |cx: &mut Cx<'_, St>, rule: Rule| -> Result<Answer<Rule>, Error> {
            if let Rule::Test(_) = rule {
                return Ok(Answer::Now(rule));
            }
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    )
    .params(&["rule"]);
    h.func(
        "found",
        |_: &mut Cx<'_, St>, v: Generic<0>, ok: bool| -> Result<Found<Generic<0>>, Error> {
            Ok(if ok {
                Found::Value(Held { value: v })
            } else {
                Found::Error(Failed {
                    error: "none".into(),
                })
            })
        },
    )
    .params(&["v", "ok"]);
    h.open_exports();
    h
}

const DECLS: &str = "type Rule = All | Test | Not | Any;
type Spot = string | i64[] | Named<string> | Pin | Stop3;
type Found<T> = Failed | Held<T>;
declare function show(rule: Readonly<Rule>): string;
declare function found<T>(v: T, ok: boolean): Found<T>;";

const APP: &str = r#"
function made(n: i64): Rule {
  const one: Test = { field: "a", min: n };
  if (n % 4 === 0) return { and: [one, { or: [one, { not: { field: "b" } }] }] };
  if (n % 4 === 1) return { or: [{ field: "c" }] };
  if (n % 4 === 2) return { not: one };
  return one;
}
export function shown(n: i64): string {
  return show(made(n)) + " " + show(flip(made(n)));
}
export function wide(): string {
  const and: Rule[] = [{ field: "w", min: 3 }];
  const more = { and, note: "kept here" };
  const rule: Rule = more;
  return `${show(rule)} ${rule.and.length}`;
}
export function visits(): string {
  const deep = { x: 1.5, y: 2.5, z: 3.5 };
  return spots(["t", deep, null, { x: 4.5, y: 5.5 }, { name: "n" }, [1, 2]])
    .map((s) => {
      if (s === null) return "-";
      if (typeof s === "string") return s;
      if (Array.isArray(s)) return s.join("+");
      if ("z" in s) return `${s.x}/${s.y}/${s.z}`;
      return "name" in s ? s.name : `${s.x}/${s.y}`;
    })
    .join(" ");
}
export function kept(tag: string): string {
  return show(each((rule) => ({ and: [rule, { field: tag }] })));
}
export async function late(n: i64): Promise<Rule> {
  const before = made(n);
  const got = await load(before);
  return { or: [before, got] };
}
export function asked(ok: boolean): string {
  const got = found<Rule>({ field: "f" }, ok);
  if ("error" in got) return got.error;
  return show(got.value);
}
export function back(rule: Rule): Rule {
  return rule;
}
export function spin(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const got = flip(made(i));
    sum += "and" in got ? got.and.length : 1;
  }
  return sum;
}
"#;

fn program(e: Engine) -> Program<St> {
    let mut h = host(e);
    h.max_memory(4 << 20);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w)
        .unwrap_or_else(|err| panic!("{e:?}: {err:?}\n{}", w.declarations()));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_world_writes_and_reads_them() {
    let text = host(Engine::Wasmi).world().expect("world").declarations();
    for line in DECLS.lines() {
        assert!(text.contains(line), "{line}\n{text}");
    }
    let back = tsw::World::from_declarations(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(back.declarations(), text);
}

#[test]
fn each_form_is_a_case_of_the_enum() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let said = |r: Result<String, Error>| r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let want = ["(a4&(a4|!b)) (a4|(a4|!b))", "(c) (c)", "!a6 a6", "a7 !a7"];
        for (n, want) in (4_i64..).zip(want) {
            assert_eq!(said(p.call("shown", (n,))), want, "{e:?}");
        }
        assert_eq!(said(p.call("wide", ())), "(w3) 1", "{e:?}");
        let want = "1+2 n 4.5/5.5/9.5 - 3.5/1.5 t";
        assert_eq!(said(p.call("visits", ())), want, "{e:?}");
        assert_eq!(said(p.call("asked", (true,))), "f", "{e:?}");
        assert_eq!(said(p.call("asked", (false,))), "none", "{e:?}");
        let one = Rule::All(All {
            and: vec![test("x")],
        });
        let got: Rule = p.call("back", (one.clone(),)).expect("back");
        assert_eq!(got, one, "{e:?}");
    }
}

#[test]
fn they_go_on_after_a_wait_and_in_a_kept_function() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("kept", ("k".to_owned(),)).expect("kept");
        assert_eq!(got, "(host&k)", "{e:?}");
        let kept = p.data_mut().kept.remove(0);
        p.call::<_, i64>("spin", (3_i64,)).expect("spin");
        p.compact().expect("compact");
        let got: Rule = p.run(&kept, (test("r"),)).expect("run");
        assert_eq!(text(&got), "(r&k)", "{e:?}");
        let Run::Done(got) = p.call_async::<_, Rule>("late", (3_i64,)).expect("now") else {
            panic!("{e:?}: an answer at once ends the call")
        };
        assert_eq!(text(&got), "(a3|a3)", "{e:?}");
        let Run::Waiting(task) = p.call_async::<_, Rule>("late", (4_i64,)).expect("late") else {
            panic!("{e:?}: the call waits")
        };
        p.compact().expect("compact");
        let t = p.data_mut().tickets.remove(0);
        let Run::Done(got) = p.complete(t, task, test("z")).expect("complete") else {
            panic!("{e:?}: one wait")
        };
        assert_eq!(text(&got), "((a4&(a4|!b))|z)", "{e:?}");
    }
}

#[test]
fn a_loop_of_them_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..200 {
            p.call::<_, i64>("spin", (100_i64,)).expect("spin");
        }
    }
}

fn record(fields: &[(&str, Val)]) -> Val {
    let all = fields.iter();
    Val::Record(all.map(|(n, v)| ((*n).to_owned(), v.clone())).collect())
}

#[test]
fn a_value_from_data_fits_one_form_or_is_refused() {
    let field = || ("field", Val::String("f".into()));
    let list = |n: &'static str, all: Vec<Val>| (n, Val::List(all));
    for e in Engine::ALL {
        let mut p = program(*e);
        let one = record(&[list("or", vec![record(&[field()])])]);
        let got: Vec<Val> = vec![one.clone()];
        let got: Option<Val> = p.call("back", got).expect("one form");
        let full = record(&[field(), ("min", Val::Option(None))]);
        assert_eq!(got, Some(record(&[list("or", vec![full])])), "{e:?}");
        let wrong = [
            record(&[list("and", vec![]), list("or", vec![])]),
            record(&[list("and", vec![]), field()]),
            record(&[]),
            record(&[("min", Val::Option(None))]),
            record(&[list("and", vec![]), ("more", Val::S64(1))]),
            record(&[list("and", vec![record(&[])])]),
            record(&[("and", Val::S64(1))]),
            Val::Tagged("and".into(), vec![]),
            Val::S64(3),
        ];
        for v in wrong {
            let r: Result<Option<Val>, Error> = p.call("back", vec![v.clone()]);
            assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {v:?}: {r:?}");
        }
        let again: Option<Val> = p.call("back", vec![one]).expect("goes on");
        assert!(again.is_some(), "{e:?}");
    }
}

#[test]
fn a_host_with_other_forms_does_not_link() {
    let src = "type A = { a: i64 } | { b: i64 };
declare function give(): A;
export function f(): i64 {
  const x = give();
  return \"a\" in x ? x.a : x.b;
}";
    #[derive(Record)]
    struct A {
        a: i64,
    }
    #[derive(Record)]
    struct B {
        b: i64,
    }
    #[derive(Record)]
    struct C {
        c: i64,
    }
    #[derive(Union)]
    enum Right {
        B(B),
        A(A),
    }
    #[derive(Union)]
    enum Wrong {
        A(A),
        C(C),
    }
    #[derive(Union)]
    enum More {
        A(A),
        B(B),
        C(C),
    }
    fn links<V: Value>(e: Engine, src: &str, v: fn() -> V) -> Result<i64, Error> {
        let out = tsw::compile(src).unwrap_or_else(|err| panic!("{err:?}"));
        let mut h = Host::<()>::new(e);
        h.func("give", move |_: &mut Cx<'_, ()>| Ok::<_, Error>(v()));
        h.instantiate(&out, ())?.call("f", ())
    }
    for e in Engine::ALL {
        let got = links(*e, src, || Right::A(A { a: 5 }));
        assert_eq!(got.expect("the same forms in another order"), 5, "{e:?}");
        let got = links(*e, src, || Right::B(B { b: 6 }));
        assert_eq!(got.expect("the other form"), 6, "{e:?}");
        let got = links(*e, src, || Wrong::A(A { a: 1 }));
        assert!(matches!(got, Err(Error::Link(_))), "{e:?}: {got:?}");
        let got = links(*e, src, || Wrong::C(C { c: 1 }));
        assert!(matches!(got, Err(Error::Link(_))), "{e:?}: {got:?}");
        for v in [
            || More::A(A { a: 1 }),
            || More::B(B { b: 1 }),
            || More::C(C { c: 1 }),
        ] {
            let got = links(*e, src, v);
            assert!(matches!(got, Err(Error::Link(_))), "{e:?}: {got:?}");
        }
    }
}

#[test]
fn the_world_refuses_forms_that_nothing_tells_apart() {
    #[derive(Record)]
    struct One {
        a: i64,
    }
    #[derive(Record)]
    struct Two {
        a: String,
    }
    #[derive(Record)]
    struct Three {
        a: i64,
        #[tsw(optional)]
        b: Option<i64>,
    }
    #[derive(Union)]
    enum Types {
        One(One),
        Two(Two),
    }
    #[derive(Union)]
    enum Left {
        One(One),
        Three(Three),
    }
    fn refused<V: Value>(v: fn() -> V) {
        let mut h = Host::<()>::new(Engine::Wasmi);
        h.func("give", move |_: &mut Cx<'_, ()>| Ok::<_, Error>(v()));
        let r = h.world().map(|w| w.declarations());
        let Err(Error::World(m)) = r else {
            panic!("{r:?}")
        };
        assert!(m.contains("a field that the others lack"), "{m}");
    }
    refused(|| Types::One(One { a: 1 }));
    refused(|| Types::Two(Two { a: String::new() }));
    refused(|| Left::One(One { a: 1 }));
    refused(|| Left::Three(Three { a: 1, b: None }));
    let text = "type A = { a: i64 } | { a: i64; b?: i64 };";
    let e = tsw::World::from_declarations(text).expect_err("refused");
    assert!(e.contains("a field that the others lack"), "{e}");
}

#[test]
fn a_function_type_carries_them() {
    let src = "type Rule = { and: i64[] } | { or: i64[] };
export function pick(n: i64): (rule: Rule) => Rule {
  return (rule) => (\"and\" in rule ? { or: [...rule.and, n] } : { and: [n] });
}
export function stops(rule: Rule): i64 {
  return \"or\" in rule ? rule.or[0]! : 0;
}";
    for e in Engine::ALL {
        let out = tsw::compile(src).unwrap_or_else(|err| panic!("{err:?}"));
        let mut p = Host::<()>::new(*e).instantiate(&out, ()).expect("program");
        let Some(Val::Func(f)) = p.call::<_, Option<Val>>("pick", (3_i64,)).expect("pick") else {
            panic!("{e:?}: a function comes back")
        };
        let ty = f.func_type();
        assert!(matches!(ty.result, Some(Wit::Union(_))), "{e:?}: {ty:?}");
        let empty = record(&[("or", Val::List(vec![]))]);
        let r = p.call::<_, Option<Val>>("stops", vec![empty]);
        let Err(Error::Trap(t)) = r else {
            panic!("{e:?}: {r:?}")
        };
        assert!(matches!(t.stop, Stop::Guest(_)), "{e:?}: {:?}", t.stop);
        assert_eq!(t.site.map(|s| s.line), Some(6), "{e:?}");
    }
}
