use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
type State = "open" | "held" | "done";
const LABEL: Record<State, string> = { open: "Open", held: "On hold", done: "Done" };
const RANK: Record<string, i64> = { low: 1, mid: 2, high: 3, a: 4, b: 5, c: 6, d: 7, e: 8, f: 9, g: 10 };
function junk(n: i64): i64 {
  const xs: string[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(`${i}`);
  }
  return xs.length;
}
function filled(n: i64): Record<string, i64> {
  const r: Record<string, i64> = {};
  for (let i = 0; i < n; i++) {
    r[`k${i}`] = i;
  }
  return r;
}
function told(r: Readonly<Record<string, i64>>): string {
  const all = Object.values(r).reduce((a, b) => a + b, 0);
  return `${Object.keys(r).length} ${all} ${r.k1 ?? -1}`;
}
export function arm(n: i64): void {
  const r = filled(n);
  const by: Record<State, i64[]> = { open: [n], held: [], done: [n, n] };
  later((d) => {
    const more = { ...r, k1: d };
    return `${told(more)} ${told(r)} ${by.held.length} ${by["done"].length} ${LABEL.held} ${RANK.g ?? 0} ${junk(d)}`;
  });
}
export async function across(n: i64): Promise<string> {
  const r = filled(n);
  const by: Record<State, i64> = { open: 0, held: 0, done: 0 };
  for (const [k, v] of Object.entries(filled(3))) {
    const got = await ask(v);
    r[k] = got;
    by.done += got;
    delete r[`k${n - 1 - v}`];
  }
  return `${told(r)} ${by.done}`;
}
export function own(k: string): string {
  const r: Record<string, i64> = { constructor: 1, __proto__: 2 };
  return `${r[k] ?? -1} ${Object.hasOwn(r, k)} ${Object.keys(r).join()} ${RANK[k] ?? -1}`;
}
export function label(state: State): string {
  return LABEL[state];
}
export function churn(n: i64): i64 {
  const r: Record<string, i64> = {};
  for (let i = 0; i < n; i++) {
    r[`${i}`] = i;
    delete r[`${i - 4}`];
  }
  return Object.keys(r).length;
}
"#;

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
    h.max_memory(4 << 20);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_holds_its_records() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 2..=60_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
            if n % 3 != 0 {
                p.data_mut().pop();
            }
        }
        let kept = std::mem::take(p.data_mut());
        for d in [50, 100] {
            for (i, k) in kept.iter().enumerate() {
                let n = (i as i64 + 1) * 3;
                let all = n * (n - 1) / 2;
                let want = format!("{n} {} {d} {n} {all} 1 0 2 On hold 10 {d}", all - 1 + d);
                assert_eq!(p.run(k, (d,)).expect("runs"), want, "{e:?}");
                p.compact().expect("compacts");
            }
        }
    }
}

#[test]
fn records_go_on_after_an_await() {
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
        assert_eq!(got, format!("37 {} 2000 6000", rest + 6000), "{e:?}");
    }
}

#[test]
fn a_record_has_only_the_keys_that_were_put_in() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (k, want) in [
            ("constructor", "1 true constructor,__proto__ -1"),
            ("__proto__", "2 true constructor,__proto__ -1"),
            ("toString", "-1 false constructor,__proto__ -1"),
            ("high", "-1 false constructor,__proto__ 3"),
        ] {
            let got = p.call::<(String,), String>("own", (k.to_owned(),));
            assert_eq!(got.expect("runs"), want, "{e:?} {k}");
        }
    }
}

#[test]
fn a_record_that_stays_small_keeps_little_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("churn", (20_000,)).expect("runs");
        assert_eq!(got, 4, "{e:?}");
    }
}
