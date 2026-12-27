use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (text: string) => string): void;
declare function load(n: i64): Promise<string>;
type Size = "small" | "big";
type Shape = { kind: "circle"; r: number } | { kind: "box"; w: number; h: number };
type Tree = { name: string; kids: Tree[] };
type Row = { id: i64; size: Size; note?: string; spot: [i64, string]; shapes: Shape[]; day: Temporal.PlainDate };

function told<T>(r: { ok: true; value: T } | { ok: false; error: string }): string {
  return r.ok ? JSON.stringify(r.value) : r.error;
}
export function whole(t: string): string {
  return told(parseJson<i64[]>(t));
}
export function tiny(t: string): string {
  return told(parseJson<i8>(t));
}
export function large(t: string): string {
  return told(parseJson<u64>(t));
}
export function real(t: string): string {
  return told(parseJson<number[]>(t));
}
export function single(t: string): string {
  return told(parseJson<f32[]>(t));
}
export function amount(t: string): string {
  return told(parseJson<decimal[]>(t));
}
export function word(t: string): string {
  return told(parseJson<string>(t));
}
export function size(t: string): string {
  return told(parseJson<Size>(t));
}
export function pair(t: string): string {
  return told(parseJson<[i64, i64]>(t));
}
export function shape(t: string): string {
  return told(parseJson<Shape>(t));
}
export function tree(t: string): string {
  return told(parseJson<Tree>(t));
}
export function row(t: string): string {
  return told(parseJson<Row>(t));
}
export function counts(t: string): string {
  return told(parseJson<Record<string, i64>>(t));
}
export function both(t: string): string {
  return told(parseJson<Record<Size, i64>>(t));
}
export function maybe(t: string): string {
  return told(parseJson<{ a?: i64 }>(t));
}
export function arm(more: i64): void {
  const tree: Tree = { name: `n${more}`, kids: [] };
  later((text) => {
    const read = parseJson<Tree>(text);
    if (!read.ok) {
      return read.error;
    }
    return JSON.stringify({ ...tree, kids: [read.value] });
  });
}
export async function across(n: i64): Promise<string> {
  const read = parseJson<Tree>(`{"name":"${n}","kids":[]}`);
  const all: Tree[] = [];
  for (let i = 0; i < n; i++) {
    const text = await load(i);
    const more = parseJson<Tree>(text);
    if (more.ok) {
      all.push(more.value);
    }
  }
  return JSON.stringify(all) + told(read);
}
export function ring(n: i64): string {
  const top: Tree = { name: "a", kids: [] };
  let last = top;
  for (let i = 0; i < n; i++) {
    const next: Tree = { name: "b", kids: [] };
    last.kids.push(next);
    last = next;
  }
  if (n === 0) {
    top.kids.push(top);
  }
  try {
    return `${JSON.stringify(top).length}`;
  } catch (e) {
    return e instanceof Error ? e.message : "";
  }
}
export function many(n: i64): i64 {
  const parts: string[] = [];
  for (let i = 0; i < n; i++) {
    parts.push(`{"id":${i},"size":"big","spot":[1,"x"],"shapes":[{"r":0.5,"kind":"circle"}],"day":"2026-12-26"}`);
  }
  const read = parseJson<Row[]>(`[${parts.join()}]`);
  return read.ok ? JSON.stringify(read.value).length : -1;
}
"#;

