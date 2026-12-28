use std::collections::BTreeMap;
use std::fmt::Write as _;

use tsw_host::{
    Answer, Cx, Dict, Engine, Error, Field, GuestFn, Hole, Host, HostFn, Kept, PartialDict,
    Program, Record, Run, TextForm, TextForms, Val, Wit,
};

const SRC: &str = r##"
type YearMonth = `${number}-${number}`;
type RowId = `row-${i64}` | "none";
type Row = { id: RowId; month: YearMonth | null; past: YearMonth[] };
declare function first(): YearMonth;
declare function put(r: Row): Row;
declare function ask(m: YearMonth): Promise<YearMonth | null>;
declare function each(f: (id: RowId) => YearMonth): string;
declare function months(m: Map<YearMonth, RowId>): Set<YearMonth>;

export function start(): string {
  const m = first();
  return m === "2024-01" ? "January" : m;
}
export function next(id: RowId): RowId {
  return id === "none" ? "row-1" : `row-${id.length}`;
}
export function sent(n: i64): string {
  const r = put({ id: `row-${n}`, month: null, past: ["2024-01", `${n}-2`] });
  return `${r.id} ${r.month ?? "never"} ${r.past.join()}`;
}
export async function asked(m: YearMonth): Promise<YearMonth | null> {
  const got = await ask(m);
  return got;
}
export function made(n: i64): string {
  return each((id) => (id === "none" ? "0-0" : `${n}-${id.length}`));
}
export function mapped(n: i64): string {
  return [...months(new Map<YearMonth, RowId>([["1-1", "none"], [`${n}-2`, `row-${n}`]]))].join();
}
export function given(f: (m: YearMonth) => RowId): string {
  return f("5-5");
}
export function said(text: string): YearMonth {
  return text as YearMonth;
}
"##;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    id: String,
    month: Option<String>,
    past: Vec<String>,
}

fn year_month() -> Wit {
    let form = TextForm::from(Hole::Number);
    let form = form.then(&"-".into()).then(&Hole::Number.into());
    Wit::Form(TextForms::new([form]).expect("a form"))
}

fn row_id() -> Wit {
    let row = TextForm::from("row-").then(&Hole::Whole.into());
    Wit::Form(TextForms::new([row, "none".into()]).expect("a form"))
}

fn host(e: Engine) -> Host<String> {
    let mut h = Host::new(e);
    h.func("first", |cx: &mut Cx<'_, String>| Ok(cx.data().clone()));
    h.func("put", |cx: &mut Cx<'_, String>, mut r: Row| {
        r.month = Some(cx.data().clone());
        r.past.push("9-9".to_owned());
        Ok(r)
    });
    h.func_async("ask", |cx: &mut Cx<'_, String>, m: String| {
        Ok(Answer::Now((m != "0-0").then(|| cx.data().clone())))
    });
    h.func(
        "each",
        |cx: &mut Cx<'_, String>, f: GuestFn<(String,), String>| {
            let id = if cx.data() == "bad" {
                "row-x"
            } else {
                "row-77"
            };
            Ok(cx.call(&f, ("none".to_owned(),))? + &cx.call(&f, (id.to_owned(),))?)
        },
    );
    h.func(
        "months",
        |_: &mut Cx<'_, String>, m: BTreeMap<String, String>| {
            let ids: Vec<&String> = m.values().collect();
            assert_eq!(ids, ["none", "row-3"], "the map given");
            Ok(m.into_keys().collect::<std::collections::BTreeSet<_>>())
        },
    );
    h
}

fn program(e: Engine, first: &str) -> Program<String> {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    let made = host(e).instantiate(&out, first.to_owned());
    made.expect("instantiates")
}

fn type_error<T: std::fmt::Debug>(got: Result<T, Error>, has: &str) {
    let text = match got {
        Err(e) => e.to_string(),
        Ok(v) => panic!("{has}: got {v:?}"),
    };
    assert!(text.contains(has), "{text}");
}

