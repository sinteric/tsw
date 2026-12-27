use std::time::Instant;

use tsw_host::{Answer, Cx, Engine, Host, Program, Run, Ticket};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/together.ts");
const SIZES: [i64; 3] = [3, 30, 300];
const CALLS: i64 = 9_000;
const RUNS: usize = 3;

#[derive(Default)]
struct Data {
    now: bool,
    asked: Vec<(i64, Ticket)>,
}

fn program(e: Engine, out: &tsw::Output, now: bool) -> Program<Data> {
    let mut h: Host<Data> = Host::new(e);
    h.func_async("load", |cx: &mut Cx<'_, Data>, n: i64| {
        if cx.data().now {
            return Ok(Answer::Now(n * 10));
        }
        let ticket = cx.defer();
        cx.data_mut().asked.push((n, ticket));
        Ok(Answer::Later(ticket))
    })
    .params(&["n"]);
    let data = Data {
        now,
        ..Data::default()
    };
    h.instantiate(out, data).unwrap()
}

fn finish(p: &mut Program<Data>, export: &str, n: i64) -> i64 {
    let mut run = p.call_async::<(i64,), i64>(export, (n,)).unwrap();
    loop {
        let task = match run {
            Run::Done(v) => return v,
            Run::Waiting(task) => task,
        };
        let (k, ticket) = p.data_mut().asked.pop().unwrap();
        run = p.complete(ticket, task, k * 10).unwrap();
    }
}

fn nanos_per_call(p: &mut Program<Data>, export: &str, n: i64) -> f64 {
    let rounds = CALLS / n;
    let want = 10 * n * (n - 1);
    let once = |_| {
        let t = Instant::now();
        for _ in 0..rounds {
            assert_eq!(finish(p, export, n), want, "{export} of {n}");
        }
        t.elapsed().as_secs_f64() * 1e9 / CALLS as f64
    };
    (0..RUNS).map(once).fold(f64::INFINITY, f64::min)
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    println!("== ns for each async call, fastest of {RUNS}");
    println!(
        "{:<12}{:<14}{:<10}{:>10}{:>14}",
        "engine", "answers", "in all", "in turn", "Promise.all"
    );
    for e in Engine::ALL {
        for (now, answers) in [(true, "at once"), (false, "later")] {
            for n in SIZES {
                let mut p = program(*e, &out, now);
                let turn = nanos_per_call(&mut p, "inTurn", n);
                let all = nanos_per_call(&mut p, "atOnce", n);
                let engine = format!("{e:?}");
                println!("{engine:<12}{answers:<14}{n:<10}{turn:>10.0}{all:>14.0}");
            }
        }
    }
}