type Later = Vec<Kept<(String,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(String,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<String>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn check(cases: &[(&str, &str, &str)]) {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (name, text, want) in cases {
            let got = p.call::<(String,), String>(name, ((*text).to_owned(),));
            assert_eq!(got.expect("runs"), *want, "{e:?} {name} {text}");
        }
    }
}

#[test]
fn an_error_in_a_list_or_number_says_where_and_why() {
    check(&[
        (
            "whole",
            "[1, 2,\n 3.5]",
            "line 2, [2]: expected a whole number, not 3.5",
        ),
        (
            "whole",
            "[1 2]",
            "line 1, column 4: expected ',' or ']', not 2",
        ),
        (
            "whole",
            "[1,]",
            "line 1, [1]: expected a whole number, not ']'",
        ),
        (
            "whole",
            "[01]",
            "line 1, [0]: expected a whole number, not 01",
        ),
        (
            "whole",
            "[1] x",
            "line 1, column 5: expected the end of the text, not x",
        ),
        (
            "whole",
            "",
            "line 1: expected a list, not the end of the text",
        ),
        (
            "whole",
            "[\"1\"]",
            "line 1, [0]: expected a whole number, not \"1\"",
        ),
        (
            "whole",
            "[9223372036854775808]",
            "line 1, [0]: expected a whole number from -9223372036854775808 to 9223372036854775807, not 9223372036854775808",
        ),
        (
            "tiny",
            "300",
            "line 1: expected a whole number from -128 to 127, not 300",
        ),
        (
            "large",
            "18446744073709551616",
            "line 1: expected a whole number from 0 to 18446744073709551615, not 18446744073709551616",
        ),
        (
            "real",
            "[0.5,\n9007199254740993]",
            "line 2, [1]: 9007199254740993 has more digits than a number keeps",
        ),
        (
            "real",
            "[1e400]",
            "line 1, [0]: 1e400 is too large for a number",
        ),
        (
            "single",
            "[16777217]",
            "line 1, [0]: 16777217 has more digits than an f32 keeps",
        ),
        (
            "amount",
            "[1e-30]",
            "line 1, [0]: expected a number that a decimal holds, not 1e-30",
        ),
    ]);
}

#[test]
fn an_error_in_a_text_or_object_says_where_and_why() {
    check(&[
        ("word", "\"abc", "line 1: a text has no closing '\"'"),
        (
            "word",
            "\"a\nb\"",
            "line 1: this character must be written \\n in a text",
        ),
        (
            "word",
            "\"a\u{1}\"",
            "line 1: this character must be written \\u0001 in a text",
        ),
        ("word", "\"\\q\"", "line 1: \\q is no character here"),
        (
            "word",
            "\"\\ud83d\"",
            "line 1: \\ud83d is half of a character, and its other half is missing",
        ),
        (
            "size",
            "\"medium\"",
            "line 1: expected \"small\" or \"big\", not \"medium\"",
        ),
        (
            "pair",
            "[1]",
            "line 1: expected a list of 2 values, and this one is shorter",
        ),
        (
            "pair",
            "[1,2,3]",
            "line 1: expected a list of 2 values, and this one is longer",
        ),
        (
            "shape",
            "{\"kind\":\"dot\"}",
            "line 1, kind: expected \"circle\" or \"box\", not \"dot\"",
        ),
        ("shape", "{\"r\":1}", "line 1: \"kind\" is missing"),
        (
            "tree",
            "{\"name\":\"a\",\"kids\":[{\"name\":\"b\"}]}",
            "line 1, kids[0]: \"kids\" is missing",
        ),
        (
            "tree",
            "{\"name\":\"a\",\"name\":\"b\"}",
            "line 1: \"name\" is there twice",
        ),
        (
            "tree",
            "{name:\"a\"}",
            "line 1, column 2: expected a name in double quotes, not name",
        ),
        (
            "row",
            "{\"id\":1,\"size\":\"big\",\"spot\":[1,\"\"],\"shapes\":[],\"day\":\"2026-02-30\"}",
            "line 1, day: cannot read 2026-02-30 as a date or time",
        ),
        (
            "counts",
            "{\"a\":1,\"a\":2}",
            "line 1: \"a\" is there twice",
        ),
        (
            "counts",
            "{\"a b\":{}}",
            "line 1, [\"a b\"]: expected a whole number, not an object",
        ),
        ("both", "{\"big\":1}", "line 1: \"small\" is missing"),
        (
            "maybe",
            "{\"a\":null}",
            "line 1, a: expected a whole number, not null",
        ),
    ]);
}

#[test]
fn what_fits_reads_back() {
    check(&[
        ("whole", " [ 14.0 , 1.5e3,-0 ] ", "[14,1500,0]"),
        ("large", "18446744073709551615", "18446744073709551615"),
        (
            "real",
            "[0.1,1e21,-0,0.30000000000000004,5e-324,1e23,9007199254740992]",
            "[0.1,1e+21,0,0.30000000000000004,5e-324,1e+23,9007199254740992]",
        ),
        (
            "single",
            "[0.1,7.038531e-26,16777216]",
            "[0.1,7.038531e-26,16777216]",
        ),
        ("amount", "[0.10,1e2,1.50e1]", "[0.10,100,15.0]"),
        ("word", "\"\\u0041\\ud83d\\ude00\\/\\\"\"", "\"A😀/\\\"\""),
        (
            "shape",
            "{\"r\":2,\"more\":[{}],\"kind\":\"circle\"}",
            "{\"kind\":\"circle\",\"r\":2}",
        ),
        (
            "counts",
            "{\"b\":1,\"a\":2,\"1\":3}",
            "{\"1\":3,\"b\":1,\"a\":2}",
        ),
        (
            "both",
            "{\"big\":1,\"huge\":0,\"small\":2}",
            "{\"big\":1,\"small\":2}",
        ),
        ("maybe", "{}", "{}"),
    ]);
}

#[test]
fn nesting_has_a_limit() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let deep = |n: usize| "{\"name\":\"a\",\"kids\":[".repeat(n) + &"]}".repeat(n);
        let got = p.call::<(String,), String>("tree", (deep(64),));
        assert_eq!(got.expect("runs"), deep(64), "{e:?}");
        for text in [deep(65), "{\"more\":".to_owned() + &"[".repeat(1_000_000)] {
            let got = p.call::<(String,), String>("tree", (text,)).expect("runs");
            let want = "lists and objects are nested more than 128 deep";
            assert!(got.ends_with(want), "{e:?} {got}");
        }
        for (n, want) in [
            (63, "1408"),
            (
                64,
                "the value is nested more than 128 deep, or it holds itself",
            ),
            (
                0,
                "the value is nested more than 128 deep, or it holds itself",
            ),
        ] {
            let got = p.call::<(i64,), String>("ring", (n,)).expect("runs");
            assert_eq!(got, want, "{e:?} {n}");
        }
    }
}

