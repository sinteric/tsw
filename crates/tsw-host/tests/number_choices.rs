use std::collections::BTreeMap;

use tsw_host::{
    Answer, Choices, Cx, Engine, Error, Field, GuestFn, Host, HostFn, Record, Val, Wit,
};

const SRC: &str = r#"
type Priority = 1 | 2 | 3;
type Rate = 0.5 | 1.0 | 2.5;
type Task = { title: string; priority: Priority; rate?: Rate; past: Priority[] };
declare function first(): Priority;
declare function rated(p: Priority): Rate;
declare function put(t: Task): Task;
declare function ask(p: Priority): Promise<Priority | null>;
declare function each(f: (p: Priority) => Rate): number;
declare function tables(m: Map<Priority, Rate>): Set<Priority>;

function name(p: Priority): string {
  switch (p) {
    case 1:
      return "low";
    case 2:
      return "mid";
    case 3:
      return "high";
  }
}
export function start(): string {
  const p = first();
  return `${name(p)} ${rated(p)}`;
}
export function raised(p: Priority): Priority {
  return p === 1 ? 2 : 3;
}
export function half(r: Rate): Rate {
  return r === 1.0 ? 0.5 : r;
}
export function sent(p: Priority): string {
  const t = put({ title: "a", priority: p, past: [1, p] });
  return `${name(t.priority)} ${t.rate ?? 0} ${t.past.map(name).join()}`;
}
export async function asked(p: Priority): Promise<Priority | null> {
  const got = await ask(p);
  return got;
}
export function summed(): number {
  return each((p) => (p === 1 ? 0.5 : 2.5));
}
export function mapped(): string {
  return [...tables(new Map<Priority, Rate>([[1, 0.5], [3, 2.5]]))].map(name).join();
}
export function given(f: (p: Priority) => Priority): string {
  return name(f(2));
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Task {
    title: String,
    priority: i64,
    #[tsw(optional)]
    rate: Option<f64>,
    past: Vec<i64>,
}

#[derive(Default)]
struct Data {
    first: i64,
    rate: f64,
}

fn whole(values: &[i64]) -> Wit {
    let values = values.iter().map(|v| *v as f64);
    Wit::Choice(Choices::new(&Wit::S64, values).expect("choices"))
}

fn rates() -> Wit {
    Wit::Choice(Choices::new(&Wit::F64, [0.5, 1.0, 2.5]).expect("choices"))
}

fn host(e: Engine) -> Host<Data> {
    let mut h = Host::new(e);
    h.func("first", |cx: &mut Cx<'_, Data>| Ok(cx.data().first));
    h.func("rated", |cx: &mut Cx<'_, Data>, _: i64| Ok(cx.data().rate));
    h.func("put", |cx: &mut Cx<'_, Data>, mut t: Task| {
        t.past.push(cx.data().first);
        t.rate = Some(cx.data().rate);
        Ok(t)
    });
    h.func_async("ask", |_: &mut Cx<'_, Data>, p: i64| {
        Ok(match p {
            1 => Answer::Now(None),
            2 => Answer::Now(Some(3_i64)),
            _ => Answer::Now(Some(4)),
        })
    });
    h.func("each", |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), f64>| {
        let last = cx.data().first;
        Ok(cx.call(&f, (1,))? + cx.call(&f, (last,))?)
    });
    h.func("tables", |_: &mut Cx<'_, Data>, m: BTreeMap<i64, f64>| {
        assert_eq!(m, BTreeMap::from([(1, 0.5), (3, 2.5)]), "the map given");
        Ok(m.into_keys().collect::<std::collections::BTreeSet<i64>>())
    });
    h
}

fn type_error<T: std::fmt::Debug>(got: Result<T, Error>, has: &str) {
    let text = match got {
        Err(e) => e.to_string(),
        Ok(v) => panic!("{has}: got {v:?}"),
    };
    assert!(text.contains(has), "{text}");
}

