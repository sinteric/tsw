use tsw::World;
use tsw_host::{
    Answer, Cx, Engine, Enum, Error, Field, Generic, GuestFn, Host, Program, Record, Res, Resource,
    Run, Tagged, Val, Value, Wit, ts_name,
};

#[derive(Enum, Debug, PartialEq, Clone, Copy)]
enum State {
    Inbox,
    Sent,
}

#[derive(Record, Debug, PartialEq, Clone, Default)]
struct Query {
    #[tsw(optional)]
    text: Option<String>,
    #[tsw(optional)]
    state: Option<State>,
    #[tsw(optional, name = "limit")]
    most: Option<i64>,
    owner: Option<String>,
}

#[derive(Tagged, Debug, PartialEq, Clone)]
enum Step {
    Wait {
        #[tsw(optional)]
        days: Option<i64>,
    },
    Go {
        to: String,
    },
}

#[derive(Default)]
struct St {
    asked: Vec<Query>,
    steps: Vec<Step>,
}

fn host(engine: Engine) -> Host<St> {
    let mut h = Host::new(engine);
    h.func("ask", |cx: &mut Cx<'_, St>, q: Query| {
        let n = q.most.unwrap_or(50);
        cx.data_mut().asked.push(q);
        Ok(n)
    })
    .params(&["query"]);
    h.func("step", |cx: &mut Cx<'_, St>, s: Step| {
        cx.data_mut().steps.push(s.clone());
        Ok(s)
    });
    h.namespace("mail")
        .func(
            "find",
            |_: &mut Cx<'_, St>, text: String, limit: Option<i64>| Ok(format!("{text}:{limit:?}")),
        )
        .params(&["text", "limit?"]);
    h.func_async(
        "fetch",
        |cx: &mut Cx<'_, St>, text: String, state: Option<State>| {
            Ok(if text == "now" {
                Answer::Now(format!("{state:?}"))
            } else {
                Answer::Later(cx.defer())
            })
        },
    )
    .params(&["text", "state?"]);
    h.open_exports();
    h
}

const DECLS: &str = r#"type State = "inbox" | "sent";
type Query = { text?: string; state?: State; limit?: i64; owner: string | null };
type Step = { kind: "wait"; days?: i64 } | { kind: "go"; to: string };
declare function ask(query: Readonly<Query>): i64;
declare function fetch(text: string, state?: State): Promise<string>;
declare function step(a: Readonly<Step>): Step;
declare namespace mail {
  function find(text: string, limit?: i64): string;
}
export * from "app";
"#;

const SRC: &str = r#"
export function asks(): i64 {
  const all = ask({ owner: null });
  const some = ask({ text: "a", limit: 3, owner: "me" });
  return all * 100 + some;
}
export function steps(): string {
  const a = step({ kind: "wait" });
  const b = step({ kind: "wait", days: 2 });
  step({ kind: "go", to: "x" });
  const days = (s: Step) => s.kind === "wait" ? s.days ?? -1 : -2;
  return `${days(a)} ${days(b)}`;
}
export function finds(): string {
  return `${mail.find("a")} ${mail.find("b", 4)}`;
}
export async function fetches(text: string): Promise<string> {
  const a = await fetch(text);
  const b = await fetch("now", "sent");
  return `${a} ${b}`;
}
export function limits(q: Query): i64 {
  return q.limit ?? 7;
}
"#;

fn each(f: impl Fn(Program<St>)) {
    for engine in [Engine::Wasmi, Engine::Wasmtime] {
        let h = host(engine);
        let out = tsw::compile_for(SRC, &h.world().expect("world")).expect("compiles");
        f(h.instantiate(&out, St::default()).expect("instantiates"));
    }
}

#[test]
fn a_world_says_what_may_be_left_out() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = World::from_declarations(DECLS).expect("reads");
    assert_eq!(again.declarations(), DECLS);
    assert_eq!(again.types, w.types);
}

#[test]
fn a_program_leaves_fields_and_arguments_out() {
    each(|mut p| {
        assert_eq!(p.call::<(), i64>("asks", ()).expect("runs"), 5003);
        let some = Query {
            text: Some("a".into()),
            most: Some(3),
            owner: Some("me".into()),
            ..Query::default()
        };
        assert_eq!(p.data().asked, [Query::default(), some]);
        assert_eq!(p.call::<(), String>("steps", ()).expect("runs"), "-1 2");
        assert_eq!(p.data().steps[0], Step::Wait { days: None });
        assert_eq!(
            p.call::<(), String>("finds", ()).expect("runs"),
            "a:None b:Some(4)"
        );
        assert_eq!(
            p.call::<_, i64>("limits", (Query::default(),))
                .expect("runs"),
            7
        );
    });
}

