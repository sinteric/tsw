use tsw_host::abi::{self, Memory, Raw};
use tsw_host::{
    Answer, Cx, Decimal, Engine, Error, Host, Places, Program, Record, Run, Ticket, Val, Wit,
};

#[derive(Record, Debug, Clone, PartialEq)]
struct Line {
    amount: Decimal,
    fee: Option<Decimal>,
}

#[derive(Default)]
struct St {
    tickets: Vec<Ticket>,
}

fn dec(s: &str) -> Decimal {
    s.parse().unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn places(n: u32) -> Places {
    Places::new(n).unwrap_or_else(|| panic!("{n} places"))
}

fn book(_: &mut Cx<'_, St>, ls: Vec<Line>) -> Result<Decimal, Error> {
    ls.iter().try_fold(Decimal::ZERO, |sum, l| {
        sum.checked_add(l.amount)
            .and_then(|s| s.checked_add(l.fee.unwrap_or(Decimal::ZERO)))
            .ok_or_else(|| Error::host("the book is too large"))
    })
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "rate",
        |_: &mut Cx<'_, St>, _code: String| -> Result<Decimal, Error> { Ok(dec("1.25")) },
    )
    .params(&["code"]);
    h.func("book", book).params(&["ls"]);
    h.func(
        "shown",
        |_: &mut Cx<'_, St>, d: Decimal, p: Places| -> Result<String, Error> {
            Ok(format!("{:.*}", p.get() as usize, d.round_dp(p.get())))
        },
    )
    .params(&["d", "p"]);
    h.func("odd", |_: &mut Cx<'_, St>| -> Result<Decimal, Error> {
        Ok(Decimal::from_parts(0, 0, 0, true, 2))
    });
    h.func_async(
        "fee",
        |cx: &mut Cx<'_, St>, now: bool| -> Result<Answer<Decimal>, Error> {
            if now {
                return Ok(Answer::Now(dec("2.50")));
            }
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    )
    .params(&["now"]);
    h.export::<(Decimal, Places), String>("total")
        .export::<(Decimal,), Decimal>("same")
        .export::<(Decimal,), Decimal>("back")
        .export::<(i64,), Option<Places>>("pick")
        .export::<(Decimal,), Vec<Line>>("lines")
        .export::<(), String>("zero")
        .export_async::<(bool,), String>("fetch");
    h
}

const DECLS: &str = "type Line = { amount: decimal; fee: decimal | null };
declare function book(ls: readonly Readonly<Line>[]): decimal;
declare function fee(now: boolean): Promise<decimal>;
declare function odd(): decimal;
declare function rate(code: string): decimal;
declare function shown(d: decimal, p: Places): string;
export declare function total(a: decimal, b: Places): string;
export declare function same(a: decimal): decimal;
export declare function back(a: decimal): decimal;
export declare function pick(a: i64): Places | null;
export declare function lines(a: decimal): readonly Readonly<Line>[];
export declare function zero(): string;
export declare function fetch(a: boolean): Promise<string>;
";

const APP: &str = r#"
export function total(a: decimal, n: Places): string {
  const r = rate("usd");
  const ls: Line[] = [
    { amount: a, fee: null },
    { amount: a.mul(r), fee: decimal("0.10") },
  ];
  return shown(book(ls), n);
}

export function same(a: decimal): decimal {
  return a;
}

export function back(a: decimal): decimal {
  return a.add(decimal("0.01"));
}

export function pick(n: i64): Places | null {
  return places(n);
}

export function lines(a: decimal): Line[] {
  return [
    { amount: a, fee: a.neg() },
    { amount: decimal("0"), fee: null },
  ];
}

export function zero(): string {
  return odd().toString();
}

export async function fetch(now: boolean): Promise<string> {
  const f = await fee(now);
  return f.add(decimal("1")).toString();
}
"#;

fn program(e: Engine) -> Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_world_declares_decimals_and_places_and_reads_them_back() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = tsw::World::from_declarations(DECLS).expect("reads back");
    assert_eq!(again.declarations(), DECLS);
}

#[test]
fn decimals_cross_to_the_host_and_back() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p
            .call::<(Decimal, Places), String>("total", (dec("10.00"), places(2)))
            .expect("total");
        assert_eq!(got, "22.60", "{e:?}");
        let got = p
            .call::<(Decimal, Places), String>("total", (dec("-3"), places(0)))
            .expect("total");
        assert_eq!(got, "-7", "{e:?}");
        assert_eq!(
            p.call::<(), String>("zero", ()).expect("zero"),
            "0.00",
            "{e:?}"
        );
    }
}

