use std::marker::PhantomData;

use tsw_host::abi::{Reader, Writer};
use tsw_host::indexmap::{IndexMap, IndexSet};
use tsw_host::jiff::civil::{Date, DateTime, Time};
use tsw_host::jiff::{Span, Timestamp, ZonedDateTime};
use tsw_host::{Cx, DateKind, Engine, Error, Field, Host, MapKind, Val, Value, Wit};

trait Claim: 'static {
    type Sent: Value + Clone + Send + Sync;

    fn wit() -> Wit;
}

struct Claimed<C: Claim>(C::Sent, PhantomData<C>);

impl<C: Claim> Value for Claimed<C> {
    fn wit() -> Wit {
        C::wit()
    }

    fn lift(r: &mut Reader<'_, '_>, _: &Wit) -> Result<Self, Error> {
        C::Sent::lift(r, &C::Sent::wit()).map(|x| Claimed(x, PhantomData))
    }

    fn lower(&self, _: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        self.0.lower(&C::Sent::wit(), wr)
    }
}

macro_rules! claims {
    ($($name:ident: $sent:ty => $wit:expr;)*) => {
        $(
            struct $name;

            impl Claim for $name {
                type Sent = $sent;

                fn wit() -> Wit {
                    $wit
                }
            }
        )*
    };
}

fn side() -> Wit {
    Wit::Enum(None, vec!["left".into(), "right".into()])
}

fn map(kind: MapKind, key: Wit) -> Wit {
    Wit::Map(kind, Box::new(key), Box::new(Wit::S64))
}

claims! {
    Texts: Vec<(String, i64)> => map(MapKind::Map, Wit::String);
    Floats: Vec<(f64, i64)> => map(MapKind::Map, Wit::F64);
    Bag: Vec<(String, i64)> => map(MapKind::Record, Wit::String);
    Sides: Vec<(u8, i64)> => map(MapKind::Record, side());
    Part: Vec<(u8, i64)> => map(MapKind::Partial, side());
    Set: Vec<i64> => Wit::Set(Box::new(Wit::S64));
    Day: i64 => Wit::Date(DateKind::PlainDate);
    Clock: i64 => Wit::Date(DateKind::PlainTime);
    Both: (i64, i64) => Wit::Date(DateKind::PlainDateTime);
    Moment: (i64, i64) => Wit::Date(DateKind::Instant);
    Zoned: (String, i64, i64, i64) => Wit::Date(DateKind::ZonedDateTime);
    Length: ((i64, i64, i64, i64, i64), (i64, i64, i64, i64, i64)) =>
        Wit::Date(DateKind::Duration);
}

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

fn given<C: Claim>(ty: &str, read: &str, sent: &C::Sent) -> [Result<String, Error>; 4] {
    let src = format!(
        "declare function give(): {ty};
export function run(): string {{
  const x = give();
  return `${{{read}}}`;
}}
export function take(x: {ty}): string {{
  return `${{{read}}}`;
}}
"
    );
    let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{e}: {src}"));
    let on = |e: Engine| {
        let mut h = Host::<()>::new(e);
        let kept = sent.clone();
        h.func(
            "give",
            move |_: &mut Cx<'_, ()>| -> Result<Claimed<C>, Error> {
                Ok(Claimed(kept.clone(), PhantomData))
            },
        );
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        let got = p.call("run", ());
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        let taken = p.call("take", (Claimed::<C>(sent.clone(), PhantomData),));
        [got, taken]
    };
    let [a, b] = ENGINES.map(on);
    let ([a, b], [c, d]) = (a, b);
    [a, b, c, d]
}

fn fits<C: Claim>(ty: &str, read: &str, sent: C::Sent, shown: &str) {
    for got in given::<C>(ty, read, &sent) {
        assert_eq!(got.unwrap_or_else(|e| panic!("{ty}: {e}")), shown, "{ty}");
    }
}

fn stops<C: Claim>(ty: &str, sent: &[C::Sent]) {
    for (i, sent) in sent.iter().enumerate() {
        for got in given::<C>(ty, "1", sent) {
            assert!(matches!(got, Err(Error::Trap(_))), "{ty} {i}: {got:?}");
        }
    }
}

fn pairs<K: Clone + Into<T>, T>(keys: &[K]) -> Vec<(T, i64)> {
    keys.iter().cloned().map(Into::into).zip(1..).collect()
}

