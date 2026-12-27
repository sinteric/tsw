use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Res, Resource, Run, Stop, Ticket};

const SRC: &str = r#"
declare class Job {
  pick(kind: string): Promise<i64>;
  title(): i64;
}
declare function open(n: i64): Job;
declare function mark(n: i64): void;
export async function pickOne(n: i64, kind: string): Promise<i64> {
  const w = open(n);
  const v = await w.pick(kind);
  return v + w.title();
}
export async function pickTwice(n: i64): Promise<i64> {
  const w = open(n);
  const a = await w.pick("a");
  const b = await w.pick("b");
  return a * 10 + b;
}
export async function pickMarked(n: i64): Promise<i64> {
  const w = open(n);
  const v = await w.pick("a");
  mark(v);
  return v;
}
async function inner(n: i64): Promise<i64> {
  const w = open(n);
  const v = await w.pick("a");
  mark(v);
  return v;
}
export async function outer(n: i64): Promise<i64> {
  const v = await inner(n);
  mark(v + 1);
  return v;
}
export function close(w: Job): void {
  drop(w);
}
"#;

struct Job {
    n: i64,
}

impl Resource for Job {
    fn name() -> String {
        "Job".into()
    }
}

#[derive(Default)]
struct St {
    wins: Vec<Res<Job>>,
    asked: Vec<(String, Ticket)>,
    marks: Vec<i64>,
}

fn program(e: Engine) -> Program<St> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<St>::new(e);
    h.func(
        "open",
        |cx: &mut Cx<'_, St>, n: i64| -> Result<Res<Job>, Error> {
            let w = cx.new_res(Job { n })?;
            cx.data_mut().wins.push(w);
            Ok(w)
        },
    );
    h.func(
        "[method]Job.title",
        |cx: &mut Cx<'_, St>, w: Res<Job>| -> Result<i64, Error> { Ok(cx.res(w)?.n) },
    );
    h.func("mark", |cx: &mut Cx<'_, St>, n: i64| -> Result<(), Error> {
        cx.data_mut().marks.push(n);
        Ok(())
    });
    h.func_async(
        "[method]Job.pick",
        |cx: &mut Cx<'_, St>, w: Res<Job>, kind: String| -> Result<Answer<i64>, Error> {
            let n = cx.res(w)?.n;
            if kind == "now" {
                return Ok(Answer::Now(n * 100));
            }
            let t = cx.defer();
            cx.data_mut().asked.push((kind, t));
            Ok(Answer::Later(t))
        },
    );
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn waiting<R>(e: Engine, r: Result<Run<R>, Error>) -> tsw_host::Task<R> {
    match r.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Waiting(t) => t,
        Run::Done(_) => panic!("{e:?}: done without waiting"),
    }
}

fn done<R>(e: Engine, r: Result<Run<R>, Error>) -> R {
    match r.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Done(v) => v,
        Run::Waiting(_) => panic!("{e:?}: still waiting"),
    }
}

#[test]
fn an_async_method_waits_for_the_host_and_resumes() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (3, "png".to_owned())),
        );
        assert_eq!(p.data().asked.len(), 1, "{e:?}");
        assert_eq!(p.data().asked[0].0, "png", "{e:?}");
        assert_eq!(task.waits()[0].ticket(), p.data().asked[0].1, "{e:?}");
        assert_eq!(
            done(*e, p.complete(task.waits()[0].ticket(), task, 39_i64)),
            42,
            "{e:?}"
        );
    }
}

#[test]
fn an_async_method_may_answer_at_once() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = done(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (2, "now".to_owned())),
        );
        assert_eq!(got, 202, "{e:?}");
    }
}

#[test]
fn an_async_method_waits_more_than_once() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let first = waiting(*e, p.call_async::<(i64,), i64>("pickTwice", (1,)));
        let second = waiting(*e, p.complete(first.waits()[0].ticket(), first, 4_i64));
        assert_eq!(
            done(*e, p.complete(second.waits()[0].ticket(), second, 2_i64)),
            42,
            "{e:?}"
        );
    }
}

#[test]
fn a_job_freed_by_the_host_still_resumes_the_waiting_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        let w = p.data().wins[0];
        assert!(p.drop_res(w), "{e:?}: the job is live");
        assert_eq!(
            done(*e, p.complete(task.waits()[0].ticket(), task, 1_i64)),
            1,
            "{e:?}"
        );
        assert_eq!(p.data().marks, [1], "{e:?}");
    }
}