#[test]
fn a_text_type_is_a_string_in_rust() {
    for e in Engine::ALL {
        let mut p = program(*e, "2024-01");
        let text = |s: &str| (s.to_owned(),);
        assert_eq!(p.call::<_, String>("start", ()).expect("runs"), "January");
        for (id, want) in [("none", "row-1"), ("row-1234", "row-8")] {
            assert_eq!(p.call::<_, String>("next", text(id)).expect("runs"), want);
        }
        let sent: String = p.call("sent", (3_i64,)).expect("runs");
        assert_eq!(sent, "row-3 2024-01 2024-01,3-2,9-9");
        let made: String = p.call("made", (4_i64,)).expect("runs");
        assert_eq!(made, "0-04-6");
        let mapped: String = p.call("mapped", (3_i64,)).expect("runs");
        assert_eq!(mapped, "1-1,3-2");
        let up = HostFn::new(|_: &mut Cx<'_, String>, m: String| Ok(format!("row-{}", m.len())));
        assert_eq!(p.call::<_, String>("given", (up,)).expect("runs"), "row-3");
        for (ask, answer) in [("0-0", None), ("1-1", Some("2024-01".to_owned()))] {
            let run = p.call_async::<_, Option<String>>("asked", text(ask));
            let Run::Done(got) = run.expect("runs") else {
                panic!("the host answers at once");
            };
            assert_eq!(got, answer);
        }
        let id = vec![Val::String("row-22".to_owned())];
        let val = p.call::<Vec<Val>, Option<Val>>("next", id);
        let want = Val::String("row-6".to_owned());
        assert_eq!(val.expect("runs"), Some(want));
    }
}

#[test]
fn a_text_without_the_form_does_not_go_in() {
    for e in Engine::ALL {
        let mut p = program(*e, "bad");
        let text = |s: &str| (s.to_owned(),);
        for id in ["", "row-", "row-1.5", "row-1 ", " row-1", "None", "row-1\n"] {
            let shown = format!("{id:?} has not the form");
            type_error(p.call::<_, String>("next", text(id)), &shown);
            let id = vec![Val::String(id.to_owned())];
            let val = p.call::<Vec<Val>, Option<Val>>("next", id);
            type_error(val, "does not fit");
        }
        let long = format!("row-{}", "x".repeat(100_000));
        type_error(
            p.call::<_, String>("next", text(&long)),
            "xxx\".. has not the form \"none\" | `row-${i64}`",
        );
        let form = "\"bad\" has not the form `${number}-${number}`";
        type_error(p.call::<_, String>("start", ()), form);
        type_error(p.call::<_, String>("sent", (1_i64,)), form);
        type_error(p.call::<_, String>("made", (1_i64,)), "\"row-x\" has not");
        let run = p.call_async::<_, Option<String>>("asked", text("1-1"));
        type_error(run.map(|_| ()), form);
        let up = HostFn::new(|_: &mut Cx<'_, String>, m: String| Ok(m));
        type_error(p.call::<_, String>("given", (up,)), "\"5-5\" has not");
        assert_eq!(
            p.call::<_, String>("next", text("none")).expect("runs"),
            "row-1"
        );
    }
}

#[test]
fn as_stops_the_program_at_its_line() {
    let line = SRC.lines().position(|l| l.contains("text as YearMonth"));
    let line = line.expect("the line") + 1;
    for e in Engine::ALL {
        let mut p = program(*e, "");
        for good in [
            "1-1",
            "2024-01",
            "-1--2",
            "1e5-.5",
            "+1-1.",
            "NaN--Infinity",
        ] {
            let got = p.call::<_, String>("said", (good.to_owned(),));
            assert_eq!(got.expect("runs"), good);
        }
        for bad in ["", "-", "1-", "-1", "1-1-1x", "1 -1", "0x1-1", "가-1"] {
            let got = p.call::<_, String>("said", (bad.to_owned(),));
            let Err(Error::Trap(trap)) = got else {
                panic!("{bad}: {got:?}");
            };
            assert_eq!(trap.site.expect("a site").line, line, "{bad}");
        }
    }
}

#[test]
fn the_interface_holds_the_form() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    let iface = tsw::read_interface(&out.wasm).expect("an interface");
    assert_eq!(iface, out.interface);
    let next = iface.export("next").expect("the export");
    let ty = &next.func.params[0].ty;
    assert_eq!(*ty, row_id());
    assert_eq!(iface.ts_type(ty), "RowId");
    let Wit::Form(all) = ty else {
        panic!("{ty:?}");
    };
    assert!(all.has("row-12") && all.has("none") && !all.has("row-"));
    let [none, row] = all.forms() else {
        panic!("{all:?}");
    };
    assert_eq!(none.literal(), Some("none"));
    let (start, parts) = row.parts();
    assert_eq!(
        (start, parts.collect::<Vec<_>>()),
        ("row-", vec![(Hole::Whole, "")])
    );
    let said = iface.export("said").expect("the export");
    assert_eq!(said.func.result, Some(year_month()));
    let names: Vec<&str> = iface.types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["YearMonth", "RowId", "Row"]);
}

