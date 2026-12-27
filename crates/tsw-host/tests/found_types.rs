use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

type Op = { name: string; run: (a: i64, b: i64) => i64 };
type Tree<T> = { value: T; kids: Tree<T>[] };
type Result<T> = { ok: true; value: T } | { ok: false; error: string };
type Role = "viewer" | "editor" | "owner";

const ROLES = ["viewer", "editor", "owner"] as const;
const OPS: readonly Op[] = [
  { name: "add", run: (a, b) => a + b },
  { name: "over", run: (a, b) => idiv(a, b) },
];
const SHOWN = { plain: (n: i64) => `<${n}>`, named: (n: i64) => `${OPS[n]?.name ?? "none"}` };

function depth<T>(t: Tree<T>): i64 {
  return t.kids.reduce((most, k) => Math.max(most, depth(k)), 0) + 1;
}
function by<T>(k: (x: T) => i64): (a: T, b: T) => i64 {
  return (a, b) => k(a) - k(b);
}
function fail(error: string): Result<never> {
  return { ok: false, error };
}
async function twice<T>(f: () => Promise<T>): Promise<T> {
  await f();
  return await f();
}

export function arm(n: i64): void {
  const op = OPS[0]!;
  const run = op.run;
  const show = SHOWN.plain;
  const tree: Tree<i64> = { value: n, kids: [{ value: 1, kids: [] }, { value: n, kids: [] }] };
  const left: Result<i64> = fail(`f${n}`);
  later((k) => {
    const words = [...ROLES, "b"].sort().map(String).join();
    const sorted = [...tree.kids].sort(by((t) => t.value)).map((t) => t.value).join("+");
    return `${show(run(k, n))} ${SHOWN.named(k)} ${words} ${sorted} ${left.ok ? "" : left.error} ${depth({ value: k, kids: [] })}`;
  });
}

export async function across(n: i64): Promise<string> {
  const log: i64[] = [];
  const op = OPS[1]!.run;
  await twice(async () => {
    log.push(await ask(n));
  });
  const all = log.reduce((acc: i64[], x) => [...acc, op(x, 2)], []);
  return `${all.join()} ${depth({ value: await ask(n), kids: [{ value: 2, kids: [] }] })}`;
}

export function divided(n: i64): i64 {
  return OPS[1]!.run(8, n);
}

export function whole(n: i64): string {
  const some = Object.fromEntries(ROLES.slice(0, n).map((r) => [r, n] as [Role, i64])) as Record<Role, i64>;
  return `${some.viewer}${some.owner}${Object.keys(some).length}`;
}

export function spin(n: i64): i64 {
  let all = 0;
  let counts = { add: 0, sub: 0 };
  for (let i = 0; i < n; i++) {
    const key = i % 2 === 0 ? "add" : "sub";
    counts = { ...counts, [key]: counts[key] + 1 };
    all += depth({ value: `${i}`, kids: [{ value: "", kids: [] }] }) + OPS[0]!.run(i % 3, 1);
  }
  return all + counts.sub;
}
"#;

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
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![])
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn a_kept_function_calls_the_functions_of_constants() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (4_i64,)).expect("arm");
        let kept = p.data_mut().remove(0);
        for _ in 0..2 {
            p.compact().expect("compacts");
            for (n, want) in [
                (1_i64, "<5> over b,editor,owner,viewer 1+4 f4 1"),
                (7, "<11> none b,editor,owner,viewer 1+4 f4 1"),
            ] {
                assert_eq!(p.run(&kept, (n,)).expect("runs"), want, "{e:?}");
            }
        }
    }
}

#[test]
fn a_task_without_a_result_waits_as_a_type_argument() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run: Run<String> = p.call_async("across", (4_i64,)).expect("starts");
        let mut answers = [9_i64, 5, 1].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("an answer for each question");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "4,2 2", "{e:?}");
    }
}

#[test]
fn a_stop_in_a_constant_function_has_its_place() {
    let line = SRC.lines().position(|l| l.contains("idiv(a, b)"));
    let line = line.expect("the line") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<_, i64>("divided", (3_i64,)).expect("divides"), 2);
        let Err(Error::Trap(t)) = p.call::<_, i64>("divided", (0_i64,)) else {
            panic!("{e:?}: a division by zero stops");
        };
        assert_eq!(t.site.expect("a site").line, line, "{e:?}");
    }
}

#[test]
fn a_record_said_to_be_whole_stops_when_a_key_is_missing() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<_, String>("whole", (3_i64,)).expect("whole"),
            "333",
            "{e:?}"
        );
        let Err(Error::Trap(t)) = p.call::<_, String>("whole", (2_i64,)) else {
            panic!("{e:?}: a key is missing");
        };
        assert!(matches!(t.stop, Stop::Guest(_)), "{e:?}: {:?}", t.stop);
        assert!(t.site.is_some(), "{e:?}");
    }
}

#[test]
fn a_loop_of_these_forms_leaves_no_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let n = 6_000_i64;
        for _ in 0..30 {
            let got = p.call::<_, i64>("spin", (n,)).expect("spins");
            assert_eq!(got, 2 * n + 2 * n + n / 2, "{e:?}");
        }
    }
}