#[test]
fn a_choice_of_numbers_is_a_plain_number_in_rust() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let data = Data {
            first: 2,
            rate: 2.5,
        };
        let mut p = host(*e).instantiate(&out, data).expect("instantiates");
        assert_eq!(p.call::<_, String>("start", ()).expect("runs"), "mid 2.5");
        assert_eq!(p.call::<_, i64>("raised", (1_i64,)).expect("runs"), 2);
        assert_eq!(p.call::<_, f64>("half", (1.0,)).expect("runs"), 0.5);
        let sent: String = p.call("sent", (3_i64,)).expect("runs");
        assert_eq!(sent, "high 2.5 low,high,mid");
        assert_eq!(p.call::<_, f64>("summed", ()).expect("runs"), 3.0);
        assert_eq!(p.call::<_, String>("mapped", ()).expect("runs"), "low,high");
        let up = HostFn::new(|_: &mut Cx<'_, Data>, p: i64| Ok(p + 1));
        assert_eq!(p.call::<_, String>("given", (up,)).expect("runs"), "high");
        let val = p.call::<Vec<Val>, Option<Val>>("raised", vec![Val::S64(2)]);
        assert_eq!(val.expect("runs"), Some(Val::S64(3)));
        for (ask, answer) in [(1_i64, None), (2, Some(3_i64))] {
            let run = p.call_async::<_, Option<i64>>("asked", (ask,));
            let tsw_host::Run::Done(got) = run.expect("runs") else {
                panic!("the host answers at once");
            };
            assert_eq!(got, answer);
        }
    }
}

#[test]
fn a_number_outside_the_choices_does_not_go_in() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let data = Data {
            first: 4,
            rate: 0.75,
        };
        let mut p = host(*e).instantiate(&out, data).expect("instantiates");
        type_error(p.call::<_, i64>("raised", (0_i64,)), "0 is not one of");
        type_error(p.call::<_, f64>("half", (0.1,)), "0.1 is not one of");
        type_error(p.call::<_, String>("start", ()), "4 is not one of");
        type_error(p.call::<_, String>("sent", (1_i64,)), "is not one of");
        type_error(p.call::<_, f64>("summed", ()), "4 is not one of");
        type_error(
            p.call_async::<_, Option<i64>>("asked", (3_i64,))
                .map(|_| ()),
            "4 is not one of",
        );
        let up = HostFn::new(|_: &mut Cx<'_, Data>, p: i64| Ok(p + 2));
        type_error(p.call::<_, String>("given", (up,)), "4 is not one of");
        type_error(
            p.call::<Vec<Val>, Option<Val>>("raised", vec![Val::S64(7)]),
            "does not fit",
        );
        type_error(
            p.call::<Vec<Val>, Option<Val>>("raised", vec![Val::F64(1.0)]),
            "does not fit",
        );
        type_error(p.call::<_, f64>("raised", (1.0,)), "raised");
    }
}

#[test]
fn the_interface_lists_the_choices() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    let iface = tsw::read_interface(&out.wasm).expect("an interface");
    assert_eq!(iface, out.interface);
    let raised = iface.export("raised").expect("the export");
    let ty = &raised.func.params[0].ty;
    assert_eq!(*ty, whole(&[1, 2, 3]));
    let Wit::Choice(c) = ty else {
        panic!("{ty:?}");
    };
    assert_eq!(c.base(), Wit::S64);
    assert_eq!(c.values().collect::<Vec<_>>(), [1.0, 2.0, 3.0]);
    assert_eq!(iface.ts_type(ty), "Priority");
    let half = iface.export("half").expect("the export");
    assert_eq!(half.func.result, Some(rates()));
    let names: Vec<&str> = iface.types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Priority", "Rate", "Task"]);
}

#[test]
fn a_host_declares_choices_from_data() {
    let mut h = Host::<()>::new(Engine::Wasmi);
    h.name_type("Priority", whole(&[1, 2, 3]));
    let task = Wit::Record(vec![
        Field::new("priority", whole(&[1, 2, 3])),
        Field::new("rates", Wit::List(Box::new(rates()))),
    ]);
    h.name_type("Task", task.clone());
    h.func_dyn(
        "raise",
        vec![Field::new("task", task)],
        Some(whole(&[1, 2, 3])),
        |_, vals| {
            let [Val::Record(fs)] = &vals[..] else {
                panic!("{vals:?}");
            };
            let (_, Val::S64(p)) = fs[0] else {
                panic!("{fs:?}");
            };
            Ok(Some(Val::S64(p + 1)))
        },
    );
    h.export::<(i64,), String>("run");
    let world = h.world().expect("a world");
    let text = world.declarations();
    assert_eq!(
        text,
        "type Priority = 1 | 2 | 3;
type Task = { priority: Priority; rates: (0.5 | 1.0 | 2.5)[] };
declare function raise(task: Readonly<Task>): Priority;
export declare function run(a: i64): string;
"
    );
    let read = tsw::World::from_declarations(&text).expect("reads back");
    assert_eq!(read, world);
    let src = "export function run(a: i64): string {
  const p: Priority = a === 1 ? 1 : 3;
  const next = raise({ priority: p, rates: [0.5] });
  return next === 2 ? \"two\" : `${next}`;
}
";
    let out = tsw::compile_for(src, &world).unwrap_or_else(|e| panic!("{e}"));
    let mut p = h.instantiate(&out, ()).expect("instantiates");
    assert_eq!(p.call::<_, String>("run", (1_i64,)).expect("runs"), "two");
    type_error(p.call::<_, String>("run", (2_i64,)), "does not fit");
}

