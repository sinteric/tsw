use tsw_host::{Answer, Args, Cx, Engine, Error, GuestFn, Host, Kept, Program, Ret, Run, Stop};

const SRC: &str = r#"
type Check = (n: i64) => boolean;
declare function later(f: Check): void;
declare function ask(n: i64): Promise<i64>;
export function hand(limit: i64): void {
  const words = [`${limit}`, "x"];
  function even(k: i64): boolean {
    return k <= 0 ? k === 0 : odd(k - 1);
  }
  function odd(k: i64): boolean {
    return k <= 0 ? false : words.length === 2 && k < limit && even(k - 1);
  }
  later(even);
  later((n) => odd(n));
}
export function changing(): void {
  let calls = 0;
  const even = (k: i64): boolean => k <= 0 ? k === 0 : odd(k - 1);
  const odd = (k: i64): boolean => { calls += 1; return k <= 0 ? false : even(k - 1); };
  const all = [even];
  later(all[0]!); // changing
}
export async function walk(n: i64): Promise<string> {
  const seen: i64[] = [];
  const down = async (k: i64): Promise<i64> => {
    seen.push(await ask(k));
    return k <= 0 ? 0 : (await across(k - 1)) + 1;
  };
  async function across(k: i64): Promise<i64> {
    const got = await ask(k * 10);
    seen.push(got);
    return k <= 0 ? got : (await down(k - 1)) + got;
  }
  const all = await down(n);
  return `${all} ${seen.join()}`;
}
export function many(n: i64): i64 {
  let sum: i64 = 0;
  for (let i = 0; i < n; i++) {
    const row = [i, i + 1, i + 2];
    const f = (k: i64): i64 => k <= 0 ? row[0]! : g(k - 1);
    const g = (k: i64): i64 => f(k - 1) + row.length;
    sum += f(4) - i;
  }
  return sum;
}
export function forever(n: i64): i64 {
  const f = (k: i64): i64 => g(k + 1);
  const g = (k: i64): i64 => f(k - 1); // forever
  return f(n);
}
"#;

const MEMORY: usize = 4 << 20;

type Data = Vec<Kept<(i64,), bool>>;

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), bool>| -> Result<(), Error> {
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
    let mut asked = 0_i64;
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
fn functions_that_call_each_other_run_in_the_host_later() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for limit in [6_i64, 50] {
            p.call::<(i64,), ()>("hand", (limit,)).expect("runs");
            p.compact().expect("compacts");
        }
        let kept = std::mem::take(p.data_mut());
        for _ in 0..2 {
            let got: Vec<bool> = [(0, 4), (0, 5), (0, 8), (1, 5), (2, 8), (3, 8), (3, 9)]
                .iter()
                .map(|(k, n)| p.run(&kept[*k], (*n,)).expect("runs"))
                .collect();
            let want = [true, false, false, true, true, false, true];
            assert_eq!(got, want, "{e:?}");
            p.compact().expect("compacts");
        }
    }
}

#[test]
fn one_whose_neighbour_changes_a_variable_does_not_go_to_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let Err(Error::Trap(t)) = p.call::<(), ()>("changing", ()) else {
            panic!("{e:?}: no stop");
        };
        assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Changes), "{e:?}");
        let line = SRC.lines().position(|l| l.ends_with("// changing"));
        let site = t.site.expect("a place");
        assert_eq!(Some(site.line), line.map(|l| l + 1), "{e:?}");
    }
}

#[test]
fn async_ones_wait_for_each_other() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = finish(&mut p, "walk", (3_i64,)).expect("runs");
        assert_eq!(got, "8 1,2,3,4", "{e:?}");
    }
}

#[test]
fn a_loop_that_makes_them_keeps_little_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("many", (20_000,)).expect("runs");
        assert_eq!(got, 120_000, "{e:?}");
    }
}

#[test]
fn the_budget_ends_calls_that_go_round() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.set_budget(Some(100));
        let Err(Error::Trap(t)) = p.call::<(i64,), i64>("forever", (1,)) else {
            panic!("{e:?}: no stop");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
    }
}
