use std::time::Instant;

use tsw_host::{Cx, Engine, Error, Host, Res, Resource, Variant};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/unions.ts");
const CALLS: i64 = 20_000;
const ROUNDS: usize = 9;

struct Signal {
    v: String,
}

impl Resource for Signal {
    fn name() -> String {
        "Signal<string>".to_owned()
    }
}

#[derive(Variant)]
enum Text {
    Value(String),
    Signal(Res<Signal>),
}

#[derive(Variant)]
enum Num {
    Int(i64),
    Str(String),
}

fn host(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func(
        "[method]Signal<string>.get",
        |cx: &mut Cx<'_, ()>, s: Res<Signal>| -> Result<String, Error> { Ok(cx.res(s)?.v.clone()) },
    );
    h.func(
        "plain",
        |_: &mut Cx<'_, ()>, v: String| -> Result<i64, Error> {
            Ok(i64::try_from(v.len()).unwrap_or(0))
        },
    );
    h.func(
        "either",
        |cx: &mut Cx<'_, ()>, t: Text| -> Result<i64, Error> {
            let n = match t {
                Text::Value(s) => s.len(),
                Text::Signal(r) => cx.res(r)?.v.len(),
            };
            Ok(i64::try_from(n).unwrap_or(0))
        },
    );
    h.func(
        "plainNum",
        |_: &mut Cx<'_, ()>, v: i64| -> Result<i64, Error> { Ok(v & 1) },
    );
    h.func(
        "eitherNum",
        |_: &mut Cx<'_, ()>, v: Num| -> Result<i64, Error> {
            Ok(match v {
                Num::Int(n) => n & 1,
                Num::Str(s) => i64::try_from(s.len()).unwrap_or(0),
            })
        },
    );
    h
}

fn per_host_call(p: &mut tsw_host::Program<()>, name: &str, want: i64) -> f64 {
    let f = p.func::<(i64,), i64>(name).unwrap();
    let mut xs: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let t = Instant::now();
            assert_eq!(p.invoke(&f, (CALLS,)).unwrap(), want, "{name}");
            t.elapsed().as_secs_f64() * 1e9 / f64::from(u32::try_from(CALLS).unwrap())
        })
        .collect();
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    println!("ns per host call through tsw-host, median of {ROUNDS} rounds of {CALLS} calls");
    println!(
        "{:<9} {:>12} {:>19} {:>10} {:>16}",
        "engine", "string", "string | Signal", "i64", "i64 | string"
    );
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, ()).unwrap();
        let s = per_host_call(&mut p, "today", 3 * CALLS);
        let st = per_host_call(&mut p, "tagged", 3 * CALLS);
        let n = per_host_call(&mut p, "todayNum", CALLS / 2);
        let nt = per_host_call(&mut p, "taggedNum", CALLS / 2);
        let name = match e {
            Engine::Wasmi => "wasmi",
            Engine::Wasmtime => "wasmtime",
        };
        println!("{name:<9} {s:>12.1} {st:>19.1} {n:>10.1} {nt:>16.1}");
    }
}
