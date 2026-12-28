use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Enum, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
declare function later(f: (at: i64) => string): void;
declare function ask(): Promise<i64>;

const LARGE = { seats: 50, price: 20.25 };
const PLANS = {
  free: { price: 0, seats: 1 },
  pro: { price: 9.5, seats: 5 },
  team: LARGE,
};
type Plan = keyof typeof PLANS;
type Row = { readonly price: number; readonly seats: i64 };
const ALL = Object.entries(PLANS);

export function names(): Plan[] {
  return Object.keys(PLANS);
}

export function rows(): readonly Row[] {
  return Object.values(PLANS);
}

export function priced(): readonly (readonly [Plan, Row])[] {
  return ALL;
}

export function arm(): void {
  const seats = Object.values(PLANS).map((p) => p.seats);
  later((at) => `${seats.join("+")} ${ALL[at]?.[0] ?? "none"} ${Object.values(LARGE).join()}`);
}

export async function across(): Promise<string> {
  let out = "";
  for (const [name, plan] of Object.entries(PLANS)) {
    const n = await ask();
    out += `${name}:${plan.price * n};`;
  }
  return out;
}

export function stops(): i64 {
  let sum = 0;
  for (const p of Object.values(PLANS)) {
    sum += idiv(10, p.seats - 5);
  }
  return sum;
}

export function spin(n: i64): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const own = Object.keys(PLANS);
    own.pop();
    for (const p of Object.values(PLANS)) sum += p.price;
    sum += own.length;
  }
  return sum;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    price: f64,
    seats: i64,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq)]
enum Plan {
    Free,
    Pro,
    Team,
}

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(4 << 20);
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
        |cx: &mut Cx<'_, Later>| -> Result<Answer<i64>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn row(price: f64, seats: i64) -> Row {
    Row { price, seats }
}

#[test]
fn the_lists_cross_to_the_host() {
    let plans = [Plan::Free, Plan::Pro, Plan::Team];
    let rows = [row(0.0, 1), row(9.5, 5), row(20.25, 50)];
    for e in Engine::ALL {
        let mut p = program(*e);
        let names: Vec<Plan> = p.call("names", ()).expect("runs");
        assert_eq!(names, plans, "{e:?}");
        let got: Vec<Row> = p.call("rows", ()).expect("runs");
        assert_eq!(got, rows, "{e:?}");
        let got: Vec<(Plan, Row)> = p.call("priced", ()).expect("runs");
        let want: Vec<(Plan, Row)> = plans.into_iter().zip(rows.clone()).collect();
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_kept_function_reads_a_listed_constant_after_compactions() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", ()).expect("runs");
        let kept = p.data_mut().remove(0);
        for (at, name) in [(0, "free"), (2, "team"), (3, "none")] {
            p.compact().expect("compacts");
            let got = p.run(&kept, (at,)).expect("runs");
            assert_eq!(got, format!("1+5+50 {name} 50,20.25"), "{e:?}");
        }
    }
}

#[test]
fn a_walk_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p.call_async::<_, String>("across", ()).expect("starts");
        let mut n = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    n += 1;
                    let ticket = task.waits()[0].ticket();
                    run = p.complete(ticket, task, n).expect("resumes");
                }
            }
        };
        assert_eq!(got, "free:0;pro:19;team:60.75;", "{e:?}");
    }
}

#[test]
fn a_stop_names_its_line_and_a_loop_of_lists_fits_the_limit() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", ()) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
        let got: f64 = p.call("spin", (20_000_i64,)).expect("fits the limit");
        assert_eq!(got.to_bits(), 635_000.0_f64.to_bits(), "{e:?}: {got}");
    }
}
