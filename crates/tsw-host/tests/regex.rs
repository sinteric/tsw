use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
const DAY = /(?<year>\d{4})-(?<month>\d{2})(?:-(?<day>\d{2}))?/;
function long(piece: string, n: i64, end: string): string {
  return piece.repeat(n) + end;
}
function junk(n: i64): i64 {
  const xs: string[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(`${i}`);
  }
  return xs.length;
}
export function nested(n: i64): boolean {
  return /^(a+)+$/.test(long("a", n, "!"));
}
export function pairs(n: i64): boolean {
  return /(x+x+)+y/.test(long("x", n, ""));
}
export function spaces(n: i64): i64 {
  return long(" ", n, "x").replace(/\s+$/, "").length;
}
export function either(n: i64): i64 {
  return /^(?:a|b|ab)*$/.exec(long("ab", n, ""))?.[0].length ?? -1;
}
export function quoted(n: i64): i64 {
  return /"(?:[^"\\]|\\.)*"/.exec(long("\\n", n, "") + long("\"", 1, long("é\\\"", n, "\"")))?.[0].length ?? -1;
}
export function count(n: i64): i64 {
  let t = 0;
  for (const m of long("ab12 ", n, "").matchAll(/([a-z]+)(\d+)/g)) {
    t += m[1].length + m.index % 2;
  }
  return t;
}
export function again(n: i64): boolean {
  return /^(a+)+\1b$/.test(long("a", n, "!"));
}
export function twice(n: i64): i64 {
  return /(a+) \1/.exec(long("a", n, " ") + long("a", n, ""))?.[0].length ?? -1;
}
export function arm(n: i64): void {
  const p = n % 2 === 0 ? /(k)(\d+)/ : /(?<word>[a-z])(\d+)?/i;
  const m = p.exec(`..K${n}k${n}`);
  const day = DAY.exec(`on 2026-12-${10 + n % 20}`);
  later((d) => {
    const size = junk(d);
    const all = m === null ? "-" : `${m[0]} ${m[1]} ${m[2] ?? "?"} ${m.index} ${m.groups == null}`;
    return `${all} ${day?.groups?.year ?? ""} ${day?.groups?.day ?? ""} ${p.source} ${p.test("k1")} ${size}`;
  });
}
export async function across(t: string): Promise<string> {
  const found = t.matchAll(/(?<name>\w+)=(\w+)/g);
  let out = "";
  for (const m of found) {
    const got = await ask(m.index);
    out += `${m.groups?.name ?? ""}:${m[2]}:${got};`;
  }
  const day = DAY.exec(t);
  const n = await ask(0);
  return `${out}${day?.groups?.month ?? "none"}${n}`;
}
export function given(t: string, which: i64): string {
  const all = [/b/, /b/g];
  try {
    return `${all[which]?.test(t) ?? false}`;
  } catch (e) {
    return e instanceof Error ? `${e.name}: ${e.message}` : "";
  }
}
export function every(t: string, which: i64): i64 {
  const all = [/b/, /b/g];
  return [...t.matchAll(all[which] ?? /q/g)].length;
}
export function defaults(t: string): string {
  const m = t.match(/(a)|(b)/);
  if (m === null) {
    return "";
  }
  const [all, a = "?", ...more] = m;
  return `${all} ${a} ${more.map((x) => x ?? "~").join()}`;
}
"#;

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine, memory: usize) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err}"));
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
    h.max_memory(memory);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_search_takes_time_in_step_with_the_text() {
    for e in Engine::ALL {
        let mut p = program(*e, 64 << 20);
        p.set_budget(Some(0));
        for (name, want) in [("nested", false), ("pairs", false)] {
            let got = p.call::<(i64,), bool>(name, (20_000,)).expect("runs");
            assert_eq!(got, want, "{e:?} {name}");
        }
        for (name, want) in [("spaces", 20_001), ("either", 40_000), ("quoted", 60_002)] {
            let got = p.call::<(i64,), i64>(name, (20_000,)).expect("runs");
            assert_eq!(got, want, "{e:?} {name}");
        }
        p.set_budget(Some(20_001));
        let got = p.call::<(i64,), i64>("count", (20_000,)).expect("runs");
        assert_eq!(got, 50_000, "{e:?}");
        assert_eq!(p.budget_left().expect("reads"), Some(0), "{e:?}");
    }
}

#[test]
fn a_back_reference_that_takes_long_spends_the_budget() {
    for e in Engine::ALL {
        let mut p = program(*e, 16 << 20);
        p.set_budget(Some(100_000));
        let err = p.call::<(i64,), bool>("again", (200,)).unwrap_err();
        let Error::Trap(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
        assert!(t.site.is_some(), "{e:?}");
        let got = p.call::<(i64,), i64>("twice", (50,)).expect("runs");
        assert_eq!(got, 101, "{e:?}");
        assert_eq!(p.budget_left().expect("reads"), Some(100_000), "{e:?}");
    }
}

#[test]
fn a_kept_function_holds_its_patterns_and_matches() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        for n in 1..=40_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
            if n % 4 > 1 {
                p.data_mut().pop();
            }
        }
        p.compact().expect("compacts");
        let kept = std::mem::take(p.data_mut());
        for (n, k) in (1..=40_i64).filter(|n| n % 4 < 2).zip(&kept) {
            let day = 10 + n % 20;
            let at = 3 + n.to_string().len();
            let want = if n % 2 == 0 {
                format!(r"k{n} k {n} {at} true 2026 {day} (k)(\d+) true 50")
            } else {
                format!(r"K{n} K {n} 2 false 2026 {day} (?<word>[a-z])(\d+)? true 50")
            };
            assert_eq!(p.run(k, (50,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn matches_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        let text = "a=1 bc=가 bc=22 2026-12-26".to_owned();
        let mut run = p
            .call_async::<(String,), String>("across", (text,))
            .expect("starts");
        let mut asked = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    run = p
                        .complete(task.waits()[0].ticket(), task, asked * 10)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "a:1:10;bc:22:20;1230", "{e:?}");
    }
}

#[test]
fn a_pattern_from_a_list_is_looked_at_when_it_runs() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        let mut given = |i: i64| {
            p.call::<(String, i64), String>("given", ("abc".to_owned(), i))
                .expect("runs")
        };
        assert_eq!(given(0), "true", "{e:?}");
        assert_eq!(
            given(1),
            "Error: test takes a pattern without the flag g, and this one is /b/g",
            "{e:?}"
        );
        let mut every = |i: i64| p.call::<(String, i64), i64>("every", ("abcb".to_owned(), i));
        assert_eq!(every(1).expect("runs"), 2, "{e:?}");
        let err = every(0).unwrap_err();
        let Error::Thrown(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert!(t.message.contains("/b/"), "{e:?}: {}", t.message);
    }
}

#[test]
fn a_default_stands_for_a_group_that_took_no_part() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        for (text, want) in [("a", "a a ~"), ("cb", "b ? b"), ("c", "")] {
            let got = p
                .call::<(String,), String>("defaults", (text.to_owned(),))
                .expect("runs");
            assert_eq!(got, want, "{e:?}");
        }
    }
}
