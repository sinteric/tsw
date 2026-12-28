use std::fmt::Write as _;

use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const NAMES: &str = include_str!("../../tsw/src/regex/names.txt");

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
function read(text: string, flags: string): RegExp {
  const r = parseRegExp(text, flags);
  if (!r.ok) throw new Error(r.error);
  return r.pattern;
}
function junk(n: i64): i64 {
  const xs: string[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(`${i}`);
  }
  return xs.length;
}
export function why(text: string, flags: string): string {
  const r = parseRegExp(text, flags);
  return r.ok ? "" : r.error;
}
export function shown(text: string, flags: string): string {
  const p = read(text, flags);
  return `${p} ${p.source} ${p.flags} ${p.global} ${p.ignoreCase} ${p.multiline} ${p.dotAll} ${p.unicode}`;
}
export function size(text: string, piece: string, n: i64, end: string): i64 {
  return read(text, "").exec(piece.repeat(n) + end)?.[0].length ?? -1;
}
export function arm(text: string, n: i64): void {
  const p = read(text, "u");
  const m = p.exec(`..k${n}`);
  later((d) => {
    const size = junk(d);
    return `${m?.[1] ?? "-"} ${m?.groups?.word ?? "-"} ${p.source} ${p.test("k1")} ${p.test("7")} ${size}`;
  });
}
export async function across(text: string, t: string): Promise<string> {
  const p = read(text, "g");
  let out = "";
  for (const m of t.matchAll(p)) {
    const got = await ask(m.index);
    out += `${m[1] ?? "-"}:${got}:${t.replace(p, "").length};`;
  }
  return out;
}
export function many(n: i64): i64 {
  const p = read("(a|b)+c|\\p{Lu}", "u");
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += p.exec("xx abababc")?.[0].length ?? 0;
  }
  return t;
}
export function inside(text: string, words: string): string {
  const p = read(text, "g");
  return words.replace(p, (x) => (p.source === "" ? "" : x.replace(p, "<") + x.replace(p, ">")));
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

fn two(p: &mut Program<Later>, name: &str, a: &str, b: &str) -> String {
    p.call::<(String, String), String>(name, (a.to_owned(), b.to_owned()))
        .unwrap_or_else(|e| panic!("{name} {a} {b}: {e:?}"))
}

fn size(p: &mut Program<Later>, pattern: &str, piece: &str, n: i64, end: &str) -> i64 {
    let args = (pattern.to_owned(), piece.to_owned(), n, end.to_owned());
    p.call::<(String, String, i64, String), i64>("size", args)
        .unwrap_or_else(|e| panic!("{pattern}: {e:?}"))
}

const MISTAKES: &[(&str, &str, &str)] = &[
    ("(a", "", "character 1: no ')' closes this '('"),
    ("a)", "", "character 2: no '(' opens this ')'"),
    ("[a", "", "character 1: no ']' closes this '['"),
    (
        "*a",
        "",
        "character 1: there is nothing before '*' that can repeat",
    ),
    (
        "a{3,2}",
        "",
        "character 2: the counts of '{3,2}' are the wrong way round",
    ),
    ("a{", "", ""),
    (
        "a{,2}",
        "",
        "character 2: '{,2}' is no repeat: write '{0,2}'",
    ),
    ("\\", "", "character 1: nothing comes after this '\\'"),
    (
        "가\\q",
        "",
        "character 2: '\\q' means nothing in a regular expression: write the letter alone when it is the letter that is meant",
    ),
    (
        "[b-a]",
        "",
        "character 2: the range 'b-a' is the wrong way round",
    ),
    (
        "(?<a>x)(?<a>y)",
        "",
        "character 8: two groups have the name 'a'",
    ),
    (
        "(?<1>x)",
        "",
        "character 4: a name is made of letters, digits, '_' and '$', and starts with no digit",
    ),
    (
        "\\k<b>(?<a>x)",
        "",
        "character 1: the pattern has no group with this name",
    ),
    (
        "(a)\\2",
        "",
        "character 4: '\\2' names no group of the pattern",
    ),
    (
        "(a)\\1",
        "i",
        "character 4: a back-reference does not go with the flag 'i'",
    ),
    (
        "\\p{L}",
        "",
        "character 1: '\\p' before '{' means a character only with the flag 'u'",
    ),
    (
        "\\p{Nope}",
        "u",
        "character 1: '\\p{Nope}' is no property of characters: '\\p{L}' is a letter, '\\p{N}' a number and '\\p{Script=Hangul}' a letter of one script",
    ),
    (
        "\\ud83d",
        "u",
        "character 1: '\\ud83d' is half of a character, and a text never holds a half",
    ),
    (
        "😀+",
        "",
        "character 1: a repeat of '😀' needs the flag 'u'",
    ),
    ("a", "gg", "the flag 'g' is there twice"),
    (
        "a",
        "d",
        "'d' is no flag here: the flags are 'g', 'i', 'm', 's', 'u' and 'y'",
    ),
    ("a", "iy", "the flag 'y' goes together with 'g': 'gy'"),
];

#[test]
fn a_mistake_is_told_with_its_place() {
    for e in Engine::ALL {
        let mut p = program(*e, 16 << 20);
        for (text, flags, want) in MISTAKES {
            assert_eq!(
                two(&mut p, "why", text, flags),
                *want,
                "{e:?} /{text}/{flags}"
            );
        }
    }
}

#[test]
fn a_pattern_made_to_be_large_is_refused_quickly() {
    let large = "the pattern is too large: ";
    let deep = "a pattern has at most 2000 groups, of which 100 inside one another";
    for e in Engine::ALL {
        let mut p = program(*e, 32 << 20);
        p.set_budget(Some(10_000));
        for (text, flags, want) in [
            ("a".repeat(200_000), "", large),
            ("\\P{Lu}".repeat(300), "iu", large),
            (format!("[{}]", "\\p{L}".repeat(1000)), "u", large),
            ("[\\Wé]".repeat(300), "iu", large),
            (
                format!("{}a{}", "(?:".repeat(9), "){9}".repeat(9)),
                "",
                large,
            ),
            ("(".repeat(100_000), "", deep),
            ("(a)".repeat(100_000), "", deep),
            (format!("{}a{}", "(?:".repeat(100), ")".repeat(100)), "", ""),
            (".\\S\\W".repeat(300), "iu", ""),
        ] {
            let why = two(&mut p, "why", &text, flags);
            assert!(
                why.contains(want) && why.is_empty() == want.is_empty(),
                "{e:?} {why}"
            );
        }
    }
}

#[test]
fn a_repeat_inside_a_repeat_gives_back_what_it_took() {
    for e in Engine::ALL {
        let mut p = program(*e, 16 << 20);
        for (text, piece, n, end, want) in [
            ("^(?:a+)*ab", "a", 3, "b", 4),
            ("^(?:a+|b)*bc", "ab", 3, "bc", 8),
            ("^(?:a{0,3})*ab", "a", 7, "b", 8),
            ("^(?:[ab]+c?)*abc", "abc", 3, "", 9),
        ] {
            assert_eq!(size(&mut p, text, piece, n, end), want, "{e:?} {text}");
        }
    }
}

#[test]
fn a_pattern_from_text_tells_how_it_is_written() {
    for e in Engine::ALL {
        let mut p = program(*e, 16 << 20);
        for (text, flags, want) in [
            ("a/b", "ig", r"/a\/b/gi a\/b gi true true false false false"),
            (
                "[/]\n",
                "smu",
                r"/[/]\n/msu [/]\n msu false false true true true",
            ),
            ("", "", "/(?:)/ (?:)  false false false false false"),
        ] {
            assert_eq!(two(&mut p, "shown", text, flags), want, "{e:?}");
        }
    }
}

#[test]
fn a_search_takes_time_in_step_with_the_text() {
    for e in Engine::ALL {
        let mut p = program(*e, 64 << 20);
        p.set_budget(Some(100));
        for (text, piece, end, want) in [
            ("^(a+)+$", "a", "!", -1),
            ("(x+x+)+y", "x", "", -1),
            ("^(?:a|b|ab)*$", "ab", "", 40_000),
            (r#""(?:[^"\\]|\\.)*""#, "\\n", "\"é\\\"\"", 5),
            ("(?=(a|aa)+b)a*(?<!(a|aa)+c)$", "a", "", -1),
        ] {
            assert_eq!(size(&mut p, text, piece, 20_000, end), want, "{e:?} {text}");
        }
    }
}

#[test]
fn a_back_reference_that_takes_long_spends_the_budget() {
    for e in Engine::ALL {
        let mut p = program(*e, 16 << 20);
        p.set_budget(Some(100_000));
        let args = (
            "^(a+)+\\1b$".to_owned(),
            "a".to_owned(),
            200,
            "!".to_owned(),
        );
        let err = p.call::<(String, String, i64, String), i64>("size", args);
        let Err(Error::Trap(t)) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
        assert!(t.site.is_some(), "{e:?}");
        assert_eq!(size(&mut p, "(a+) \\1", "aaa ", 2, ""), 7, "{e:?}");
    }
}

#[test]
fn a_kept_function_holds_its_patterns() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        for n in 1..=20_i64 {
            let text = format!("(?<word>\\p{{L}})({n}|1)?");
            p.call::<(String, i64), ()>("arm", (text, n)).expect("runs");
            if n % 4 > 1 {
                p.data_mut().pop();
            }
        }
        p.compact().expect("compacts");
        let kept = std::mem::take(p.data_mut());
        for (n, k) in (1..=20_i64).filter(|n| n % 4 < 2).zip(&kept) {
            let want = format!(r"k k (?<word>\p{{L}})({n}|1)? true false 50");
            for _ in 0..3 {
                assert_eq!(p.run(k, (50,)).expect("runs"), want, "{e:?}");
            }
        }
    }
}

