use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

type Test = { field: string; min: i64 };
type Rule = Test | { and: Rule[] } | { or: Rule[] } | { not: Rule };

const OLD: Rule = { not: { and: [{ field: "old", min: 1 }] } };

function shown(rule: Rule): string {
  if ("and" in rule) return `(${rule.and.map(shown).join(" and ")})`;
  if ("or" in rule) return `(${rule.or.map(shown).join(" or ")})`;
  if ("not" in rule) return `not ${shown(rule.not)}`;
  return `${rule.field}${rule.min}`;
}

function made(n: i64): Rule {
  const one: Test = { field: "a", min: n };
  return n % 3 === 0 ? { or: [one, { and: [one] }] } : n % 3 === 1 ? { not: one } : one;
}

export function arm(n: i64): void {
  const rule = made(n);
  later((i) => `${shown(rule)} ${i} ${"or" in rule} ${shown(OLD)}`);
}

export async function across(n: i64): Promise<string> {
  const rule = made(n);
  if ("or" in rule) {
    const min = await ask(n);
    rule.or.push({ field: "b", min });
    return `${shown(rule)} ${rule.or.length}`;
  }
  const min = await ask(n + 1);
  return "not" in rule ? shown({ and: [rule, { field: "c", min }] }) : "none";
}

export function stops(n: i64): i64 {
  const rule = made(n);
  if ("or" in rule) return rule.or.length;
  if ("not" in rule) return 9223372036854775807 + n;
  return 0;
}

export function spin(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const rule = made(i);
    const copy: Rule = "or" in rule ? { ...rule } : { not: rule };
    sum += "or" in copy ? copy.or.length : 1;
  }
  return sum;
}

export function parsed(text: string): string {
  const got = parseJson<Rule>(text);
  if (!got.ok) return got.error;
  const rule: Rule = got.value;
  return `${shown(rule)} ${JSON.stringify(rule)}`;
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
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_tells_its_object() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in [3_i64, 4, 5] {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        let wants = [
            "(a3 or (a3)) 7 true not (old1)",
            "not a4 7 false not (old1)",
            "a5 7 false not (old1)",
        ];
        for (f, want) in kept.iter().zip(wants) {
            p.compact().expect("compacts");
            assert_eq!(p.run(f, (7,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn an_object_told_apart_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (n, want) in [(3_i64, "(a3 or (a3) or b8) 3"), (4, "(not a4 and c8)")] {
            let run = p.call_async::<(i64,), String>("across", (n,));
            let Run::Waiting(task) = run.expect("starts") else {
                panic!("{e:?}: it waits");
            };
            p.compact().expect("compacts");
            let run = p.complete(task.waits()[0].ticket(), task, 8_i64);
            let Run::Done(got) = run.expect("resumes") else {
                panic!("{e:?}: one wait");
            };
            assert_eq!(got, want, "{e:?}");
        }
    }
}

#[test]
fn a_stop_after_the_test_has_its_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<(i64,), i64>("stops", (3,)).expect("runs"), 2);
        let got = p.call::<(i64,), i64>("stops", (4,));
        let Err(Error::Trap(trap)) = got else {
            panic!("{e:?}: {got:?}");
        };
        assert!(matches!(trap.stop, Stop::Guest(_)), "{e:?} {trap:?}");
        assert_eq!(trap.site.expect("a place").line, 41, "{e:?}");
    }
}

#[test]
fn a_loop_that_makes_and_tests_them_keeps_its_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            assert_eq!(
                p.call::<(i64,), i64>("spin", (3_000,)).expect("runs"),
                4_000,
                "{e:?}"
            );
        }
    }
}

#[test]
fn json_says_what_fits_no_member() {
    let cases = [
        (
            r#"{"or":[{"min":2,"field":"x"},{"not":{"and":[]}}]}"#,
            r#"(x2 or not ()) {"or":[{"field":"x","min":2},{"not":{"and":[]}}]}"#,
        ),
        (r#"{"and":[],"more":[{"or":1}]}"#, r#"() {"and":[]}"#),
    ];
    let refused = [
        (r#"{"and":[],"or":[]}"#, "", "\"and\" and \"or\""),
        ("{}", "", "none of these"),
        (r#"{"and":[{"x":1}]}"#, ", and[0]", "none of these"),
        (r#"{"field":"a"}"#, ": \"min\" is missing", ""),
        (
            r#"{"or":[{"not":4}]}"#,
            ", or[0].not: expected an object, not 4",
            "",
        ),
        ("[]", ": expected an object, not a list", ""),
    ];
    for e in Engine::ALL {
        let mut p = program(*e);
        for (text, want) in cases {
            let got = parsed(&mut p, text);
            assert_eq!(got, want, "{e:?}");
        }
        for (text, at, why) in refused {
            let want = match why {
                "" => format!("line 1{at}"),
                why => format!(
                    "line 1{at}: expected an object with \"field\" and \"min\", or \"and\", or \"or\", or \"not\", not one with {why}"
                ),
            };
            assert_eq!(parsed(&mut p, text), want, "{e:?}");
        }
    }
}

fn parsed(p: &mut Program<Later>, text: &str) -> String {
    p.call::<(String,), String>("parsed", (text.to_owned(),))
        .expect("runs")
}
