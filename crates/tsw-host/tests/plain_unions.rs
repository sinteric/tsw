use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

class Spot {
  readonly at: i64;

  constructor(at: i64) {
    this.at = at;
  }
}

type Named = { readonly name: string };
type Part =
  | string
  | i64
  | boolean
  | readonly i64[]
  | (() => string)
  | ReadonlyMap<string, i64>
  | Spot
  | Named
  | null;

const NAMED: Named = { name: "constant" };
const PARTS: readonly (string | i64 | Named | null)[] = ["one", 2, { name: "three" }, null];

function told(p: Part): string {
  if (p === null) return "nothing";
  if (typeof p === "function") return p();
  if (Array.isArray(p)) return `[${p.join()}]`;
  if (p instanceof Map) return `map ${p.get("a") ?? -1}`;
  if (p instanceof Spot) return `spot ${p.at}`;
  if (typeof p === "object") return `named ${p.name}`;
  return `${typeof p} ${p}`;
}

function all(n: i64): Part[] {
  return ["s", n, n > 1, [n, 2], () => `call ${n}`, new Map([["a", n]]), new Spot(n), NAMED];
}

export function arm(n: i64): void {
  const parts = all(n);
  const one: Part = n > 1 ? new Spot(n) : "small";
  later((d) => `${parts.map(told).join("; ")}; ${told(one)}; ${told(parts[d % 8] ?? null)}`);
}

export async function across(n: i64): Promise<string> {
  const parts = all(n);
  let last: Part = null;
  let out = "";
  for (let i = 0; i < 3; i++) {
    const got = await ask(i);
    last = got > 5 ? parts[got % 8] ?? null : `got ${got}`;
    out += `${told(last)}; `;
  }
  return out + parts.map(told).join("; ");
}

export function constants(): string {
  return `${told(NAMED)}; ${PARTS.map(told).join("; ")}`;
}

export function spin(n: i64): i64 {
  let v: string | i64 = 0;
  for (let i = 0; i < n; i++) {
    v = typeof v === "string" ? i : `${v}`;
  }
  return typeof v === "string" ? v.length : v;
}

type Row = { id: string | i64; tags: string[] | string; size: "auto" | number | null };

export function read(text: string): string {
  const got = parseJson<Row[]>(text);
  if (!got.ok) return got.error;
  const kinds = got.value.map((r) => `${typeof r.id} ${Array.isArray(r.tags)} ${r.size ?? "-"}`);
  return `${kinds.join("; ")} ${JSON.stringify(got.value)}`;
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
fn a_kept_function_holds_values_of_every_kind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 1..=2_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        let kept = std::mem::take(p.data_mut());
        let wants = [
            "string s; number 1; boolean false; [1,2]; call 1; map 1; spot 1; named constant; string small; map 1",
            "string s; number 2; boolean true; [2,2]; call 2; map 2; spot 2; named constant; spot 2; map 2",
        ];
        for (k, want) in kept.iter().zip(wants) {
            p.compact().expect("compacts");
            assert_eq!(p.run(k, (5,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn values_of_every_kind_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (3,))
            .expect("starts");
        let mut answers = [6_i64, 1, 11].into_iter();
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
        assert_eq!(
            got,
            "spot 3; string got 1; [3,2]; string s; number 3; boolean true; [3,2]; call 3; map 3; spot 3; named constant",
            "{e:?}"
        );
    }
}

#[test]
fn a_constant_object_says_what_it_is() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(), String>("constants", ()).expect("runs");
        assert_eq!(
            got, "named constant; string one; number 2; named three; nothing",
            "{e:?}"
        );
    }
}

#[test]
fn a_value_that_changes_its_kind_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let out = tsw::compile(SRC).expect("compiles");
        let mut h = Host::<Later>::new(*e);
        h.max_memory(4 << 20);
        h.func(
            "later",
            |_: &mut Cx<'_, Later>, _: GuestFn<(i64,), String>| Ok::<(), Error>(()),
        );
        h.func_async("ask", |_: &mut Cx<'_, Later>, n: i64| {
            Ok::<Answer<i64>, Error>(Answer::Now(n))
        });
        let mut p = h.instantiate(&out, vec![]).expect("instantiates");
        for _ in 0..50 {
            let got = p.call::<(i64,), i64>("spin", (10_001,)).expect("runs");
            assert_eq!(got, 4, "{e:?}");
        }
    }
}

#[test]
fn json_finds_the_kind_from_the_text() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (text, want) in [
            (
                r#"[{"id":"a","tags":"x","size":"auto"},{"id":7,"tags":["y"],"size":1.5}]"#,
                r#"string false auto; number true 1.5 [{"id":"a","tags":"x","size":"auto"},{"id":7,"tags":["y"],"size":1.5}]"#,
            ),
            (
                r#"[{"id":0,"tags":[],"size":null}]"#,
                r#"number true - [{"id":0,"tags":[],"size":null}]"#,
            ),
            (r#"[{"id":true,"tags":[],"size":null}]"#, "line 1, [0].id: "),
            (r#"[{"id":1.5,"tags":[],"size":null}]"#, "line 1, [0].id: "),
            (r#"[{"id":1,"tags":{},"size":null}]"#, "line 1, [0].tags: "),
            (r#"[{"id":1,"tags":[],"size":"big"}]"#, "line 1, [0].size: "),
        ] {
            let got = p.call::<(String,), String>("read", (text.to_owned(),));
            let got = got.expect("runs");
            assert!(got.starts_with(want), "{e:?}: {got}");
        }
    }
}