#[test]
fn every_decimal_keeps_its_digits() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for d in [
            Decimal::MAX,
            Decimal::MIN,
            Decimal::new(1, 28),
            Decimal::new(-1, 28),
            dec("-12.345"),
            dec("0.000"),
            Decimal::from_parts(0, 0, 0, true, 3),
            dec("4294967296.5"),
            dec("18446744073709551616.25"),
        ] {
            let got = p.call::<(Decimal,), Decimal>("same", (d,)).expect("same");
            assert_eq!(got.to_string(), d.to_string(), "{e:?}: {d}");
            assert_eq!(got.scale(), d.scale(), "{e:?}: {d}");
        }
        assert_eq!(
            p.call::<(Decimal,), Decimal>("back", (dec("1.999"),))
                .expect("back")
                .to_string(),
            "2.009",
            "{e:?}"
        );
        assert_eq!(
            p.call::<(Decimal,), Vec<Line>>("lines", (dec("5.5"),))
                .expect("lines"),
            vec![
                Line {
                    amount: dec("5.5"),
                    fee: Some(dec("-5.5")),
                },
                Line {
                    amount: dec("0"),
                    fee: None,
                },
            ],
            "{e:?}"
        );
    }
}

#[test]
fn places_cross_as_a_checked_count() {
    assert_eq!(Places::new(29), None);
    assert_eq!(Places::new(28).map(Places::get), Some(28));
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<(i64,), Option<Places>>("pick", (3,))
                .expect("pick"),
            Some(places(3)),
            "{e:?}"
        );
        for n in [29, -1] {
            assert_eq!(
                p.call::<(i64,), Option<Places>>("pick", (n,))
                    .expect("pick"),
                None,
                "{e:?}"
            );
        }
    }
}

#[test]
fn decimals_cross_as_values_and_async_answers() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<Vec<Val>, Option<Val>>("back", vec![Val::Decimal(dec("0.99"))])
                .expect("back with values"),
            Some(Val::Decimal(dec("1.00"))),
            "{e:?}"
        );
        let bad = p.call::<Vec<Val>, Option<Val>>("back", vec![Val::F64(0.99)]);
        assert!(matches!(bad, Err(Error::Type(_))), "{e:?}: {bad:?}");
        match p
            .call_async::<(bool,), String>("fetch", (true,))
            .expect("fetch")
        {
            Run::Done(v) => assert_eq!(v, "3.50", "{e:?}"),
            _ => panic!("{e:?}: fetch waited"),
        }
        let Run::Waiting(task) = p
            .call_async::<(bool,), String>("fetch", (false,))
            .expect("fetch")
        else {
            panic!("{e:?}: fetch did not wait");
        };
        match p
            .complete(task.waits()[0].ticket(), task, dec("0.005"))
            .expect("complete")
        {
            Run::Done(v) => assert_eq!(v, "1.005", "{e:?}"),
            _ => panic!("{e:?}: fetch did not finish"),
        }
    }
}

struct Mem(Vec<u8>);

impl Memory for Mem {
    fn memory(&mut self) -> &mut [u8] {
        &mut self.0
    }

    fn realloc(&mut self, _: i32, _: i32) -> Result<i32, Error> {
        Ok(0)
    }
}

#[test]
fn the_host_refuses_a_decimal_the_program_does_not_make() {
    let mut g = Mem(vec![0; 32]);
    let read = |g: &mut Mem, lo: i64, hi: i64| {
        abi::from_flat(g, &Wit::Decimal, &[Raw::I64(lo), Raw::I64(hi)])
    };
    assert_eq!(
        read(&mut g, 5, 2 << 32).expect("reads"),
        Val::Decimal(dec("0.05"))
    );
    for (lo, hi) in [(1, 29 << 32), (0, i64::MIN), (1, 1 << 40)] {
        let bad = read(&mut g, lo, hi);
        assert!(matches!(bad, Err(Error::Type(_))), "{lo} {hi}: {bad:?}");
    }
    let bad = abi::from_flat(&mut g, &Wit::Places, &[Raw::I32(29)]);
    assert!(matches!(bad, Err(Error::Type(_))), "{bad:?}");
}