#[test]
fn a_pattern_from_text_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e, 4 << 20);
        let args = ("([a-z])\\d|가".to_owned(), "a1 가 b2".to_owned());
        let mut run = p
            .call_async::<(String, String), String>("across", args)
            .expect("starts");
        let mut asked = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    run = p
                        .complete(task.waits()[0].ticket(), task, asked)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "a:1:2;-:2:2;b:3:2;", "{e:?}");
    }
}

#[test]
fn a_pattern_used_often_takes_no_more_memory() {
    for e in Engine::ALL {
        let mut p = program(*e, 24 << 20);
        let got = p.call::<(i64,), i64>("many", (20_000,)).expect("runs");
        assert_eq!(got, 140_000, "{e:?}");
        assert_eq!(two(&mut p, "inside", "a|b", "xaby"), "x<><>y", "{e:?}");
    }
}

#[test]
fn a_property_read_from_text_is_the_one_a_written_pattern_has() {
    let mut src = String::from(
        "export function left(text: string, flags: string, s: string): string {
  const r = parseRegExp(text, flags);
  return r.ok ? s.replace(r.pattern, \"\") : r.error;
}
export function written(which: i64, s: string): string {
  switch (which) {\n",
    );
    let mut all = vec![];
    for line in NAMES.lines() {
        let (kind, names) = line.split_at(1);
        for name in names.split('|').filter(|n| !n.is_empty()) {
            match kind {
                "g" => all.extend([name.to_owned(), format!("gc={name}")]),
                "s" => all.extend([format!("Script={name}"), format!("scx={name}")]),
                _ => all.push(name.to_owned()),
            }
        }
    }
    for (i, name) in all.iter().enumerate() {
        let any = if i % 5 == 0 { "i" } else { "" };
        let _ = writeln!(
            src,
            "    case {i}: return s.replace(/\\p{{{name}}}/gu{any}, \"\");"
        );
    }
    src.push_str("    default: return \"\";\n  }\n}\n");
    let out = tsw::compile(&src).unwrap_or_else(|err| panic!("compile: {err}"));
    let mut p = Host::<()>::new(Engine::Wasmtime)
        .instantiate(&out, ())
        .expect("instantiates");
    let text: String = ('\0'..='\u{10ffff}')
        .filter(|c| u32::from(*c) < 0x600 || u32::from(*c) % 61 == 0)
        .collect();
    for (i, name) in all.iter().enumerate() {
        let flags = if i % 5 == 0 { "giu" } else { "gu" };
        let args = (format!("\\p{{{name}}}"), flags.to_owned(), text.clone());
        let read = p.call::<(String, String, String), String>("left", args);
        let written = p.call::<(i64, String), String>("written", (i as i64, text.clone()));
        assert!(
            read.expect("runs") == written.expect("runs"),
            "\\p{{{name}}} with {flags}"
        );
    }
}
