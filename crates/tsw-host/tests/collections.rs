use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
type Row = { name: string; seen: Set<i64> };
const RANK = new Map<string, i64>([["low", 1], ["mid", 2], ["high", 3], ["a", 4], ["b", 5], ["c", 6], ["d", 7], ["e", 8], ["f", 9], ["g", 10]]);
const STOP = new Set(["the", "a"]);
function junk(n: i64): i64 {
  const xs: string[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(`${i}`);
  }
  return xs.length;
}
function filled(n: i64): Map<string, i64> {
  const m = new Map<string, i64>();
  for (let i = 0; i < n; i++) {
    m.set(`k${i}`, i);
  }
  return m;
}
function told(m: ReadonlyMap<string, i64>): string {
  let sum = 0;
  let last = "";
  for (const [k, v] of m) {
    sum += v;
    last = k;
  }
  return `${m.size} ${sum} ${last} ${m.get("k1") ?? -1}`;
}
export function arm(n: i64): void {
  const m = filled(n);
  const rows: Row[] = [{ name: "x", seen: new Set([n]) }];
  later((d) => {
    let size = 0;
    for (const r of rows) {
      size += r.seen.size + (r.seen.has(n) ? 100 : 0);
    }
    return `${told(m)} ${size} ${RANK.get("g") ?? 0} ${STOP.has("the")} ${junk(d)}`;
  });
}
export async function across(n: i64): Promise<string> {
  const m = filled(n);
  const it = m.keys();
  it.next();
  let out = "";
  for (const [k, v] of filled(3)) {
    const got = await ask(v);
    m.set(k, got);
    m.delete(`k${n - 1 - v}`);
    out += `${k}=${got} `;
  }
  const at = it.next();
  return `${out}${told(m)} ${at.done ? "end" : at.value}`;
}
export function walk(n: i64): i64 {
  const s = new Set<i64>();
  s.add(0);
  for (const x of s) {
    if (x < n) {
      s.add(x + 1);
    }
  }
  return s.size;
}
export function each(n: i64): i64 {
  const s = new Set<i64>();
  s.add(0);
  let t = 0;
  s.forEach((x) => {
    t += x;
    if (x < n) {
      s.add(x + 1);
    }
  });
  return t;
}
export function churn(n: i64): i64 {
  const m = new Map<i64, i64>();
  for (let i = 0; i < n; i++) {
    m.set(i, i);
    m.delete(i - 4);
  }
  return m.size;
}
export function rank(word: string): i64 {
  let t = 0;
  for (let i = 0; i < 1000; i++) {
    t += RANK.get(word) ?? 0;
  }
  return t;
}
"#;

const MEMORY: usize = 4 << 20;

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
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
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_holds_its_maps_and_sets() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 1..=60_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
            if n % 3 != 0 {
                p.data_mut().pop();
            }
        }
        let kept = std::mem::take(p.data_mut());
        for (i, k) in kept.iter().enumerate() {
            let n = (i as i64 + 1) * 3;
            let want = format!("{n} {} k{} 1 101 10 true 50", n * (n - 1) / 2, n - 1);
            assert_eq!(p.run(k, (50,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn maps_and_their_walks_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (40,))
            .expect("starts");
        let mut asked = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    run = p
                        .complete(task.waits()[0].ticket(), task, asked * 1000)
                        .expect("resumes");
                }
            }
        };
        let rest: i64 = (3..37).sum();
        let want = format!("k0=1000 k1=2000 k2=3000 37 {} k36 2000 k1", rest + 6000);
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_walk_of_a_set_that_grows_spends_the_budget() {
    for e in Engine::ALL {
        for (name, spent) in [("walk", 902), ("each", 901)] {
            let mut p = program(*e);
            p.set_budget(Some(1000));
            p.call::<(i64,), i64>(name, (900,)).expect("fits");
            assert_eq!(
                p.budget_left().expect("reads"),
                Some(1000 - spent),
                "{e:?} {name}"
            );
            let err = p.call::<(i64,), i64>(name, (1_000_000,)).unwrap_err();
            let Error::Trap(t) = err else {
                panic!("{e:?} {name}: {err:?}");
            };
            assert_eq!(t.stop, Stop::Budget, "{e:?} {name}");
        }
    }
}

#[test]
fn a_map_that_stays_small_keeps_little_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("churn", (20_000,)).expect("runs");
        assert_eq!(got, 4, "{e:?}");
    }
}

#[test]
fn a_constant_map_is_read_where_it_is() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (word, want) in [("low", 1000), ("g", 10_000), ("none", 0)] {
            let got = p
                .call::<(String,), i64>("rank", (word.to_owned(),))
                .expect("runs");
            assert_eq!(got, want, "{e:?} {word}");
        }
    }
}
