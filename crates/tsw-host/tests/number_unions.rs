use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
type Level = 1 | 2 | 3;
type Step = -0.5 | 0.25 | 2;
type Row = { level: Level | null; step?: Step; all: Level[] };
const LEVELS: readonly Level[] = [3, 1, 2];
const NAMES = new Map<Level, string>([[1, "low"], [2, "mid"], [3, "high"]]);
function level(n: i64): Level | null {
  return n === 1 || n === 2 || n === 3 ? n : null;
}
function step(l: Level | null): Step {
  switch (l) {
    case 1:
      return -0.5;
    case 2:
      return 0.25;
    case 3:
      return 2;
    case null:
      return 2;
  }
}
function told(r: Row): string {
  const name = r.level === null ? "none" : (NAMES.get(r.level) ?? "?");
  return `${name} ${r.step ?? 0} ${r.all.join("-")}`;
}
export function arm(n: i64): void {
  const l = level(n);
  const r: Row = { level: l, step: step(l), all: [...LEVELS] };
  const seen = new Set<Step>([step(l), 0.25]);
  later((d) => {
    const row = { ...r, all: [...r.all, level(d) ?? 1] };
    return `${told(row)} ${[...seen].join()}`;
  });
}
export async function across(n: i64): Promise<string> {
  const by = new Map<Step, Level[]>();
  const r: Row = { level: 2, all: [] };
  for (const l of LEVELS) {
    const got = await ask(l);
    const next = level(got) ?? l;
    r.all.push(next);
    r.level = next;
    by.set(step(next), r.all.slice());
  }
  return `${told(r)} ${[...by].map(([k, v]) => `${k}:${v.join("")}`).join()} ${n}`;
}
export function read(text: string): string {
  const got = parseJson<Row>(text);
  return got.ok ? `${told(got.value)} ${JSON.stringify(got.value)}` : got.error;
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
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_holds_numbers_of_a_union() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 1..=4_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        let wants = [
            "low -0.5 3-1-2-2 -0.5,0.25",
            "mid 0.25 3-1-2-2 0.25",
            "high 2 3-1-2-2 2,0.25",
            "none 2 3-1-2-2 2,0.25",
        ];
        for (k, want) in kept.iter().zip(wants) {
            p.compact().expect("compacts");
            assert_eq!(p.run(k, (2,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn numbers_of_a_union_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (7,))
            .expect("starts");
        let mut answers = [2_i64, 9, 1].into_iter();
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
        assert_eq!(got, "low 0 2-1-1 0.25:2,-0.5:211 7", "{e:?}");
    }
}

#[test]
fn json_takes_only_the_numbers_of_the_union() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (text, want) in [
            (
                r#"{"level":3,"step":-0.5,"all":[1,2]}"#,
                r#"high -0.5 1-2 {"level":3,"step":-0.5,"all":[1,2]}"#,
            ),
            (
                r#"{"level":null,"all":[]}"#,
                r#"none 0  {"level":null,"all":[]}"#,
            ),
            (
                r#"{"level":4,"all":[]}"#,
                "line 1, level: expected 1 or 2 or 3, not 4",
            ),
            (
                r#"{"level":1,"all":[1, 0]}"#,
                "line 1, all[1]: expected 1 or 2 or 3, not 0",
            ),
            (
                r#"{"level":1,"step":0.3,"all":[]}"#,
                "line 1, step: expected -0.5 or 0.25 or 2, not 0.3",
            ),
        ] {
            let got = p.call::<(String,), String>("read", (text.to_owned(),));
            assert_eq!(got.expect("runs"), want, "{e:?}");
        }
    }
}
