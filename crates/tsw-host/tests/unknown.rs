use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

class Spot {
  constructor(readonly at: i64) {}
}

const FIXED: Readonly<Record<string, unknown>> = { name: "fixed", list: [1, null, { deep: true }] };

function told(x: unknown): string {
  if (x === null) return "nothing";
  if (Array.isArray(x)) return `[${x.map(told).join()}]`;
  if (x instanceof Spot) return `spot ${x.at}`;
  if (x instanceof Error) return `error ${x.message}`;
  if (x instanceof Temporal.PlainDate) return `day ${x.day}`;
  if (typeof x === "object") return JSON.stringify(x);
  return `${typeof x} ${String(x)}`;
}

function all(n: i64): unknown[] {
  const day = Temporal.PlainDate.from("2026-01-02").add({ days: n });
  return ["s", n, n > 1, toDecimal(n), [n, ["in"]], { n, at: { k: "v" } }, new Spot(n), new Error("e"), day, null, FIXED];
}

export function arm(n: i64): void {
  const parts = all(n);
  const one: unknown = n > 1 ? new Spot(n) : { small: true };
  later((d) => `${parts.map(told).join("; ")}; ${told(one)}; ${told(parts[d] ?? null)}`);
}

async function part(n: i64): Promise<unknown> {
  const got = await ask(n);
  if (got === 7) throw new RangeError("seven");
  return got > 5 ? { got } : `got ${got}`;
}

export async function across(n: i64): Promise<string> {
  const parts = all(n);
  let last: unknown = null;
  let out = "";
  for (let i = 0; i < 3; i++) {
    try {
      last = await part(i);
    } catch (e) {
      last = e;
    }
    out += `${told(last)}; `;
  }
  return out + parts.map(told).join("; ");
}

export function wrong(n: i64): string {
  const x: unknown = n > 0 ? n : "text";
  return x as string;
}

export function fail(n: i64): void {
  const x: unknown = n > 0 ? new Error("own") : "text";
  throw x;
}

export function spin(n: i64): i64 {
  let x: unknown = null;
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const read = parseJson<unknown>(`{"a": [${i}, "b"]}`);
    x = read.ok ? read.value : null;
    const list = (x as Readonly<Record<string, unknown>>)["a"];
    sum += Array.isArray(list) ? list.length : 0;
    x = [x, i];
  }
  return sum;
}

export function read(text: string): string {
  const read = parseJson<unknown>(text);
  return read.ok ? `${String(read.value)} ${JSON.stringify(read.value)}` : read.error;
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

const FIXED: &str = r#"{"name":"fixed","list":[1,null,{"deep":true}]}"#;

#[test]
fn a_kept_function_holds_unknown_values() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 1..=2_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        let wants = [
            format!(
                r#"string s; number 1; boolean false; 1; [number 1,[string in]]; {{"n":1,"at":{{"k":"v"}}}}; spot 1; error e; day 3; nothing; {FIXED}; {{"small":true}}; spot 1"#
            ),
            format!(
                r#"string s; number 2; boolean true; 2; [number 2,[string in]]; {{"n":2,"at":{{"k":"v"}}}}; spot 2; error e; day 4; nothing; {FIXED}; spot 2; spot 2"#
            ),
        ];
        for (k, want) in kept.iter().zip(wants) {
            p.compact().expect("compacts");
            assert_eq!(p.run(k, (6,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn unknown_values_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (3,))
            .expect("starts");
        let mut answers = [6_i64, 1, 7].into_iter();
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
        let want = format!(
            r#"{{"got":6}}; string got 1; error seven; string s; number 3; boolean true; 3; [number 3,[string in]]; {{"n":3,"at":{{"k":"v"}}}}; spot 3; error e; day 5; nothing; {FIXED}"#
        );
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_wrong_as_and_a_thrown_text_stop_the_program() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), String>("wrong", (0,)).expect("runs");
        assert_eq!(got, "text", "{e:?}");
        for (name, n, line) in [("wrong", 1_i64, 55), ("fail", 0, 60)] {
            let got = match name {
                "wrong" => p.call::<(i64,), String>(name, (n,)).map(drop),
                _ => p.call::<(i64,), ()>(name, (n,)),
            };
            let Err(Error::Trap(trap)) = got else {
                panic!("{e:?} {name}: {got:?}");
            };
            assert!(matches!(trap.stop, Stop::Guest(_)), "{e:?} {trap:?}");
            let site = trap.site.expect("a place");
            assert_eq!(site.line, line, "{e:?} {name}");
        }
        let got = p.call::<(i64,), ()>("fail", (1,));
        let Err(Error::Thrown(thrown)) = got else {
            panic!("{e:?}: {got:?}");
        };
        assert_eq!(thrown.message, "own", "{e:?}");
    }
}

#[test]
fn unknown_values_leave_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got = p.call::<(i64,), i64>("spin", (5_000,)).expect("runs");
            assert_eq!(got, 10_000, "{e:?}");
        }
    }
}

#[test]
fn json_of_any_shape_is_read() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let deep = "[".repeat(129) + &"]".repeat(129);
        for (text, want) in [
            (r#""a""#, r#"a "a""#),
            ("1.50", "1.5 1.5"),
            ("[1, [null, 2], {}]", "1,,2,[object Object] [1,[null,2],{}]"),
            (
                r#"{"b": 1, "a": {"x": []}, "7": null}"#,
                r#"[object Object] {"7":null,"b":1,"a":{"x":[]}}"#,
            ),
            ("[1, 2", "line 1, column 6: "),
            (r#"{"a": 1, "a": 2}"#, "line 1: \"a\" is there twice"),
            ("nope", "line 1, "),
            ("9007199254740993", "line 1: "),
            (&deep, "line 1, "),
        ] {
            let got = p.call::<(String,), String>("read", (text.to_owned(),));
            let got = got.expect("runs");
            assert!(got.starts_with(want), "{e:?} {text}: {got}");
        }
    }
}
