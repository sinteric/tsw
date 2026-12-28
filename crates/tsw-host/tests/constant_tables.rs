use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Enum, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
declare function later(f: () => string): void;
declare function ask(): Promise<Plan>;

const LARGE = { seats: 50, price: 20.25, tags: ["a", "b"] } as const;
const PLANS = {
  free: { price: 0, seats: 1, tags: ["a"] },
  pro: { price: 9.5, seats: 5, tags: ["b", "c"] },
  team: LARGE,
} as const;
type Plan = keyof typeof PLANS;
type Row = { readonly price: number; readonly seats: i64 };

function text(plan: Plan): string {
  const row = PLANS[plan];
  return `${row.price} ${row.seats} ${row.tags.join("+")}`;
}

export function row(plan: Plan): Row {
  return PLANS[plan];
}

export function arm(plan: Plan): void {
  const row = PLANS[plan];
  later(() => `${row.price * 2} ${row.tags.length} ${text(plan)}`);
}

export async function across(): Promise<string> {
  let row = PLANS[await ask()];
  let out = `${row.price}`;
  for (let i = 0; i < 2; i++) {
    const next = await ask();
    out += ` ${row.seats}`;
    row = PLANS[next];
    out += ` ${row.price}`;
  }
  return out;
}

export function stops(plan: Plan): i64 {
  const row = PLANS[plan];
  return idiv(10, row.seats - 5);
}

export function spin(n: i64): number {
  const all = ["free", "pro", "team"] as const;
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += PLANS[all[i % 3]!].price;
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

type Later = Vec<Kept<(), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(1 << 20);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>| -> Result<Answer<Plan>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_row_goes_to_the_host_with_one_type_for_every_key() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (plan, price, seats) in [
            (Plan::Free, 0.0, 1),
            (Plan::Pro, 9.5, 5),
            (Plan::Team, 20.25, 50),
        ] {
            let got: Row = p.call("row", (plan,)).expect("runs");
            assert_eq!(got, Row { price, seats }, "{e:?} {plan:?}");
        }
    }
}

#[test]
fn a_kept_function_and_an_await_keep_a_row() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (Plan::Free,)).expect("runs");
        p.call::<_, ()>("arm", (Plan::Team,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        for (k, want) in kept.iter().zip(["0 1 0 1 a", "40.5 2 20.25 50 a+b"]) {
            p.compact().expect("compacts");
            assert_eq!(p.run(k, ()).expect("runs"), want, "{e:?}");
        }
        let mut run = p.call_async::<_, String>("across", ()).expect("starts");
        let mut answers = [Plan::Pro, Plan::Free, Plan::Team].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("three questions");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "9.5 5 0 1 20.25", "{e:?}");
    }
}

#[test]
fn a_row_that_stops_the_program_names_its_line() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (Plan::Pro,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
    }
}

#[test]
fn reading_rows_many_times_needs_no_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: f64 = p.call("spin", (900_000_i64,)).expect("fits the limit");
        assert_eq!(got.to_bits(), 8_925_000.0_f64.to_bits(), "{e:?}: {got}");
    }
}