#[test]
fn an_async_host_function_takes_a_left_out_argument() {
    each(|mut p| {
        let run = p.call_async::<_, String>("fetches", ("later".to_owned(),));
        let Run::Waiting(task) = run.expect("starts") else {
            panic!("the first call waits");
        };
        let Run::Done(got) = p
            .complete(task.waits()[0].ticket(), task, "x".to_owned())
            .expect("runs")
        else {
            panic!("the second answer is given at once");
        };
        assert_eq!(got, "x Some(Sent)");
        let run = p.call_async::<_, String>("fetches", ("now".to_owned(),));
        let Run::Done(got) = run.expect("runs") else {
            panic!("both answers are given at once");
        };
        assert_eq!(got, "None Some(Sent)");
    });
}

#[test]
fn only_an_option_may_be_left_out() {
    let mut h: Host<St> = Host::new(Engine::Wasmi);
    h.func("ask", |_: &mut Cx<'_, St>, q: Query| Ok(q.most))
        .params(&["query?"]);
    let e = h.world().expect_err("a record is always given");
    assert!(
        e.to_string().contains("`ask` names a parameter `query?`"),
        "{e}"
    );
}

fn text(s: &str) -> Val {
    Val::String(s.to_owned())
}

fn state(s: &str) -> Val {
    Val::Enum(s.to_owned())
}

const IN_PLACE: &str = r#"type Filter = { mailbox: ("inbox" | "sent")[]; tone?: "calm" | "loud" };
type Held<T> = { by: { kind: "one"; value: T } | { kind: "none" } };
declare function held(): Held<string>;
declare function next(from: "inbox" | "sent"): "sent" | "gone" | null;
declare function search(filter: Readonly<Filter>): { kind: "none" } | { kind: "some"; at: i64 };
declare function tell(f: (how: "calm" | "loud") => "yes" | "no"): string;
export * from "app";
"#;

fn from_text(engine: Engine) -> (World, Host<Vec<Val>>) {
    let w = World::from_declarations(IN_PLACE).expect("reads");
    let mut h: Host<Vec<Val>> = Host::new(engine);
    for f in w.imports.clone() {
        let name = f.name.clone();
        h.func_dyn(&f.name, f.params, f.result, move |cx, args| {
            cx.data_mut()
                .extend(args.iter().filter(|a| !matches!(a, Val::Func(_))).cloned());
            Ok(Some(match name.as_str() {
                "held" => Val::Record(vec![(
                    "by".into(),
                    Val::Tagged("one".into(), vec![("value".into(), text("v"))]),
                )]),
                "next" => Val::Option(match &args[0] {
                    Val::Enum(s) if s == "sent" => Some(Box::new(state("gone"))),
                    _ => None,
                }),
                "search" => Val::Tagged("some".into(), vec![("at".into(), Val::S64(4))]),
                _ => {
                    let Val::Func(f) = args[0].clone() else {
                        return Err(Error::Type("a function".into()));
                    };
                    let said = cx.call(
                        &GuestFn::<Vec<Val>, Option<Val>>::from(f),
                        vec![state("loud")],
                    )?;
                    text(&format!("{said:?}"))
                }
            }))
        });
    }
    h.open_exports();
    (w, h)
}

const USES: &str = r#"
export function run(): string {
  const none = search({ mailbox: [] });
  const both = search({ mailbox: ["sent", "inbox"], tone: "loud" });
  const at = both.kind === "some" ? both.at : 0;
  const by = held().by;
  const v = by.kind === "one" ? by.value : "-";
  return `${none.kind} ${at} ${v} ${next("inbox") ?? "nothing"} ${next("sent") ?? "nothing"}`;
}
export function tells(): string {
  return tell((how) => how === "loud" ? "yes" : "no");
}
export function flip(at: "left" | "right"): "right" | "left" {
  return at === "left" ? "right" : "left";
}
export function first(f: Filter, or?: "calm" | "loud"): string {
  return `${f.mailbox[0] ?? "empty"} ${f.tone ?? or ?? "quiet"}`;
}
"#;

#[test]
fn unions_written_in_place_cross_both_ways() {
    for engine in [Engine::Wasmi, Engine::Wasmtime] {
        let (w, h) = from_text(engine);
        assert_eq!(w.declarations(), IN_PLACE);
        let out = tsw::compile_for(USES, &w).expect("compiles");
        let mut p = h.instantiate(&out, vec![]).expect("instantiates");
        let mut call = |name: &str, args: Vec<Val>| {
            p.call::<Vec<Val>, Option<Val>>(name, args)
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        assert_eq!(call("run", vec![]), Some(text("some 4 v nothing gone")));
        assert_eq!(call("tells", vec![]), Some(text("Some(Enum(\"yes\"))")));
        assert_eq!(call("flip", vec![state("left")]), Some(state("right")));
        let filter = |fields: Vec<(&str, Val)>| {
            Val::Record(fields.into_iter().map(|(n, v)| (n.to_owned(), v)).collect())
        };
        let boxes = Val::List(vec![state("sent")]);
        let none = Val::Option(None);
        assert_eq!(
            call(
                "first",
                vec![filter(vec![("mailbox", boxes.clone())]), none.clone()]
            ),
            Some(text("sent quiet"))
        );
        let loud = Val::Option(Some(Box::new(state("loud"))));
        let calm = Val::Option(Some(Box::new(state("calm"))));
        assert_eq!(
            call(
                "first",
                vec![filter(vec![("tone", loud), ("mailbox", boxes)]), calm]
            ),
            Some(text("sent loud"))
        );
        let e = p.call::<Vec<Val>, Option<Val>>(
            "first",
            vec![filter(vec![("tone", none.clone())]), none],
        );
        assert!(matches!(e, Err(Error::Type(_))), "{e:?}");
        assert_eq!(
            p.data()[1],
            filter(vec![
                ("mailbox", Val::List(vec![state("sent"), state("inbox")])),
                ("tone", Val::Option(Some(Box::new(state("loud"))))),
            ])
        );
    }
}

#[test]
fn an_export_says_what_may_be_left_out() {
    let w = World::from_declarations(IN_PLACE).expect("reads");
    let out = tsw::compile_for(USES, &w).expect("compiles");
    let shown = |n: &str| {
        let f = &out.interface.export(n).expect("export").func;
        out.interface.ts_type(&Wit::Func(Box::new(f.clone())))
    };
    assert_eq!(
        shown("flip"),
        "(at: \"left\" | \"right\") => \"right\" | \"left\""
    );
    assert_eq!(
        shown("first"),
        "(f: Filter, or?: \"calm\" | \"loud\") => string"
    );
    let or = &out.interface.export("first").expect("first").func.params[1];
    assert_eq!(
        *or,
        Field::optional("or", Wit::Enum(None, vec!["calm".into(), "loud".into()]))
    );
}

struct Item;

impl Resource for Item {
    fn name() -> String {
        "Item".into()
    }
}

struct Held<V> {
    v: V,
    note: Option<String>,
}

impl<V: Value + Send + 'static> Resource for Held<V> {
    fn name() -> String {
        format!("Held<{}>", ts_name::<V>())
    }
}

type AnyHeld = Held<Generic<0>>;

fn with_methods(engine: Engine) -> Host<()> {
    let mut h = Host::new(engine);
    h.func("item", |cx: &mut Cx<'_, ()>| cx.new_res(Item));
    h.resource::<Item>()
        .method(
            "mark",
            |_: &mut Cx<'_, ()>, _: Res<Item>, on: Option<bool>| Ok(format!("{on:?}")),
        )
        .params(&["on?"])
        .method_async(
            "wait",
            |_: &mut Cx<'_, ()>, _: Res<Item>, text: String, days: Option<i64>| {
                Ok(Answer::Now(format!("{text} {days:?}")))
            },
        )
        .params(&["text", "days?"]);
    h.func(
        "held",
        |cx: &mut Cx<'_, ()>, v: Generic<0>, note: Option<String>| cx.new_res(Held { v, note }),
    )
    .params(&["v", "note?"]);
    h.resource::<AnyHeld>()
        .method("get", |cx: &mut Cx<'_, ()>, h: Res<AnyHeld>| {
            Ok(cx.res(h)?.v.clone())
        })
        .method("note", |cx: &mut Cx<'_, ()>, h: Res<AnyHeld>| {
            Ok(cx.res(h)?.note.clone())
        });
    h.open_exports();
    h
}

