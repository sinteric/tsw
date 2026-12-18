use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Run, Ticket};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}"))
}

fn refused(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e.to_string(),
    }
}

#[derive(Default)]
struct Calls {
    f: u32,
    g: u32,
    pending: Vec<Ticket>,
}

fn two_async(e: Engine) -> Host<Calls> {
    let mut h = Host::<Calls>::new(e);
    h.func_async(
        "f",
        |cx: &mut Cx<'_, Calls>| -> Result<Answer<i64>, Error> {
            cx.data_mut().f += 1;
            let t = cx.defer();
            cx.data_mut().pending.push(t);
            Ok(Answer::Later(t))
        },
    );
    h.func_async(
        "g",
        |cx: &mut Cx<'_, Calls>| -> Result<Answer<i64>, Error> {
            cx.data_mut().g += 1;
            let t = cx.defer();
            cx.data_mut().pending.push(t);
            Ok(Answer::Later(t))
        },
    );
    h
}

fn drive(e: Engine, out: &tsw::Output) -> (Result<i64, String>, u32, u32) {
    let mut p = two_async(e)
        .instantiate(out, Calls::default())
        .expect("instantiates");
    let mut run = p.call_async::<(), i64>("run", ()).expect("starts");
    let mut waits = 0;
    let res = loop {
        waits += 1;
        if waits > 10 {
            break Err("more than 10 waits".to_owned());
        }
        match run {
            Run::Done(v) => break Ok(v),
            Run::Cancelled => break Err("cancelled".to_owned()),
            Run::Waiting(task) => {
                let v: i64 = if task.waiting_on() == "f" { 10 } else { 100 };
                p.data_mut().pending.clear();
                run = match p.complete(task, v) {
                    Ok(r) => r,
                    Err(err) => break Err(format!("{err:?}")),
                };
            }
        }
    };
    (res, p.data().f, p.data().g)
}

const ASYNC_DECLS: &str =
    "declare function f(): Promise<i64>;\ndeclare function g(): Promise<i64>;\n";

#[test]
fn a_default_comes_after_every_case() {
    let before_case = "type U = { kind: \"a\"; s: string } | { kind: \"b\"; n: i64 };
function mk(k: i64): U {
  if (k === 0) {
    return { kind: \"a\", s: \"hello\" };
  }
  return { kind: \"b\", n: k };
}
export function confused(k: i64): i64 {
  const u = mk(k);
  switch (u.kind) {
    default:
    case \"a\":
      return u.s.length;
  }
}
";
    assert!(refused(before_case).contains("[default-last]"));
    let returns_first = "type Size = \"small\" | \"large\";
export function sized(k: i64): i64 {
  const s: Size = k === 0 ? \"small\" : \"large\";
  switch (s) {
    default:
      return 99;
    case \"small\":
      return 1;
  }
}
";
    assert!(refused(returns_first).contains("[default-last]"));
    let last = build(&returns_first.replace(
        "    default:\n      return 99;\n    case \"small\":\n      return 1;\n",
        "    case \"small\":\n      return 1;\n    default:\n      return 99;\n",
    ));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&last, ())
            .expect("instantiates");
        assert_eq!(
            p.call::<(i64,), i64>("sized", (0,)).expect("runs"),
            1,
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), i64>("sized", (1,)).expect("runs"),
            99,
            "{e:?}"
        );
    }
}

#[test]
fn an_await_in_parentheses_waits_once() {
    let out = build(&format!(
        "{ASYNC_DECLS}export async function run(): Promise<i64> {{\n  (await f());\n  const b = await g();\n  return b + 1;\n}}\n"
    ));
    for e in Engine::ALL {
        assert_eq!(drive(*e, &out), (Ok(101), 1, 1), "{e:?}");
    }
}

#[test]
fn an_await_declares_one_variable() {
    let two = format!(
        "{ASYNC_DECLS}export async function run(): Promise<i64> {{\n  const a = await f(), b = await g();\n  return a + b;\n}}\n"
    );
    assert!(refused(&two).contains("[await-alone]"));
    let mixed = format!(
        "{ASYNC_DECLS}export async function run(): Promise<i64> {{\n  const k = 1, a = await f();\n  return a + k;\n}}\n"
    );
    assert!(refused(&mixed).contains("[await-alone]"));
    let split = build(&format!(
        "{ASYNC_DECLS}export async function run(): Promise<i64> {{\n  const a = await f();\n  const b = await g();\n  return a + b;\n}}\n"
    ));
    for e in Engine::ALL {
        assert_eq!(drive(*e, &split), (Ok(110), 1, 1), "{e:?}");
    }
}

#[test]
fn an_await_is_not_part_of_a_longer_expression_statement() {
    for body in [
        "  let a = 0;\n  a = 1, await f();\n  return a;\n",
        "  let a = 0;\n  await f(), await g();\n  return a;\n",
        "  let a = 0;\n  for (a = await f(); a < 20; a = a + 1) {\n  }\n  return a;\n",
        "  let a = 0;\n  for (let i = 0; i < 2; await f()) {\n    a = a + 1;\n  }\n  return a;\n",
    ] {
        let src = format!("{ASYNC_DECLS}export async function run(): Promise<i64> {{\n{body}}}\n");
        assert!(refused(&src).contains("[await-alone]"), "{src}");
    }
}

#[derive(Default)]
struct Keeper {
    kept: Vec<Kept<(), i64>>,
}