#[test]
fn a_freed_job_used_after_the_await_stops_the_program() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (3, "png".to_owned())),
        );
        let w = p.data().wins[0];
        assert!(p.drop_res(w), "{e:?}: the job is live");
        let stop = p
            .complete(task.waits()[0].ticket(), task, 1_i64)
            .err()
            .and_then(|err| err.trap().map(|t| t.stop));
        assert_eq!(stop, Some(Stop::Freed), "{e:?}");
        let again = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (5, "png".to_owned())),
        );
        assert_eq!(
            done(*e, p.complete(again.waits()[0].ticket(), again, 1_i64)),
            6,
            "{e:?}: runs again"
        );
    }
}

#[test]
fn a_job_dropped_by_the_program_still_resumes_the_waiting_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        let w = p.data().wins[0];
        p.call::<(Res<Job>,), ()>("close", (w,))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(
            done(*e, p.complete(task.waits()[0].ticket(), task, 1_i64)),
            1,
            "{e:?}"
        );
        assert_eq!(p.data().marks, [1], "{e:?}");
    }
}

#[test]
fn a_freed_job_resumes_every_async_function_that_awaits_it() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("outer", (3,)));
        let w = p.data().wins[0];
        assert!(p.drop_res(w), "{e:?}");
        assert_eq!(
            done(*e, p.complete(task.waits()[0].ticket(), task, 1_i64)),
            1,
            "{e:?}"
        );
        assert_eq!(p.data().marks, [1, 2], "{e:?}");
    }
}

#[test]
fn a_live_job_still_resumes_its_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        assert_eq!(
            done(*e, p.complete(task.waits()[0].ticket(), task, 9_i64)),
            9,
            "{e:?}"
        );
        assert_eq!(p.data().marks, [9], "{e:?}");
    }
}

#[test]
fn a_dropped_task_never_resumes() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (3, "png".to_owned())),
        );
        drop(task);
        p.compact().unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let again = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (4, "png".to_owned())),
        );
        assert_eq!(
            done(*e, p.complete(again.waits()[0].ticket(), again, 1_i64)),
            5,
            "{e:?}"
        );
    }
}

fn imports(wasm: &[u8]) -> Vec<String> {
    let mut out = vec![];
    for p in wasmparser::Parser::new(0).parse_all(wasm) {
        if let wasmparser::Payload::ImportSection(r) = p.expect("valid wasm") {
            out.extend(r.into_imports().map(|i| i.expect("import").name.to_owned()));
        }
    }
    out
}

#[test]
fn an_async_method_imports_its_result() {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let of = |n: &str| &out.interface.import(n).expect("imported").func;
    assert!(of("[method]Job.pick").is_async);
    assert!(!of("[method]Job.title").is_async);
    let names = imports(&out.wasm);
    let has = |n: &str| names.iter().any(|i| i == n);
    assert!(has("[result][method]Job.pick"), "{names:?}");
    assert!(!has("[result][method]Job.title"), "{names:?}");
}

fn refused(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled: {src}"),
        Err(e) => format!("{e:?}"),
    }
}

#[test]
fn an_async_method_needs_await_and_a_sync_one_refuses_it() {
    let head = "declare class Job {\n  pick(kind: string): Promise<i64>;\n  title(): i64;\n}\ndeclare function open(n: i64): Job;\n";
    let e = refused(&format!(
        "{head}export async function f(): Promise<i64> {{\n  const w = open(1);\n  w.pick(\"a\");\n  return 0;\n}}\n"
    ));
    assert!(e.contains("await"), "{e}");
    let e = refused(&format!(
        "{head}export function f(): i64 {{\n  const w = open(1);\n  w.pick(\"a\");\n  return 0;\n}}\n"
    ));
    assert!(e.contains("async"), "{e}");
    let e = refused(&format!(
        "{head}export async function f(): Promise<i64> {{\n  const w = open(1);\n  const t = await w.title();\n  return t;\n}}\n"
    ));
    assert!(e.contains("not async"), "{e}");
}

#[test]
fn a_world_gives_async_methods() {
    let wit = "world app {\n  resource job {\n    pick: async func(kind: string) -> s64;\n  }\n  import open: func(n: s64) -> job;\n  export f: async func(n: s64) -> s64;\n}\n";
    let world = tsw::World::parse(wit).unwrap_or_else(|e| panic!("world: {e}"));
    let src = "declare class job {\n  pick(kind: string): Promise<i64>;\n}\ndeclare function open(n: i64): job;\nexport async function f(n: i64): Promise<i64> {\n  const w = open(n);\n  const v = await w.pick(\"png\");\n  return v;\n}\n";
    let body = &src[src.find("export ").expect("an export")..];
    tsw::compile_for(body, &world).unwrap_or_else(|e| panic!("compile: {e:?}"));
    assert!(
        world
            .declarations()
            .starts_with("declare class job {\n  pick(kind: string): Promise<i64>;\n}\n")
    );
    assert!(tsw::compile_for(src, &world).is_err());
}
