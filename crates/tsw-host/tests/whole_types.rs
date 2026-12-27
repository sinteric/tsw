use std::collections::{BTreeMap, BTreeSet};

use tsw_host::indexmap::{IndexMap, IndexSet};
use tsw_host::jiff::civil::{Date, DateTime, Time, date, time};
use tsw_host::jiff::tz::{Offset, TimeZone};
use tsw_host::jiff::{Span, SpanFieldwise, Timestamp, ZonedDateTime};
use tsw_host::{
    Answer, Cx, Dict, Engine, Enum, Error, Field, Generic, Host, MapKind, PartialDict, Program,
    Record, Run, Ticket, Val, Wit,
};

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Size {
    Small,
    Medium,
    Large,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Row {
    name: String,
    spot: (i64, f64),
    tags: IndexSet<String>,
    due: Option<Date>,
}

#[derive(Default)]
struct St {
    tickets: Vec<Ticket>,
}

type Stock = IndexMap<String, Vec<i64>>;
type Sizes = Dict<IndexMap<Size, i64>>;

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "swap",
        |_: &mut Cx<'_, St>, (a, b): (i64, String)| -> Result<(String, i64), Error> { Ok((b, a)) },
    )
    .params(&["pair"]);
    h.func(
        "count",
        |_: &mut Cx<'_, St>, m: Stock, s: BTreeSet<i32>| -> Result<Stock, Error> {
            Ok(m.into_iter()
                .rev()
                .map(|(k, mut v)| {
                    v.extend(s.iter().map(|x| i64::from(*x)));
                    (k, v)
                })
                .collect())
        },
    )
    .params(&["m", "s"]);
    h.func(
        "sizes",
        |_: &mut Cx<'_, St>,
         d: Sizes,
         p: PartialDict<BTreeMap<Size, String>>|
         -> Result<Dict<BTreeMap<String, f64>>, Error> {
            Ok(Dict(
                d.iter()
                    .filter(|(k, _)| p.contains_key(*k))
                    .map(|(k, v)| (format!("{k:?}"), *v as f64 / 2.0))
                    .collect(),
            ))
        },
    )
    .params(&["d", "p"]);
    h.func(
        "next",
        |_: &mut Cx<'_, St>, d: Date, s: Span| -> Result<Date, Error> {
            d.checked_add(s).map_err(|e| Error::host(e.to_string()))
        },
    )
    .params(&["d", "s"]);
    h.func_async(
        "later",
        |cx: &mut Cx<'_, St>, z: ZonedDateTime| -> Result<Answer<(ZonedDateTime, Row)>, Error> {
            let _ignored = z;
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    )
    .params(&["z"]);
    h.func(
        "first",
        |_: &mut Cx<'_, St>,
         m: Vec<(Generic<0>, Generic<1>)>|
         -> Result<Option<Generic<1>>, Error> { Ok(m.into_iter().next().map(|(_, v)| v)) },
    )
    .params(&["m"]);
    h.open_exports();
    h
}

const DECLS: &str = "type Row = { name: string; spot: [i64, f64]; tags: Set<string>; due: Temporal.PlainDate | null };
type Size = \"small\" | \"medium\" | \"large\";
declare function count(m: ReadonlyMap<string, readonly i64[]>, s: ReadonlySet<i32>): Map<string, i64[]>;
declare function first<T, U>(m: readonly (readonly [T, U])[]): U | null;
declare function later(z: Temporal.ZonedDateTime): Promise<[Temporal.ZonedDateTime, Row]>;
declare function next(d: Temporal.PlainDate, s: Temporal.Duration): Temporal.PlainDate;
declare function sizes(d: Readonly<Record<Size, i64>>, p: Readonly<Partial<Record<Size, string>>>): Record<string, f64>;
declare function swap(pair: readonly [i64, string]): [string, i64];
export * from \"app\";
";

const APP: &str = r#"
export function swapped(n: i64): string {
  const [a, b] = swap([n, "x"]);
  return `${a}${b}`;
}
export function counted(): string {
  const m = new Map<string, i64[]>([["a", [1]], ["gone", [9]], ["b", []]]);
  m.delete("gone");
  const out = count(m, new Set([toI32(3), toI32(2)]));
  out.set("c", [7]);
  return [...out].map(([k, v]) => `${k}=${v.join("+")}`).join(" ");
}
export function sized(): string {
  const r = sizes({ large: 3, small: 1, medium: 2 }, { small: "s", large: "l" });
  return Object.entries(r).map(([k, v]) => `${k}:${v}`).join(" ");
}
export function dated(d: Temporal.PlainDate): Temporal.PlainDate {
  return next(d, Temporal.Duration.from({ months: 1, days: 2 }));
}
export async function waited(z: Temporal.ZonedDateTime): Promise<string> {
  const [at, row] = await later(z);
  return `${at.toPlainDateTime()} ${at.timeZoneId} ${row.name} ${row.spot[1]} ${row.tags.has("q")} ${row.due!} ${z.hour}`;
}
export function firstOf(): string {
  const at = first([["a", Temporal.PlainTime.from("10:30")], ["b", Temporal.PlainTime.from("11:00")]]);
  const m = first([[1, new Map([["k", 5]])]]);
  return `${at!} ${m!.get("k")!}`;
}

