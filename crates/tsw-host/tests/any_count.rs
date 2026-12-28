use tsw_host::{Answer, Args, Cx, Engine, Error, GuestFn, Host, Kept, Program, Ret, Run};

const SRC: &str = r#"
declare function later(f: (n: number) => number): void;
declare function ask(n: i64): Promise<i64>;
type Formula = (...xs: number[]) => number;
const FORMULAS: Record<string, Formula> = {
  max: Math.max,
  scaled: (x = 1, by = 10) => x * by,
  count: (first = 0, ...more) => first + more.length * 100,
};
export function hand(name: string): void {
  const f = FORMULAS[name];
  if (!f) return;
  const twice: Formula = (...xs) => f(...xs, ...xs);
  later((n) => f(n, 3) + twice(n) + f(-1));
}
export async function waits(n: i64): Promise<string> {
  const show: (...parts: string[]) => string = (a = "-", ...rest) => `${a}${rest.join("")}`;
  const load: (...ids: i64[]) => Promise<i64> = async (a = 1, b = 2) => (await ask(a)) * 100 + (await ask(b));
  const parts = [`${n}`, "x"];
  const got = await load(...[n]);
  return `${show()} ${show(...parts, "y")} ${got} ${await load(n, n, n)}`;
}
export function many(n: i64): number {
  const sum: Formula = (...xs) => xs.reduce((a, b) => a + b, 0);
  const pair: (a: number, b: number) => number = sum;
  let all = 0;
  for (let i = 0; i < n; i++) all += pair(i, 1) + sum() + (FORMULAS.scaled?.(1) ?? 0);
  return all;
}
export function stops(xs: i64[]): i64 {
  const at: (...xs: i64[]) => i64 = (i = 0, ...more) =>
    more[i]!;
  return at(...xs);
}
"#;

const MEMORY: usize = 4 << 20;

type Data = Vec<Kept<(f64,), f64>>;

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(f64,), f64>| -> Result<(), Error> {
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

fn finish<A: Args, R: Ret>(p: &mut Program<Data>, name: &str, args: A) -> Result<R, Error> {
    let mut run = p.call_async::<A, R>(name, args)?;
    let mut asked = 6_i64;
    loop {
        match run {
            Run::Done(got) => return Ok(got),
            Run::Waiting(task) => {
                asked += 1;
                p.compact().expect("compacts");
                run = p.complete(task.waits()[0].ticket(), task, asked)?;
            }
        }
    }
}

#[test]
fn a_kept_function_calls_one_with_any_count() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for name in ["max", "scaled", "count"] {
            p.call::<_, ()>("hand", (name.to_owned(),)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        for (f, want) in kept.iter().zip([9.0, 30.0, 209.0]) {
            p.compact().expect("compacts");
            let got = p.run(f, (5.0,)).expect("runs");
            assert_eq!(got.to_bits(), f64::to_bits(want), "{e:?}: {got}");
        }
    }
}

#[test]
fn one_goes_on_after_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = finish(&mut p, "waits", (4_i64,)).expect("runs");
        assert_eq!(got, "- 4xy 708 910", "{e:?}");
    }
}

#[test]
fn calls_in_a_loop_stay_within_a_small_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: f64 = p.call("many", (10_000_i64,)).expect("runs");
        assert_eq!(got.to_bits(), 50_105_000_f64.to_bits(), "{e:?}: {got}");
    }
}

#[test]
fn a_stop_in_one_is_at_its_line() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: i64 = p.call("stops", (vec![1_i64, 5, 6],)).expect("runs");
        assert_eq!(got, 6, "{e:?}");
        let Err(Error::Trap(t)) = p.call::<_, i64>("stops", (vec![2_i64, 5],)) else {
            panic!("{e:?}: no stop");
        };
        let line = SRC.lines().position(|l| l.ends_with("more[i]!;"));
        let site = t.site.expect("a place");
        assert_eq!(Some(site.line), line.map(|l| l + 1), "{e:?}");
    }
}
