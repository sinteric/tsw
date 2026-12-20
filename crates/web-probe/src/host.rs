use tsw::TrapKind;
use tsw_host::{
    Answer, Cx, DEFAULT_NESTED, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop, Ticket,
};

const SRC: &str = r#"
declare function scale(x: i64): i64;
declare function greet(name: string): string;
declare function later(f: () => i64): void;
declare function applyNow(f: () => i64): i64;
declare function load(k: i64): Promise<i64>;
export function useHost(a: i64): i64 {
  return scale(a) + greet("web").length;
}
export function arm(n: i64): void {
  const base = n * 10;
  const names: string[] = ["a", "b"];
  later(() => base + scale(n) + names.length);
}
export function spin(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + i;
  }
  return x;
}
function f(): i64 {
  return applyNow(() => f());
}
export function reenter(): i64 {
  return f();
}
export async function waits(n: i64): Promise<i64> {
  let x = 0;
  for (let i = 0; i < n; i++) {
    const v = await load(i);
    x = x + v;
  }
  return x;
}
"#;

pub const CALLS_HOST: u32 = 1;
pub const RUNS_KEPT: u32 = 1 << 1;
pub const STOPS_ON_BUDGET: u32 = 1 << 2;
pub const STOPS_NESTING: u32 = 1 << 3;
pub const RESUMES_ASYNC: u32 = 1 << 4;
pub const ALL: u32 = CALLS_HOST | RUNS_KEPT | STOPS_ON_BUDGET | STOPS_NESTING | RESUMES_ASYNC;

type Check = fn(&mut Program<St>) -> bool;

#[derive(Default)]
struct St {
    kept: Vec<Kept<(), i64>>,
    entries: u32,
    tickets: Vec<(Ticket, i64)>,
}

fn program() -> Option<Program<St>> {
    let out = tsw::compile(SRC).ok()?;
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func(
        "scale",
        |_: &mut Cx<'_, St>, x: i64| -> Result<i64, Error> { Ok(x * 3) },
    );
    h.func(
        "greet",
        |_: &mut Cx<'_, St>, name: String| -> Result<String, Error> { Ok(format!("hi {name}")) },
    );
    h.func(
        "later",
        |cx: &mut Cx<'_, St>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h.func(
        "applyNow",
        |cx: &mut Cx<'_, St>, g: GuestFn<(), i64>| -> Result<i64, Error> {
            cx.data_mut().entries += 1;
            cx.call(&g, ())
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, St>, k: i64| -> Result<Answer<i64>, Error> {
            let t = cx.defer();
            cx.data_mut().tickets.push((t, k));
            Ok(Answer::Later(t))
        },
    );
    h.instantiate(&out, St::default()).ok()
}

fn calls_host(p: &mut Program<St>) -> bool {
    p.call::<(i64,), i64>("useHost", (4,)).ok() == Some(12 + 6)
}

fn runs_kept(p: &mut Program<St>) -> bool {
    let armed = (1..=3).all(|n| p.call::<(i64,), ()>("arm", (n,)).is_ok());
    let kept = p.data_mut().kept.clone();
    armed
        && kept.len() == 3
        && kept
            .iter()
            .zip(1_i64..)
            .all(|(k, n)| p.run(k, ()).ok() == Some(n * 10 + n * 3 + 2))
}

fn stops_on_budget(p: &mut Program<St>) -> bool {
    p.set_budget(Some(50));
    let stopped = p
        .call::<(i64,), i64>("spin", (1_000_000,))
        .err()
        .is_some_and(|e| {
            e.trap()
                .and_then(|t| t.site.as_ref())
                .is_some_and(|s| s.kind == TrapKind::Budget)
        });
    p.set_budget(None);
    stopped && p.call::<(i64,), i64>("spin", (10,)).ok() == Some(45)
}

fn stops_nesting(p: &mut Program<St>) -> bool {
    let r = p.call::<(), i64>("reenter", ());
    let n = p.data().entries;
    r.err().and_then(|e| e.trap().map(|t| t.stop)) == Some(Stop::Nested) && n == DEFAULT_NESTED + 1
}

fn resumes_async(p: &mut Program<St>) -> bool {
    let Ok(mut run) = p.call_async::<(i64,), i64>("waits", (4,)) else {
        return false;
    };
    loop {
        match run {
            Run::Done(v) => return v == (0..4).map(|i| i * 7).sum::<i64>(),
            Run::Cancelled => return false,
            Run::Waiting(task) => {
                let Some((_, k)) = p.data_mut().tickets.pop() else {
                    return false;
                };
                match p.complete(task, k * 7) {
                    Ok(next) => run = next,
                    Err(_) => return false,
                }
            }
        }
    }
}

pub fn hosted() -> u32 {
    let Some(mut p) = program() else {
        return 0;
    };
    let checks: [(u32, Check); 5] = [
        (CALLS_HOST, calls_host),
        (RUNS_KEPT, runs_kept),
        (STOPS_ON_BUDGET, stops_on_budget),
        (STOPS_NESTING, stops_nesting),
        (RESUMES_ASYNC, resumes_async),
    ];
    checks
        .iter()
        .filter(|(_, check)| check(&mut p))
        .fold(0, |bits, (bit, _)| bits | bit)
}