export function pair(x: [i64, string]): [i64, string] { return x; }
export function map(x: ReadonlyMap<string, i64 | null>): ReadonlyMap<string, i64 | null> { return x; }
export function numbers(x: Map<number, [boolean, i8]>): Map<number, [boolean, i8]> { return new Map(x); }
export function set(x: Set<Size>): Set<Size> { return x; }
export function flags(x: Set<boolean | null>): Set<boolean | null> { return x; }
export function record(x: Record<string, string>): Record<string, string> { return x; }
export function keyed(x: Record<Size, f32>): Record<Size, f32> { return x; }
export function partial(x: Partial<Record<Size, i64>>): Partial<Record<Size, i64>> { return x; }
export function row(x: Row): Row { return x; }
export function rows(x: (Row | null)[]): (Row | null)[] { return x; }
export function day(x: Temporal.PlainDate): Temporal.PlainDate { return x; }
export function clock(x: Temporal.PlainTime): Temporal.PlainTime { return x; }
export function both(x: Temporal.PlainDateTime | null): Temporal.PlainDateTime | null { return x; }
export function instant(x: Temporal.Instant): Temporal.Instant { return x; }
export function zoned(x: Temporal.ZonedDateTime): Temporal.ZonedDateTime { return x; }
export function lasting(x: Temporal.Duration): Temporal.Duration { return x; }
export function many(
  a: Temporal.Duration, b: Temporal.ZonedDateTime, c: Map<i64, Temporal.PlainDate>, d: [Temporal.Instant, string],
): [string, i64] {
  return [`${a} ${b.offset} ${b.toPlainTime()} ${c.get(4)!} ${d[0]} ${d[1]}`, c.size];
}
export function text(d: Temporal.PlainDate, z: Temporal.ZonedDateTime, s: Temporal.Duration): string {
  return `${d.dayOfWeek} ${z.toPlainDateTime()} ${s}`;
}
export function far(): Temporal.PlainDate { return Temporal.PlainDate.from("+020000-01-01"); }
"#;

fn program(e: Engine) -> Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn echo<T: tsw_host::Value + PartialEq + std::fmt::Debug + Clone>(
    p: &mut Program<St>,
    name: &str,
    x: T,
) {
    let got = p
        .call::<_, T>(name, (x.clone(),))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(got, x, "{name}");
}

#[test]
fn the_world_declares_them_and_reads_them_back() {
    let w = host(Engine::Wasmi)
        .world()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(w.declarations(), DECLS);
    let back = tsw::World::from_declarations(DECLS).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.declarations(), DECLS);
    assert_eq!(back.imports, w.imports);
}

fn entries<K: std::hash::Hash + Eq, V, const N: usize>(xs: [(K, V); N]) -> IndexMap<K, V> {
    xs.into_iter().collect()
}