#[test]
fn a_key_given_twice_stops_the_program() {
    let texts = "Map<string, i64>";
    let read = "[...x].join(\";\")";
    let read = &read.replace("[...x]", "[...x].map(([k, v]) => `${k}${v}`)");
    fits::<Texts>(texts, read, pairs(&["b", "a", ""]), "b1;a2;3");
    stops::<Texts>(texts, &[pairs(&["a", "b", "a"]), pairs(&["", ""])]);
    let floats = "Map<number, i64>";
    fits::<Floats>(floats, "x.size", pairs(&[0.0, f64::NAN, 1.5]), "3");
    stops::<Floats>(
        floats,
        &[pairs(&[0.0, -0.0]), pairs(&[f64::NAN, 1.0, -f64::NAN])],
    );
    let many: Vec<i64> = (0..100).chain([57]).collect();
    fits::<Set>("Set<i64>", "x.size", many[..100].to_vec(), "100");
    stops::<Set>("Set<i64>", &[vec![4, 4], many]);
}

#[test]
fn a_record_has_each_key_once_and_no_other() {
    let read = "Object.keys(x).join()";
    fits::<Bag>(
        "Record<string, i64>",
        read,
        pairs(&["b", "2", "a"]),
        "2,b,a",
    );
    stops::<Bag>("Record<string, i64>", &[pairs(&["b", "b"])]);
    let whole = "Record<\"left\" | \"right\", i64>";
    fits::<Sides>(whole, read, pairs(&[1u8, 0]), "right,left");
    stops::<Sides>(
        whole,
        &[
            pairs(&[1u8]),
            vec![],
            pairs(&[1u8, 1]),
            pairs(&[0u8, 2]),
            pairs(&[0u8, 1, 0]),
        ],
    );
    let some = format!("Partial<{whole}>");
    fits::<Part>(&some, read, pairs(&[1u8]), "right");
    stops::<Part>(&some, &[pairs(&[1u8, 1]), pairs(&[2u8])]);
}

const DAY: i64 = 86_400_000_000_000;

#[test]
fn a_date_out_of_range_stops_the_program() {
    fits::<Day>("Temporal.PlainDate", "x", 20_813, "2026-12-26");
    fits::<Day>("Temporal.PlainDate", "x", -100_000_001, "-271821-04-19");
    stops::<Day>("Temporal.PlainDate", &[-100_000_002, 100_000_001, i64::MIN]);
    fits::<Clock>("Temporal.PlainTime", "x", DAY - 1, "23:59:59.999999999");
    stops::<Clock>("Temporal.PlainTime", &[DAY, -1, i64::MAX]);
    let both = "Temporal.PlainDateTime";
    fits::<Both>(both, "x", (0, 1_000_000_000), "1970-01-01T00:00:01");
    stops::<Both>(
        both,
        &[
            (0, DAY),
            (0, -1),
            (100_000_001, 0),
            (i64::MAX, 0),
            (-100_000_001, 0),
        ],
    );
    let moment = "Temporal.Instant";
    fits::<Moment>(moment, "x", (-1, 0), "1969-12-31T00:00:00Z");
    stops::<Moment>(
        moment,
        &[
            (0, DAY),
            (0, -1),
            (100_000_000, 1),
            (-100_000_001, 0),
            (i64::MIN, 0),
        ],
    );
}

#[test]
fn a_zone_that_does_not_fit_stops_the_program() {
    let ty = "Temporal.ZonedDateTime";
    let at = |zone: &str, offset: i64| (zone.to_owned(), 0, 0, offset);
    fits::<Zoned>(
        ty,
        "x",
        at("Asia/Seoul", 32_400),
        "1970-01-01T09:00:00+09:00[Asia/Seoul]",
    );
    fits::<Zoned>(
        ty,
        "x",
        at("-03:30", -12_600),
        "1969-12-31T20:30:00-03:30[-03:30]",
    );
    let mut late = at("UTC", 0);
    late.2 = DAY;
    stops::<Zoned>(
        ty,
        &[
            at("", 0),
            at("+09:00", 0),
            at("+9", 32_400),
            at("+24:00", 86_400),
            at("UTC", 60),
            at("Asia/Seoul", 86_400),
            at("Asia/Seoul", i64::MIN),
            at("a zone]", 0),
            late,
        ],
    );
}

#[test]
fn a_duration_that_does_not_fit_stops_the_program() {
    let ty = "Temporal.Duration";
    fits::<Length>(ty, "x", ((1, 0, 0, -0, 0), (0, 5, 0, 0, 0)), "P1YT5S");
    let none = (0, 0, 0, 0, 0);
    stops::<Length>(
        ty,
        &[
            ((1, -1, 0, 0, 0), none),
            ((1 << 32, 0, 0, 0, 0), none),
            ((0, 0, 0, i64::MAX, 0), none),
            (none, (0, 1 << 53, 0, 0, 0)),
            ((0, 0, 0, 0, 1), (0, 0, 0, 0, i64::MIN)),
        ],
    );
}

