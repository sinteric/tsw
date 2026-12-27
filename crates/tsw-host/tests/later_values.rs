use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
type Spot = { x: i64; name: string };
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

class Desk {
  count = 0;
  total = 0;
  names = ["first"];
  by = new Map([["a", 1]]);
  at = { x: 1, name: "at" };
  readonly step = 2;

  constructor(
    readonly spot: Spot,
    private on: (n: i64) => i64,
  ) {}

  add(price: number): string {
    this.count += this.step;
    this.total += price;
    this.names.push(`${this.on(this.count)}`);
    this.by.set("b", this.count);
    return `${this.count} ${this.total} ${this.names.join(",")} ${this.by.size} ${this.spot.name}`;
  }
}

export function arm(spot: Spot, times: i64): void {
  let label: string;
  let list: i64[];
  if (times > 2) {
    label = `many ${spot.name}`;
    list = [times];
  } else {
    label = `few ${spot.name}`;
    list = [];
  }
  spot = { ...spot, name: "changed" };
  times *= 10;
  const desk = new Desk(spot, (n) => n * 3);
  desk.add(0.5);
  later((n) => {
    n += times;
    return `${label} ${list.length} ${n} ${desk.names.join(",")} ${desk.spot.name} ${desk.total}`;
  });
}

export async function across(name: string, n: i64): Promise<string> {
  let text: string;
  let list: string[];
  let seen: Map<string, i64>;
  let price: decimal;
  let run: (n: i64) => i64;
  let spot: Spot | null;
  const desk = new Desk({ x: 1, name }, (k) => k + 1);
  n += await ask(n);
  name += "!";
  text = `${name} ${n}`;
  n = await ask(n);
  list = [text, name];
  spot = null;
  desk.add(1.5);
  n += await ask(n);
  seen = new Map([[name, n]]);
  price = decimal("1.25");
  run = (k) => k * 2;
  name = "gone";
  await ask(0);
  return `${list.join("/")} ${seen.size} ${price} ${run(n)} ${spot === null} ${desk.add(1)} ${name}`;
}

function* counted(from: i64): Generator<string> {
  let last: string;
  yield `${from}`;
  while (from > 0) {
    from -= 1;
    last = `n${from}`;
    yield last;
  }
}

export async function walked(n: i64): Promise<string> {
  let out = "";
  for (const text of counted(n)) {
    await ask(n);
    out += `${text} `;
  }
  return out;
}

export function spin(n: i64): i64 {
  let all = 0;
  while (n > 0) {
    let part: string;
    if (n % 2 === 0) part = `${n}`;
    else part = "odd";
    const d = new Desk({ x: n, name: part }, (k) => k);
    d.names.push(part);
    all += d.names.length + d.step;
    n -= 1;
  }
  return all;
}

export function stops(n: i64): i64 {
  n = idiv(12, n);
  return n;
}
"#;

type Later = Vec<Kept<(i64,), String>>;

#[derive(Clone, Debug, PartialEq, Record)]
struct Spot {
    x: i64,
    name: String,
}

fn spot() -> Spot {
    Spot {
        x: 3,
        name: "s".to_owned(),
    }
}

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
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn answered(p: &mut Program<Later>, mut run: Run<String>, answers: &[i64]) -> String {
    let mut answers = answers.iter();
    loop {
        match run {
            Run::Done(got) => return got,
            Run::Waiting(task) => {
                p.compact().expect("compacts");
                let next = *answers.next().expect("an answer for each question");
                run = p
                    .complete(task.waits()[0].ticket(), task, next)
                    .expect("resumes");
            }
        }
    }
}

#[test]
fn a_kept_function_holds_what_was_set_later() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (times, want) in [
            (3_i64, "many s 1 35 first,6 changed 0.5"),
            (1, "few s 0 15 first,6 changed 0.5"),
        ] {
            p.call::<_, ()>("arm", (spot(), times)).expect("runs");
            let kept = p.data_mut().remove(0);
            for _ in 0..2 {
                p.compact().expect("compacts");
                assert_eq!(p.run(&kept, (5_i64,)).expect("runs"), want, "{e:?}");
            }
        }
    }
}

#[test]
fn a_variable_without_a_value_waits_and_is_moved() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let run = p.call_async("across", ("mina".to_owned(), 4_i64));
        let got = answered(&mut p, run.expect("starts"), &[6, 20, 5, 0]);
        let want = "mina! 10/mina! 1 1.25 50 true 4 2.5 first,3,5 2 mina gone";
        assert_eq!(got, want, "{e:?}");
        let run = p.call_async("walked", (2_i64,)).expect("starts");
        let got = answered(&mut p, run, &[0, 0, 0]);
        assert_eq!(got, "2 n1 n0 ", "{e:?}");
    }
}

#[test]
fn a_loop_of_such_variables_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got: i64 = p.call("spin", (5_000_i64,)).expect("runs");
            assert_eq!(got, 20_000, "{e:?}");
        }
    }
}

#[test]
fn a_changed_parameter_stops_where_it_changes() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<_, i64>("stops", (5_i64,)).expect("runs"), 2);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (0_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
    }
}