fn zoned(text: &str) -> ZonedDateTime {
    text.parse().unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn instant(text: &str) -> Timestamp {
    text.parse().unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn row() -> Row {
    Row {
        name: "가".into(),
        spot: (-4, 1.5),
        tags: ["q", "", "나"].map(String::from).into_iter().collect(),
        due: Some(date(2026, 12, 26)),
    }
}

#[test]
fn a_program_gives_them_to_the_host_and_takes_them_back() {
    for e in ENGINES {
        let mut p = program(e);
        let got = p.call::<_, String>("swapped", (7i64,));
        assert_eq!(got.unwrap(), "x7", "{e:?}");
        let got = p.call::<_, String>("counted", ());
        assert_eq!(got.unwrap(), "b=2+3 a=1+2+3 c=7", "{e:?}");
        let got = p.call::<_, String>("sized", ());
        assert_eq!(got.unwrap(), "Large:1.5 Small:0.5", "{e:?}");
        let got = p.call::<_, Date>("dated", (date(2024, 1, 31),));
        assert_eq!(got.unwrap(), date(2024, 3, 2), "{e:?}");
        let got = p.call::<_, String>("firstOf", ());
        assert_eq!(got.unwrap(), "10:30:00 5", "{e:?}");
    }
}

#[test]
fn each_kind_comes_back_as_it_went() {
    for e in ENGINES {
        let mut p = program(e);
        let p = &mut p;
        echo(p, "pair", (i64::MIN, "text".to_owned()));
        let map = entries([("b".to_owned(), Some(1i64)), (String::new(), None)]);
        let back = p.call::<_, IndexMap<String, Option<i64>>>("map", (map.clone(),));
        assert!(back.unwrap().iter().eq(map.iter()), "{e:?}");
        echo(p, "map", IndexMap::<String, Option<i64>>::new());
        echo(
            p,
            "map",
            (0..3000i64)
                .map(|i| (i.to_string(), Some(i)))
                .collect::<BTreeMap<_, _>>(),
        );
        echo(p, "set", IndexSet::from([Size::Large, Size::Small]));
        echo(p, "flags", BTreeSet::from([None, Some(false), Some(true)]));
        let words = [("b", "1"), ("a", "")].map(|(k, v)| (k.to_owned(), v.to_owned()));
        echo(p, "record", Dict(entries(words)));
        let sizes = [
            (Size::Medium, 0.1f32),
            (Size::Small, -1.0),
            (Size::Large, 9.5),
        ];
        echo(p, "keyed", Dict(entries(sizes)));
        echo(p, "partial", PartialDict(entries([(Size::Large, 3i64)])));
        echo(p, "row", row());
        echo(p, "rows", vec![Some(row()), None, Some(row())]);
    }
}

#[test]
fn dates_come_back_as_they_went() {
    for e in ENGINES {
        let mut p = program(e);
        let p = &mut p;
        for d in [
            Date::MIN,
            Date::MAX,
            date(1969, 12, 31),
            date(1970, 1, 1),
            date(2024, 2, 29),
        ] {
            echo(p, "day", d);
        }
        for t in [Time::MIN, Time::MAX, time(9, 5, 7, 123_456_789)] {
            echo(p, "clock", t);
        }
        for t in [
            None,
            Some(DateTime::MIN),
            Some(DateTime::MAX),
            Some(date(1950, 6, 1).at(1, 2, 3, 4)),
        ] {
            echo(p, "both", t);
        }
        for t in [
            Timestamp::MIN,
            Timestamp::MAX,
            instant("1969-12-31T23:59:59.999999999Z"),
        ] {
            echo(p, "instant", t);
        }
        for text in [
            "2026-12-26T18:00:00.5+09:00[Asia/Seoul]",
            "2026-11-01T01:30:00-05:00[America/New_York]",
            "1900-01-01T00:00:00+08:27:52[Asia/Seoul]",
            "2026-01-01T00:00:00-03:30[-03:30]",
            "2026-01-01T00:00:00+00:00[UTC]",
        ] {
            let z = zoned(text);
            let back = p.call::<_, ZonedDateTime>("zoned", (z.clone(),)).unwrap();
            assert_eq!(back.to_string(), z.to_string(), "{e:?}");
            assert_eq!(back.time_zone(), z.time_zone(), "{e:?}");
        }
        for text in [
            "PT0S",
            "P1Y2M3W4DT5H6M7.008009010S",
            "-P1DT12H",
            "-PT0.000000001S",
        ] {
            let s: Span = text.parse().unwrap();
            echo(p, "lasting", s.fieldwise());
        }
    }
}

#[test]
fn a_program_reads_a_date_the_host_gives() {
    for e in ENGINES {
        let mut p = program(e);
        let z = zoned("2026-12-26T18:00:00+09:00[Asia/Seoul]");
        let s = Span::new().hours(-3).minutes(-90);
        let got = p.call::<_, String>("text", (date(2026, 12, 26), z.clone(), s));
        assert_eq!(got.unwrap(), "6 2026-12-26T18:00:00 -PT3H90M", "{e:?}");
        let days = BTreeMap::from([(4i64, date(2020, 1, 2))]);
        let end = (instant("2000-01-01T00:00:00Z"), "z".to_owned());
        let got = p.call::<_, (String, i64)>("many", (s, z, days, end));
        let want = "-PT3H90M +09:00 18:00:00 2020-01-02 2000-01-01T00:00:00Z z";
        assert_eq!(got.unwrap(), (want.to_owned(), 1), "{e:?}");
    }
}

#[test]
fn an_answer_that_comes_later_holds_them() {
    for e in ENGINES {
        let mut p = program(e);
        let z = zoned("2026-12-26T18:00:00+09:00[Asia/Seoul]");
        let run = p.call_async::<_, String>("waited", (z,)).unwrap();
        assert!(matches!(run, Run::Waiting(_)), "{e:?}");
        let at = zoned("2026-07-01T00:00:00-04:00[America/New_York]");
        let task = match run {
            Run::Waiting(t) => t,
            Run::Done(x) => panic!("{x}"),
        };
        let Run::Done(got) = p
            .complete(task.waits()[0].ticket(), task, (at, row()))
            .unwrap()
        else {
            panic!("{e:?}: still waits");
        };
        let want = "2026-07-01T00:00:00 America/New_York 가 1.5 true 2026-12-26 18";
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn values_known_at_run_time_cross_too() {
    let text = |s: &str| Val::String(s.to_owned());
    let cases = [
        ("pair", Val::Tuple(vec![Val::S64(1), text("a")])),
        (
            "numbers",
            Val::Map(vec![
                (
                    Val::F64(1.5),
                    Val::Tuple(vec![Val::Bool(true), Val::S8(-1)]),
                ),
                (
                    Val::F64(f64::INFINITY),
                    Val::Tuple(vec![Val::Bool(false), Val::S8(2)]),
                ),
            ]),
        ),
        (
            "set",
            Val::Set(vec![Val::Enum("large".into()), Val::Enum("small".into())]),
        ),
        ("record", Val::Map(vec![(text("k"), text("v"))])),
        ("day", Val::PlainDate(date(2026, 1, 1))),
        ("clock", Val::PlainTime(time(1, 2, 3, 4))),
        ("instant", Val::Instant(Timestamp::UNIX_EPOCH)),
        (
            "zoned",
            Val::ZonedDateTime(zoned("2026-12-26T18:00:00+09:00[Asia/Seoul]")),
        ),
        ("lasting", Val::Duration(SpanFieldwise(Span::new().days(3)))),
    ];
    for e in ENGINES {
        let mut p = program(e);
        for (name, v) in &cases {
            let got = p.call::<_, Option<Val>>(name, vec![v.clone()]);
            assert_eq!(got.unwrap().as_ref(), Some(v), "{e:?} {name}");
        }
    }
}

fn refused(p: &mut Program<St>, name: &str, v: Val, why: &str) {
    match p.call::<_, Option<Val>>(name, vec![v]) {
        Err(Error::Type(m)) => assert!(m.contains(why), "{name}: {m}"),
        got => panic!("{name}: {got:?}"),
    }
}

#[test]
fn what_does_not_fit_is_refused() {
    let text = |s: &str| Val::String(s.to_owned());
    for e in ENGINES {
        let mut p = program(e);
        let p = &mut p;
        let twice = vec![(text("k"), text("1")), (text("k"), text("2"))];
        refused(p, "record", Val::Map(twice), "does not fit");
        let zeros =
            [0.0, -0.0].map(|x| (Val::F64(x), Val::Tuple(vec![Val::Bool(true), Val::S8(0)])));
        refused(p, "numbers", Val::Map(zeros.into()), "does not fit");
        let size = Val::Enum("small".into());
        refused(
            p,
            "set",
            Val::Set(vec![size.clone(), size.clone()]),
            "does not fit",
        );
        refused(
            p,
            "keyed",
            Val::Map(vec![(size, Val::F32(1.0))]),
            "does not fit",
        );
        refused(p, "pair", Val::Tuple(vec![Val::S64(1)]), "does not fit");
        refused(p, "day", Val::PlainTime(Time::MIN), "does not fit");
        let one = Dict(entries([(Size::Small, 1.0f32)]));
        let got = p.call::<_, Dict<IndexMap<Size, f32>>>("keyed", (one,));
        assert!(
            matches!(&got, Err(Error::Type(m)) if m.contains("every one")),
            "{got:?}"
        );
        let got = p.call::<_, Date>("far", ());
        assert!(
            matches!(&got, Err(Error::Type(m)) if m.contains("`jiff`")),
            "{got:?}"
        );
        let zone = TimeZone::fixed(Offset::from_seconds(3601).unwrap());
        let odd = Timestamp::UNIX_EPOCH.to_zoned_datetime(zone);
        let got = p.call::<_, ZonedDateTime>("zoned", (odd,));
        assert!(
            matches!(&got, Err(Error::Type(m)) if m.contains("whole minutes")),
            "{got:?}"
        );
    }
}

#[test]
fn a_world_refuses_keys_that_are_not_simple() {
    let gives = |w: Wit| {
        let mut h = Host::<St>::new(Engine::Wasmi);
        h.func_dyn("f", vec![Field::new("x", w)], None, |_, _| Ok(None));
        h.world().map(|_| ()).unwrap_err().to_string()
    };
    let by = |kind, k| Wit::Map(kind, Box::new(k), Box::new(Wit::Bool));
    let list = Wit::List(Box::new(Wit::S64));
    assert!(gives(by(MapKind::Map, list.clone())).contains("a key of a `Map`"));
    assert!(gives(Wit::Option(Box::new(Wit::Set(Box::new(list))))).contains("`Set`"));
    assert!(gives(by(MapKind::Record, Wit::S64)).contains("a key of a `Record`"));
}
