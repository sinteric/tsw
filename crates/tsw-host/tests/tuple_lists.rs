use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: () => string): void;
declare function ask(): Promise<i64>;

type Rgb = [i64, i64, i64];
const SCALE: readonly [number, number, number] = [0.5, 1, 2];

function mixed(a: Rgb, b: Rgb): Rgb {
  return a.map((x, i) => idiv(x + b[i]!, 2)) as Rgb;
}

export function arm(n: i64): void {
  const start: Rgb = [n, 2, 3];
  later(() => {
    const c = start.map((x) => x + 1) as Rgb;
    let out = "";
    for (const x of c) {
      c[2] = x;
      out += `${x},`;
    }
    return `${out} ${c.map((x, i) => x * SCALE[i]!).join()}`;
  });
}

export async function across(): Promise<string> {
  const c: Rgb = [1, 2, 3];
  let out = "";
  for (const x of c) {
    const got = await ask();
    c[2] = got * 10;
    out += `${x}+${got} `;
  }
  const [first, ...rest] = mixed(c, [await ask(), 0, 0]);
  return `${out}${first} ${rest.join()}`;
}

export function parts(line: string): string {
  const [name, value] = line.split("=") as [string, string];
  return `${value} is ${name}`;
}

export function spin(n: i64): i64 {
  const c: Rgb = [1, 2, 3];
  let sum = 0;
  for (let i = 0; i < n; i++) {
    for (const x of c) sum += x;
    sum += c.reduce((a, x) => a + x);
  }
  return sum;
}
"#;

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
        |cx: &mut Cx<'_, Later>| -> Result<Answer<i64>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_reads_and_changes_a_tuple_as_a_list() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (4_i64,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        for want in ["5,3,3, 2.5,3,6"; 2] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept[0], ()).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn a_loop_over_a_tuple_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p.call_async::<_, String>("across", ()).expect("starts");
        let mut answers = 5_i64..;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("a number");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "1+5 2+6 60+7 4 1,35", "{e:?}");
    }
}

#[test]
fn a_list_of_another_count_stops_where_it_is_given_as_a_tuple() {
    let line = SRC.lines().position(|l| l.contains("line.split"));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("parts", ("a=b".to_owned(),)).expect("two parts");
        assert_eq!(got, "b is a");
        for text in ["a", "a=b=c"] {
            let Err(Error::Trap(trap)) = p.call::<_, String>("parts", (text.to_owned(),)) else {
                panic!("{e:?} does not stop for {text}");
            };
            assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
            assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
        }
    }
}

#[test]
fn going_over_a_tuple_many_times_takes_no_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: i64 = p.call("spin", (300_000_i64,)).expect("fits the limit");
        assert_eq!(got, 3_600_000, "{e:?}");
    }
}