fn keeper(e: Engine) -> Host<Keeper> {
    let mut h = Host::<Keeper>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Keeper>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h
}

#[test]
fn a_kept_function_reads_the_variable_it_names() {
    for inner in ["const a = \"shadow\";", "const a: i64 = 7;"] {
        let out = build(&format!(
            "declare function later(f: () => i64): void;
export function arm(): void {{
  const a: i64 = 42;
  const f = (): i64 => a + 1;
  {{
    {inner}
    later(f);
  }}
}}
"
        ));
        for e in Engine::ALL {
            let mut p = keeper(*e)
                .instantiate(&out, Keeper::default())
                .expect("instantiates");
            p.call::<(), ()>("arm", ()).expect("arms");
            let k = p.data_mut().kept[0].clone();
            assert_eq!(p.run(&k, ()).expect("runs"), 43, "{e:?} with {inner}");
        }
    }
}

#[test]
fn a_value_that_shadows_a_function_is_not_called() {
    let param = "function load(): i64 {\n  return 5;\n}\nexport function run(load: i64): i64 {\n  return load();\n}\n";
    assert!(refused(param).contains("is a value of type i64, not a function"));
    let awaited = "async function load(): Promise<i64> {
  return 5;
}
export async function run(): Promise<i64> {
  const load = (): i64 => 7;
  const v = await load();
  return v;
}
";
    assert!(refused(awaited).contains("is a local function, not an async function"));
}

#[test]
fn an_awaited_method_is_checked_like_a_called_one() {
    let class = "class Acc {
  n: i64 = 0;
  async bump(): Promise<i64> {
    this.n = this.n + 1;
    return this.n;
  }
}
";
    let readonly = format!(
        "{class}type Box = {{ acc: Acc }};
async function go(b: Readonly<Box>): Promise<i64> {{
  const v = await b.acc.bump();
  return v;
}}
export async function run(): Promise<i64> {{
  const v = await go({{ acc: new Acc() }});
  return v;
}}
"
    );
    assert!(refused(&readonly).contains("is readonly"));
    let generic = format!(
        "{class}export async function run(): Promise<i64> {{
  const a = new Acc();
  const v = await a.bump<i64>();
  return v;
}}
"
    );
    assert!(refused(&generic).contains("methods are not generic"));
}

#[test]
fn an_async_for_loop_without_a_test_resumes_past_the_loop() {
    let out = build(&format!(
        "{ASYNC_DECLS}export async function run(): Promise<i64> {{
  let sum = 0;
  for (let i = 0; ; i++) {{
    const v = await f();
    sum = sum + v + i;
    if (i === 1) {{
      break;
    }}
  }}
  const tail = await g();
  return sum + tail;
}}
"
    ));
    for e in Engine::ALL {
        let mut p = two_async(*e)
            .instantiate(&out, Calls::default())
            .expect("instantiates");
        p.set_budget(Some(100));
        let mut run = p.call_async::<(), i64>("run", ()).expect("starts");
        let res = loop {
            match run {
                Run::Done(v) => break v,
                Run::Cancelled => panic!("{e:?}: cancelled"),
                Run::Waiting(task) => {
                    let v: i64 = if task.waiting_on() == "f" { 10 } else { 100 };
                    p.data_mut().pending.clear();
                    run = p
                        .complete(task, v)
                        .unwrap_or_else(|err| panic!("{e:?}: {err}"));
                }
            }
        };
        assert_eq!((res, p.data().f, p.data().g), (121, 2, 1), "{e:?}");
    }
}

#[test]
fn early_return_narrowing_keeps_prior_local_functions_working() {
    let out = build(
        r#"type Res = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function make(k: i64): Res {
  if (k < 0) {
    return { kind: "err", code: -k };
  }
  return { kind: "ok", v: k };
}

export function runNull(x: i64 | null): i64 {
  const read = (): i64 => (x === null ? -1 : x);
  const wrap = (): (i64 | null)[] => [x];
  const a = read() + (wrap()[0] ?? 0);
  if (x === null) {
    return a;
  }
  const after = (): i64 => x + 10;
  return a + read() + (wrap()[0] ?? 0) + after();
}

export function runKind(k: i64): i64 {
  const r = make(k);
  const score = (): i64 => {
    if (r.kind === "err") {
      return -r.code;
    }
    return r.v;
  };
  const first = score();
  if (r.kind === "err") {
    return first;
  }
  const doubled = (): i64 => r.v * 2;
  return first + score() + doubled();
}
"#,
    );
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        assert_eq!(
            p.call::<(Option<i64>,), i64>("runNull", (None,))
                .expect("null"),
            -1,
            "{e:?}"
        );
        assert_eq!(
            p.call::<(Option<i64>,), i64>("runNull", (Some(5),))
                .expect("some"),
            5 + 5 + 5 + 5 + 15,
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), i64>("runKind", (-3,)).expect("err"),
            -3,
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), i64>("runKind", (4,)).expect("ok"),
            4 + 4 + 8,
            "{e:?}"
        );
    }
}

#[test]
fn foreach_does_not_ignore_a_result_union_from_a_top_level_function() {
    let src = r#"type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };
function save(n: i64): R {
  return n > 0 ? { kind: "ok", v: n } : { kind: "err", code: 1 };
}
export function run(): void {
  const xs: i64[] = [1, -1];
  xs.forEach(save);
}
"#;
    assert!(refused(src).contains("[no-ignored-result]"));
}
