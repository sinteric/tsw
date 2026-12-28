use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
declare function send(texts: readonly string[]): i64;

const isText = (x: unknown): x is string => typeof x === "string";
const isTexts = (x: unknown): x is readonly string[] => Array.isArray(x) && x.every(isText);
const claims = (x: unknown): x is readonly string[] => {
  return Array.isArray(x);
};

export function arm(n: i64): void {
  const list: unknown[] = ["a", `b${n}`];
  const v: unknown = list;
  if (!isTexts(v)) return;
  const own = v;
  later((i) => `${v.join("+")} ${v[i] ?? "none"} ${own.join("+")} ${v === list} ${v.map((s) => v.length).join()}`);
  list.push(`c${n}`);
}

export async function across(n: i64): Promise<string> {
  const v: unknown = ["a", `b${n}`];
  if (!isTexts(v)) return "no";
  let out = "";
  for (const s of v) {
    const got = await ask(n);
    out += `${s}${got} ${v.length} `;
  }
  return out + v.join("+");
}

export function wrong(n: i64): i64 {
  const v: unknown = n > 0 ? ["a", n] : ["a"];
  return claims(v) ? v.length : -1;
}

export function cast(n: i64): i64 {
  const v: unknown = n > 1 ? ["a", n] : n > 0 ? "a" : ["a"];
  const all = v as readonly string[];
  return all.length;
}

export function spin(n: i64): i64 {
  const v: unknown = ["a", "b", "c"];
  let sum = 0;
  for (let i = 0; i < n; i++) {
    if (isTexts(v)) sum += v.length + v.join().length + v.filter((s) => s !== "b").length;
    sum += (v as readonly string[]).indexOf("c");
  }
  return sum;
}

export function sent(text: string): i64 {
  const got = parseJson<unknown>(text);
  return got.ok && isTexts(got.value) ? send(got.value) : -1;
}

export function given(text: string): readonly string[] {
  const got = parseJson<unknown>(text);
  return got.ok ? (got.value as readonly string[]) : [];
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
    h.func(
        "send",
        |_: &mut Cx<'_, Later>, texts: Vec<String>| -> Result<i64, Error> {
            Ok(i64::try_from(texts.concat().len()).expect("a short text"))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_reads_the_list_with_its_later_changes() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), ()>("arm", (4,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        for (i, want) in [
            (2, "a+b4+c4 c4 a+b4 true 3,3,3"),
            (3, "a+b4+c4 none a+b4 true 3,3,3"),
        ] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept[0], (i,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn a_told_list_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (3,))
            .expect("starts");
        let mut answers = [6_i64, 7].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("two questions");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "a6 2 b37 2 a+b3", "{e:?}");
    }
}

#[test]
fn a_wrong_guard_and_a_wrong_as_stop_the_program() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (name, n, line) in [("wrong", 1_i64, 9), ("cast", 1, 39), ("cast", 2, 39)] {
            assert_eq!(p.call::<(i64,), i64>(name, (0,)).expect("runs"), 1, "{e:?}");
            let got = p.call::<(i64,), i64>(name, (n,));
            let Err(Error::Trap(trap)) = got else {
                panic!("{e:?} {name}: {got:?}");
            };
            assert!(matches!(trap.stop, Stop::Guest(_)), "{e:?} {trap:?}");
            assert_eq!(trap.site.expect("a place").line, line, "{e:?} {name}({n})");
        }
    }
}

#[test]
fn told_lists_leave_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got = p.call::<(i64,), i64>("spin", (5_000,)).expect("runs");
            assert_eq!(got, 60_000, "{e:?}");
        }
    }
}

#[test]
fn a_told_list_goes_to_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (text, want) in [(r#"["ab","c"]"#, 3), (r#"["ab",1]"#, -1), ("2", -1)] {
            let got = p
                .call::<(String,), i64>("sent", (text.to_owned(),))
                .expect("runs");
            assert_eq!(got, want, "{e:?} {text}");
        }
        let got = p.call::<(String,), Vec<String>>("given", (r#"["ab","c"]"#.to_owned(),));
        assert_eq!(got.expect("runs"), ["ab", "c"], "{e:?}");
        let got = p.call::<(String,), Vec<String>>("given", ("[null]".to_owned(),));
        assert!(matches!(got, Err(Error::Trap(_))), "{e:?} {got:?}");
    }
}