#[test]
fn a_function_with_other_choices_does_not_link() {
    let src = "declare function first(): 1 | 2;
export function run(): i64 { return first(); }
";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
    for (result, links) in [
        (whole(&[2, 1]), true),
        (Wit::S64, true),
        (whole(&[1, 2, 3]), false),
        (Wit::F64, false),
        (Wit::S32, false),
    ] {
        let mut h = Host::<()>::new(Engine::Wasmi);
        h.func_dyn("first", vec![], Some(result.clone()), |_, _| {
            Ok(Some(Val::S64(1)))
        });
        assert_eq!(h.instantiate(&out, ()).is_ok(), links, "{result:?}");
    }
}

#[test]
fn only_numbers_that_a_type_can_hold_are_choices() {
    assert!(Choices::new(&Wit::S64, []).is_none());
    assert!(Choices::new(&Wit::S64, [0.5]).is_none());
    assert!(Choices::new(&Wit::S64, [9_007_199_254_740_992.0]).is_none());
    assert!(Choices::new(&Wit::F64, [f64::NAN]).is_none());
    assert!(Choices::new(&Wit::F64, [f64::INFINITY]).is_none());
    assert!(Choices::new(&Wit::U8, [1.0]).is_none());
    let c = Choices::new(&Wit::F64, [2.0, -0.0, 0.0, 2.0]).expect("choices");
    assert_eq!(c.values().collect::<Vec<_>>(), [0.0, 2.0]);
    assert!(c.has(-0.0) && !c.has(1.0));
}

#[test]
fn a_function_from_the_host_is_called_by_a_wider_type() {
    let src = r#"
type Priority = 1 | 2 | 3;
declare function keep(f: (p: Priority) => Priority): void;
function twice(f: (p: 1 | 2) => i64): i64 {
  return f(1) + f(2);
}
async function wait(f: (p: 2) => Promise<i64>): Promise<i64> {
  const got = await f(2);
  return got * 10;
}
export function run(f: (p: Priority) => Priority): i64 {
  keep(f);
  return twice(f);
}
export async function later(f: (p: Priority) => Promise<Priority>): Promise<i64> {
  const got = await wait(f);
  return got;
}
"#;
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
    let run = out.interface.export("run").expect("the export");
    assert_eq!(
        run.hosts,
        [
            "[call-host](a: 1 | 2 | 3) => 1 | 2 | 3",
            "[call-host](a: 1 | 2) => i64",
            "keep"
        ]
    );
    for e in Engine::ALL {
        let mut h = Host::<i64>::new(*e);
        h.func("keep", |cx: &mut Cx<'_, i64>, f: GuestFn<(i64,), i64>| {
            let got = cx.call(&f, (3,))?;
            *cx.data_mut() += got;
            Ok(())
        });
        let mut p = h.instantiate(&out, 0).expect("instantiates");
        let up = HostFn::new(|_: &mut Cx<'_, i64>, p: i64| Ok(4 - p));
        assert_eq!(p.call::<_, i64>("run", (up,)).expect("runs"), 5);
        assert_eq!(*p.data(), 1);
        let up = HostFn::new_async(|_: &mut Cx<'_, i64>, p: i64| Ok(Answer::Now(p + 1)));
        let run = p.call_async::<_, i64>("later", (up,)).expect("runs");
        assert!(matches!(run, tsw_host::Run::Done(30)));
    }
}