const RAW: &str = "
declare function map(xs: [i64, i64][]): i64;
declare function set(xs: i64[]): i64;
declare function day(n: i64): i64;
declare function clock(n: i64): i64;
declare function both(n: [i64, i64]): i64;
declare function moment(n: [i64, i64]): i64;
declare function zoned(n: [string, i64, i64, i64]): i64;
declare function length(n: [i64, i64, i64, i64, i64, i64, i64, i64, i64, i64]): i64;
export function maps(k: i64): i64 { return map([[1, 1], [k, 2]]); }
export function sets(k: i64): i64 { return set([1, k]); }
export function days(n: i64): i64 { return day(n); }
export function clocks(n: i64): i64 { return clock(n); }
export function boths(n: i64): i64 { return both([0, n]); }
export function moments(n: i64): i64 { return moment([0, n]); }
export function zones(n: i64): i64 { return zoned([n === 0 ? \"Asia/Seoul\" : \"No/Where\", 0, 0, 32400]); }
export function lengths(n: i64): i64 { return length([0, 0, 0, 0, 0, n, 0, 0, 0, 0]); }
";

#[test]
fn the_host_refuses_a_broken_value_of_the_program() {
    let out = tsw::compile(RAW).unwrap_or_else(|e| panic!("{e}"));
    let mut iface = out.interface.clone();
    for i in &mut iface.imports {
        let wit = match i.name.as_str() {
            "map" => map(MapKind::Map, Wit::S64),
            "set" => Wit::Set(Box::new(Wit::S64)),
            "day" => Wit::Date(DateKind::PlainDate),
            "clock" => Wit::Date(DateKind::PlainTime),
            "both" => Wit::Date(DateKind::PlainDateTime),
            "moment" => Wit::Date(DateKind::Instant),
            "zoned" => Wit::Date(DateKind::ZonedDateTime),
            _ => Wit::Date(DateKind::Duration),
        };
        i.func.params = vec![Field::new("a", wit)];
    }
    let wasm = tsw::write_interface(&out.wasm, &iface);
    for e in ENGINES {
        let mut data = Host::<()>::new(e);
        for i in &iface.imports {
            data.func_dyn(
                &i.name,
                i.func.params.clone(),
                i.func.result.clone(),
                |_: &mut Cx<'_, ()>, _| Ok::<_, Error>(Some(Val::S64(1))),
            );
        }
        for h in [typed(e), data] {
            refuses(&h, &wasm);
        }
    }
}

fn typed(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func("map", |_: &mut Cx<'_, ()>, _: IndexMap<i64, i64>| {
        Ok::<i64, Error>(1)
    });
    h.func("set", |_: &mut Cx<'_, ()>, _: IndexSet<i64>| {
        Ok::<i64, Error>(1)
    });
    h.func("day", |_: &mut Cx<'_, ()>, _: Date| Ok::<i64, Error>(1));
    h.func("clock", |_: &mut Cx<'_, ()>, _: Time| Ok::<i64, Error>(1));
    h.func("both", |_: &mut Cx<'_, ()>, _: DateTime| {
        Ok::<i64, Error>(1)
    });
    h.func("moment", |_: &mut Cx<'_, ()>, _: Timestamp| {
        Ok::<i64, Error>(1)
    });
    h.func("zoned", |_: &mut Cx<'_, ()>, _: ZonedDateTime| {
        Ok::<i64, Error>(1)
    });
    h.func("length", |_: &mut Cx<'_, ()>, _: Span| Ok::<i64, Error>(1));
    h
}

fn refuses(h: &Host<()>, wasm: &[u8]) {
    let mut p = h.instantiate_wasm(wasm, ()).expect("instantiate");
    for (name, wrong) in [
        ("maps", 1),
        ("sets", 1),
        ("days", 5_000_000),
        ("clocks", DAY),
        ("boths", DAY),
        ("moments", -1),
        ("zones", 1),
        ("lengths", i64::MAX),
    ] {
        assert_eq!(p.call::<_, i64>(name, (0i64,)).expect(name), 1, "{name}");
        let got = p.call::<_, i64>(name, (wrong,));
        assert!(matches!(got, Err(Error::Type(_))), "{name}: {got:?}");
    }
}