#[test]
fn a_host_declares_text_types_from_data() {
    let mut h = Host::<()>::new(Engine::Wasmi);
    h.name_type("RowId", row_id());
    let tick = TextForm::from("`${").then(&Hole::Text.into());
    let tick = tick.then(&"\n\\}é".into());
    let odd = Wit::Form(TextForms::new([tick]).expect("a form"));
    let row = Wit::Record(vec![
        Field::new("id", row_id()),
        Field::new("odd", Wit::List(Box::new(odd))),
    ]);
    h.name_type("Row", row.clone());
    let takes = vec![Field::new("row", row)];
    h.func_dyn("next", takes, Some(row_id()), |_, vals| {
        let [Val::Record(fs)] = &vals[..] else {
            panic!("{vals:?}");
        };
        let (_, Val::String(id)) = &fs[0] else {
            panic!("{fs:?}");
        };
        Ok(Some(Val::String(id.replace("row", "ro"))))
    });
    h.export::<(i64,), String>("run");
    let world = h.world().expect("a world");
    let text = world.declarations();
    assert_eq!(
        text,
        r"type RowId = \x22none\x22 | `row-${i64}`;
type Row = { id: RowId; odd: `\`\${${string}\n\\}é`[] };
declare function next(row: Readonly<Row>): RowId;
export declare function run(a: i64): string;
"
        .replace("\\x22", "\"")
    );
    let read = tsw::World::from_declarations(&text).expect("reads back");
    assert_eq!(read, world);
    let src = "export function run(a: i64): string {
  const id: RowId = a === 1 ? \"none\" : `row-${a}`;
  return next({ id, odd: [`\\`\\${${a}\\n\\\\}é`] });
}
";
    let out = tsw::compile_for(src, &world).unwrap_or_else(|e| panic!("{e}"));
    let mut p = h.instantiate(&out, ()).expect("instantiates");
    assert_eq!(p.call::<_, String>("run", (1_i64,)).expect("runs"), "none");
    type_error(p.call::<_, String>("run", (2_i64,)), "does not fit");
}

#[test]
fn a_function_with_another_form_does_not_link() {
    let src = "declare function first(): `row-${i64}` | \"none\";
export function run(): string { return first(); }
";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
    for (result, links) in [
        (row_id(), true),
        (Wit::String, true),
        (year_month(), false),
        (Wit::S64, false),
    ] {
        let mut h = Host::<()>::new(Engine::Wasmi);
        h.func_dyn("first", vec![], Some(result.clone()), |_, _| {
            Ok(Some(Val::String("none".to_owned())))
        });
        assert_eq!(h.instantiate(&out, ()).is_ok(), links, "{result:?}");
    }
}

#[test]
fn only_an_open_text_is_a_form() {
    assert!(TextForms::new([]).is_none());
    assert!(TextForms::new(["a".into(), "b".into()]).is_none());
    assert!(TextForms::new([Hole::Text.into(), "a".into()]).is_none());
    let all = TextForms::new([Hole::Whole.into(), "1".into(), "x".into()]);
    assert_eq!(
        all.expect("a form").forms().len(),
        2,
        "`1` is a whole number"
    );
}

const KEPT: &str = r##"
type YearMonth = `${number}-${number}`;
type Row = { month: YearMonth; tags: `#${string}`[] };
declare function later(f: (n: i64) => string): void;
declare function ask(m: YearMonth): Promise<YearMonth>;
export function arm(n: i64): void {
  const month: YearMonth = `${n}-1`;
  const row: Row = { month, tags: [`#${n}`] };
  const seen = new Set<YearMonth>(["2-2", month]);
  later((d) => {
    const next: YearMonth = `${d}-2`;
    const tags: Row["tags"] = [...row.tags, `#${row.month}`];
    return `${tags.join("")} ${[...seen, next].join()}`;
  });
}
export async function across(n: i64): Promise<string> {
  const by = new Map<YearMonth, YearMonth>();
  let month: YearMonth = `${n}-0`;
  for (let i = 0; i < 3; i++) {
    const got = await ask(month);
    by.set(month, got);
    month = got === "8-8" ? `${i}-${n}` : got;
  }
  return `${month} ${[...by].map(([a, b]) => `${a}:${b}`).join()}`;
}
export function round(n: i64): i64 {
  let sum = 0;
  let month: YearMonth = "0-0";
  for (let i = 0; i < n; i++) {
    month = `${i}-${sum % 7}`;
    const said = month.toUpperCase() as YearMonth;
    sum += said.length;
  }
  return sum;
}
"##;

type Later = Vec<Kept<(i64,), String>>;

fn keeper(e: Engine) -> Program<Later> {
    let out = tsw::compile(KEPT).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(i64,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: String| -> Result<Answer<String>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(4 << 20);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_holds_texts_of_a_form() {
    for e in Engine::ALL {
        let mut p = keeper(*e);
        p.call::<(i64,), ()>("arm", (7,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        for (n, want) in [(5, "#7#7-1 2-2,7-1,5-2"), (6, "#7#7-1 2-2,7-1,6-2")] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept[0], (n,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn texts_of_a_form_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = keeper(*e);
        let run = p.call_async::<(i64,), String>("across", (6,));
        let mut run = run.expect("starts");
        let mut answers = ["3-3", "8-8", "4-4"].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let ticket = task.waits()[0].ticket();
                    let next = answers.next().expect("three questions").to_owned();
                    run = p.complete(ticket, task, next).expect("resumes");
                }
            }
        };
        assert_eq!(got, "4-4 6-0:3-3,3-3:8-8,1-6:4-4", "{e:?}");
    }
}

#[test]
fn an_answer_without_the_form_is_refused() {
    for e in Engine::ALL {
        let mut p = keeper(*e);
        let run = p.call_async::<(i64,), String>("across", (6,));
        let Run::Waiting(task) = run.expect("starts") else {
            panic!("it waits");
        };
        let ticket = task.waits()[0].ticket();
        let got = p.complete(ticket, task, "soon".to_owned()).map(|_| ());
        type_error(got, "\"soon\" has not the form");
    }
}

#[test]
fn a_loop_leaves_only_its_texts_behind() {
    for e in Engine::ALL {
        let mut p = keeper(*e);
        let sum: i64 = p.call("round", (20_000_i64,)).expect("fits in 4 MiB");
        assert_eq!(sum, 128_890, "{e:?}");
    }
}

const HOLES: [(&str, Hole); 3] = [
    ("string", Hole::Text),
    ("number", Hole::Number),
    ("i64", Hole::Whole),
];

struct Turns(u64);

impl Turns {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }

    fn text(&mut self, most: usize) -> String {
        let parts = [
            "-", "1", "20", ".", "e", "E+", "NaN", "Infinity", "é", "x", " ", "0",
        ];
        let count = self.below(most + 1);
        (0..count).map(|_| parts[self.below(parts.len())]).collect()
    }

    fn filled(&mut self, forms: &TextForms) -> String {
        let (start, more) = forms.forms()[0].parts();
        let mut text = start.to_owned();
        for (hole, after) in more {
            text += &match hole {
                Hole::Text => self.text(2),
                Hole::Number => ["1.5", "-2e3", "7", ".", "NaN"][self.below(5)].to_owned(),
                Hole::Whole => ["-3", "0", "12", "-"][self.below(4)].to_owned(),
            };
            text += after;
        }
        text
    }
}

const KEYED: &str = r#"
type YearMonth = `${number}-${number}`;
type Totals = Record<YearMonth, i64>;
type Slots = Partial<Record<"none" | `slot${i64}`, string>>;
declare function kept(r: Totals): Totals;
declare function slots(r: Slots): Slots;
declare function wait(n: i64): Promise<i64>;

export function sums(r: Totals): Totals {
  const all: Totals = { ...r, "2024-01": 1 };
  all["2024-02"] = (all["2024-02"] ?? 0) + 1;
  return kept(all);
}
export function filled(n: i64): string {
  const all = slots({ none: "-", [`slot${n}`]: "a" });
  return Object.entries(all)
    .map(([k, v]) => `${k}=${v}`)
    .join();
}
export async function later(r: Totals): Promise<i64> {
  const one = await wait(1);
  return (r["2024-02"] ?? 0) + one;
}
"#;

type Totals = Dict<BTreeMap<String, i64>>;
type Slots = PartialDict<BTreeMap<String, String>>;

fn dict(all: &[(&str, i64)]) -> Totals {
    Dict(all.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect())
}

fn keyed(e: Engine) -> Host<()> {
    let mut h = Host::new(e);
    h.func("kept", |_: &mut Cx<'_, ()>, mut r: Totals| {
        if r.0.contains_key("0-0") {
            r.0.insert("total".to_owned(), 0);
        }
        Ok(r)
    });
    h.func("slots", |_: &mut Cx<'_, ()>, mut r: Slots| {
        r.0.insert("slot9".to_owned(), "z".to_owned());
        Ok(r)
    });
    h.func_async("wait", |_: &mut Cx<'_, ()>, n: i64| Ok(Answer::Now(n)));
    h
}

#[test]
fn a_record_crosses_with_the_form_of_its_keys() {
    let out = tsw::compile(KEYED).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = keyed(*e).instantiate(&out, ()).expect("instantiates");
        let given = dict(&[("2024-02", 4), ("1-1", 5)]);
        let got: Totals = p.call("sums", (given.clone(),)).expect("runs");
        assert_eq!(got, dict(&[("1-1", 5), ("2024-01", 1), ("2024-02", 5)]));
        let got: String = p.call("filled", (3_i64,)).expect("runs");
        assert_eq!(got, "none=-,slot3=a,slot9=z");
        let Run::Done(got) = p.call_async::<_, i64>("later", (given,)).expect("runs") else {
            panic!("the host answers at once");
        };
        assert_eq!(got, 5);
        let wrong = dict(&[("2024", 1)]);
        type_error(
            p.call::<_, Totals>("sums", (wrong,)),
            "\"2024\" has not the form `${number}-${number}`",
        );
        let wrong = dict(&[("0-0", 1)]);
        type_error(
            p.call::<_, Totals>("sums", (wrong,)),
            "\"total\" has not the form `${number}-${number}`",
        );
        let entry = (Val::String("x".to_owned()), Val::S64(1));
        type_error(
            p.call::<Vec<Val>, Option<Val>>("sums", vec![Val::Map(vec![entry])]),
            "does not fit",
        );
    }
}

#[test]
fn the_program_and_the_host_agree_on_every_text() {
    let mut turns = Turns(7);
    let mut src = String::new();
    let mut all = vec![];
    for i in 0..60 {
        let mut form = TextForm::from("");
        let mut written = String::new();
        for _ in 0..=turns.below(3) {
            let (text, (name, hole)) = (turns.text(1), HOLES[turns.below(3)]);
            write!(written, "{text}${{{name}}}").expect("a string takes it");
            form = form.then(&text.as_str().into()).then(&hole.into());
        }
        let end = turns.text(1);
        form = form.then(&end.as_str().into());
        let Some(forms) = TextForms::new([form]) else {
            continue;
        };
        write!(
            src,
            "type T{i} = `{written}{end}`;
export function f{i}(text: string): boolean {{ return parseJson<T{i}>(text).ok; }}
"
        )
        .expect("a string takes it");
        all.push((i, forms));
    }
    let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    let mut p = Host::<()>::new(Engine::Wasmtime)
        .instantiate(&out, ())
        .expect("instantiates");
    let mut took = 0;
    for (i, forms) in &all {
        for turn in 0..400 {
            let text = match turn % 2 {
                0 => turns.text(6),
                _ => turns.filled(forms),
            };
            let json = format!("\"{text}\"");
            let got = p.call::<_, bool>(&format!("f{i}"), (json,));
            let has = forms.has(&text);
            assert_eq!(got.expect("runs"), has, "{text:?} {forms:?}");
            took += usize::from(has);
        }
    }
    assert!(took > 1000, "{took} texts have the form");
}