const METHODS: &str = r#"
export function marks(): string {
  const it = item();
  return `${it.mark()} ${it.mark(true)}`;
}
export async function waits(): Promise<string> {
  const it = item();
  const a = await it.wait("a");
  const b = await it.wait("b", 3);
  return `${a} ${b}`;
}
export function holds(): string {
  const a = held<"b, \"T\"" | "c<">("c<");
  const b = held([1, 2], "two");
  return `${a.get()} ${a.note() ?? "-"} ${b.get().length} ${b.note() ?? "-"}`;
}
"#;

#[test]
fn methods_and_generic_functions_take_left_out_arguments() {
    for engine in [Engine::Wasmi, Engine::Wasmtime] {
        let h = with_methods(engine);
        let out = tsw::compile_for(METHODS, &h.world().expect("world")).expect("compiles");
        let mut p = h.instantiate(&out, ()).expect("instantiates");
        let mut text = |name: &str| p.call::<(), String>(name, ()).expect("runs");
        assert_eq!(text("marks"), "None Some(true)");
        assert_eq!(text("holds"), "c< - 2 two");
        let run = p.call_async::<_, String>("waits", ()).expect("runs");
        let Run::Done(got) = run else {
            panic!("every answer is given at once");
        };
        assert_eq!(got, "a None b Some(3)");
    }
}

#[test]
fn the_text_of_a_union_reads_back() {
    let text = "type Odd = \"a\\\"b\" | \"c\\\\d\" | \"e\\nf\";\n";
    let w = World::from_declarations(text).expect("reads");
    let cases = vec!["a\"b".into(), "c\\d".into(), "e\nf".into()];
    assert_eq!(w.types[0].ty, Wit::Enum(Some("Odd".into()), cases));
    assert_eq!(w.declarations(), text);
    let src = "export function last(): Odd { return \"e\\nf\"; }\n";
    let e = tsw::compile_for(src, &w)
        .err()
        .expect("the world is closed");
    assert_eq!(e.rule, Some("export-matches-world"), "{e}");
}
