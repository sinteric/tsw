use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => number): void;
declare function ask(n: i64): Promise<i64>;
const halved = (x: number): number => x / 2;
type Of = (n: i64) => number;
export function hand(by: number): void {
  later(halved);
  later((n: number) => n * by);
  later((n) => [n, n + 1].map(halved).reduce((sum, x) => sum + x, 0));
}
export async function waits(n: i64): Promise<string> {
  const calls: Of[] = [halved, (x: number) => x + n / 4];
  const got = await ask(n);
  const first = calls.map((f) => f(got)).join();
  const more = await ask(got);
  return `${first} ${[got, more].map((x: number, i: number) => x / 4 + i / 2).join()}`;
}
export function many(n: i64): number {
  const xs = [1, 2, 3];
  let sum: number = 0;
  for (let i = 0; i < n; i++) {
    xs.forEach((x: number) => { sum += x / 2; });
    sum += xs.map(halved).length;
  }
  return sum;
}
export function large(n: i64): string {
  const xs: i64[] = [1, n];
  return xs.map(
    halved).join(); // large
}
"#;

const MEMORY: usize = 4 << 20;

type Data = Vec<Kept<(i64,), f64>>;

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), f64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Data>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_of_a_number_gets_whole_numbers() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(f64,), ()>("hand", (1.5,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        for n in [3_i64, 8] {
            p.compact().expect("compacts");
            let got: Vec<f64> = kept.iter().map(|k| p.run(k, (n,)).expect("runs")).collect();
            let x = n as f64;
            assert_eq!(got, [x / 2.0, x * 1.5, x + 0.5], "{e:?} {n}");
        }
    }
}

#[test]
fn such_functions_go_on_after_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("waits", (2,))
            .expect("starts");
        let mut asked = 6_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    let ticket = task.waits()[0].ticket();
                    run = p.complete(ticket, task, asked).expect("goes on");
                }
            }
        };
        assert_eq!(got, "3.5,7.5 1.75,2.5", "{e:?}");
    }
}

#[test]
fn a_loop_of_them_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), f64>("many", (1_000,)).expect("runs");
        assert_eq!(got, 6_000.0, "{e:?}");
        for _ in 0..100 {
            p.call::<(i64,), f64>("many", (1_000,)).expect("runs");
        }
    }
}

#[test]
fn a_whole_number_past_what_a_number_holds_stops_at_the_function() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("large", (1_i64 << 53,)).expect("runs");
        assert_eq!(got, "0.5,4503599627370496", "{e:?}");
        let Err(Error::Trap(t)) = p.call::<_, String>("large", ((1_i64 << 53) + 1,)) else {
            panic!("{e:?}: no stop");
        };
        assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Convert), "{e:?}");
        let line = SRC.lines().position(|l| l.ends_with("// large"));
        let site = t.site.expect("a place");
        assert_eq!(Some(site.line), line.map(|l| l + 1), "{e:?}");
    }
}