#[test]
fn a_kept_function_reads_and_writes() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 1..=20_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        for (i, k) in kept.iter().enumerate() {
            let got = p.run(k, ("{\"kids\":[],\"name\":\"가\"}".to_owned(),));
            let want = format!(
                "{{\"name\":\"n{}\",\"kids\":[{{\"name\":\"가\",\"kids\":[]}}]}}",
                i + 1
            );
            assert_eq!(got.expect("runs"), want, "{e:?}");
            p.compact().expect("compacts");
        }
    }
}

#[test]
fn values_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (3,))
            .expect("starts");
        let mut asked = 0;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    let text = format!("{{\"name\":\"{asked}\",\"kids\":[]}}");
                    run = p
                        .complete(task.waits()[0].ticket(), task, text)
                        .expect("resumes");
                }
            }
        };
        let one = |n: i32| format!("{{\"name\":\"{n}\",\"kids\":[]}}");
        let want = format!("[{},{},{}]{}", one(1), one(2), one(3), one(3));
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_long_text_spends_little_budget() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.set_budget(Some(2100));
        let got = p.call::<(i64,), i64>("many", (1000,)).expect("runs");
        assert_eq!(got, 94_891, "{e:?}");
        let zeros = format!("[0.{}1]", "0".repeat(200_000));
        let got = p.call::<(String,), String>("real", (zeros,)).expect("runs");
        assert_eq!(got, "[0]", "{e:?}");
        p.set_budget(Some(10));
        let got = p.call::<(i64,), i64>("many", (1000,));
        let Err(Error::Trap(trap)) = got else {
            panic!("{e:?} {got:?}");
        };
        assert_eq!(trap.stop, Stop::Budget, "{e:?}");
    }
}
