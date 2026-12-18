use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Res, Resource, Run, Ticket};

const SRC: &str = r#"
declare class Win {
  pick(kind: string): Promise<i64>;
  title(): i64;
}
declare function open(n: i64): Win;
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
export function close(w: Win): void {
  drop(w);
}
"#;

struct Win {
    n: i64,
}

impl Resource for Win {
    fn name() -> String {
        "Win".into()
    }
}

#[derive(Default)]
struct St {
    wins: Vec<Res<Win>>,
    asked: Vec<(String, Ticket)>,
    marks: Vec<i64>,
}

fn program(e: Engine) -> Program<St> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<St>::new(e);
    h.func(
        "open",
        |cx: &mut Cx<'_, St>, n: i64| -> Result<Res<Win>, Error> {
            let w = cx.new_res(Win { n })?;
            cx.data_mut().wins.push(w);
            Ok(w)
        },
    );
    h.func(
        "[method]Win.title",
        |cx: &mut Cx<'_, St>, w: Res<Win>| -> Result<i64, Error> { Ok(cx.res(w)?.n) },
    );
    h.func("mark", |cx: &mut Cx<'_, St>, n: i64| -> Result<(), Error> {
        cx.data_mut().marks.push(n);
        Ok(())
    });
    h.func_async(
        "[method]Win.pick",
        |cx: &mut Cx<'_, St>, w: Res<Win>, kind: String| -> Result<Answer<i64>, Error> {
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
        Run::Cancelled => panic!("{e:?}: cancelled"),
    }
}

fn done<R>(e: Engine, r: Result<Run<R>, Error>) -> R {
    match r.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Done(v) => v,
        Run::Waiting(_) => panic!("{e:?}: still waiting"),
        Run::Cancelled => panic!("{e:?}: cancelled"),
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
        assert_eq!(task.ticket(), p.data().asked[0].1, "{e:?}");
        assert!(task.this().is_some(), "{e:?}: the task names its window");
        assert_eq!(done(*e, p.complete(task, 39_i64)), 42, "{e:?}");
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
        let second = waiting(*e, p.complete(first, 4_i64));
        assert_eq!(done(*e, p.complete(second, 2_i64)), 42, "{e:?}");
    }
}

fn cancelled<R>(e: Engine, r: Result<Run<R>, Error>) {
    match r.unwrap_or_else(|err| panic!("{e:?}: {err}")) {
        Run::Cancelled => {}
        Run::Done(_) => panic!("{e:?}: resumed after its window was freed"),
        Run::Waiting(t) => panic!("{e:?}: still waiting on {}", t.waiting_on()),
    }
}

#[test]
fn a_window_freed_by_the_host_cancels_the_waiting_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        let h = task.this().expect("the window");
        assert!(p.drop_handle(h), "{e:?}: the window is live");
        cancelled(*e, p.complete(task, 1_i64));
        assert!(
            p.data().marks.is_empty(),
            "{e:?}: the code after the await ran"
        );
        let again = waiting(
            *e,
            p.call_async::<(i64, String), i64>("pickOne", (5, "png".to_owned())),
        );
        assert_eq!(done(*e, p.complete(again, 1_i64)), 6, "{e:?}: runs again");
    }
}

#[test]
fn a_window_dropped_by_the_program_cancels_the_waiting_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        let w = p.data().wins[0];
        p.call::<(Res<Win>,), ()>("close", (w,))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        cancelled(*e, p.complete(task, 1_i64));
        assert!(
            p.data().marks.is_empty(),
            "{e:?}: the code after the await ran"
        );
    }
}

#[test]
fn a_cancelled_call_ends_every_async_function_that_awaits_it() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("outer", (3,)));
        assert!(p.drop_handle(task.this().expect("the window")), "{e:?}");
        cancelled(*e, p.complete(task, 1_i64));
        assert!(p.data().marks.is_empty(), "{e:?}: {:?}", p.data().marks);
        p.compact().unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let again = waiting(*e, p.call_async::<(i64,), i64>("outer", (4,)));
        assert_eq!(done(*e, p.complete(again, 7_i64)), 7, "{e:?}");
        assert_eq!(p.data().marks, [7, 8], "{e:?}");
    }
}

#[test]
fn a_live_window_still_resumes_its_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let task = waiting(*e, p.call_async::<(i64,), i64>("pickMarked", (3,)));
        assert_eq!(done(*e, p.complete(task, 9_i64)), 9, "{e:?}");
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
        assert_eq!(done(*e, p.complete(again, 1_i64)), 5, "{e:?}");
    }
}

#[test]
fn an_async_method_imports_its_result() {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    assert!(out.interface.import("[method]Win.pick").is_some());
    assert!(out.interface.import("[result][method]Win.pick").is_some());
    assert!(out.interface.import("[result][method]Win.title").is_none());
}

fn refused(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled: {src}"),
        Err(e) => format!("{e:?}"),
    }
}

#[test]
fn an_async_method_needs_await_and_a_sync_one_refuses_it() {
    let head = "declare class Win {\n  pick(kind: string): Promise<i64>;\n  title(): i64;\n}\ndeclare function open(n: i64): Win;\n";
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
    let wit = "world app {\n  resource win {\n    pick: async func(kind: string) -> s64;\n  }\n  import open: func(n: s64) -> win;\n  export f: async func(n: s64) -> s64;\n}\n";
    let world = tsw::World::parse(wit).unwrap_or_else(|e| panic!("world: {e}"));
    let src = "declare class win {\n  pick(kind: string): Promise<i64>;\n}\ndeclare function open(n: i64): win;\nexport async function f(n: i64): Promise<i64> {\n  const w = open(n);\n  const v = await w.pick(\"png\");\n  return v;\n}\n";
    let body = &src[src.find("export ").expect("an export")..];
    tsw::compile_for(body, &world).unwrap_or_else(|e| panic!("compile: {e:?}"));
    assert!(
        world
            .declarations()
            .starts_with("declare class win {\n  pick(kind: string): Promise<i64>;\n}\n")
    );
    assert!(tsw::compile_for(src, &world).is_err());
}
