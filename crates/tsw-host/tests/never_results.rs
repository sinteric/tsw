use std::convert::Infallible;

use tsw::{Wit, World};
use tsw_host::{
    Answer, Cx, Engine, Error, Field, GuestFn, Host, HostFn, Kept, Program, Res, Resource, Run,
    Task, Thrown, Val,
};

const SRC: &str = r#"
declare class Doc {
  close(why: string): never;
}
declare namespace app {
  function halt(n: i64): never;
}
declare function refuse(words: string): never;
declare function data(n: i64): never;
declare function doc(): Doc;
declare function gone(n: i64): Promise<never>;
declare function each(f: (n: i64) => never, n: i64): string;
declare function keep(f: (n: i64) => never): void;
declare function maker(): (n: i64) => never;

type Row = { id: i64; name: string | null };

function nameOf(row: Row): string {
  if (row.name === null) {
    refuse(`row ${row.id} has no name`);
  }
  return row.name.toUpperCase();
}
function small(n: i64): i64 {
  if (n < 10) return n;
  app.halt(n);
}
const picked = (n: i64): i64 => (n < 10 ? n : refuse("too many"));
function closed(d: Doc): never {
  return d.close("shut");
}
export function name(id: i64, name: string | null): string {
  return nameOf({ id, name });
}
export function each1(k: i64, n: i64): string {
  let after = "";
  try {
    switch (k) {
      case 0: return `${small(n)}`;
      case 1: return `${picked(n)}`;
      case 2: return data(n);
      case 3: return closed(doc());
      case 4: return each((x) => refuse(`${x}`), n);
      case 5: return maker()(n);
      default: refuse(`no case ${k}`);
    }
  } catch (e) {
    after = `${e}`;
  } finally {
    after += "!";
  }
  return after;
}
export async function wait(n: i64): Promise<string> {
  const words = `${n}`;
  try {
    if (n > 0) {
      return await gone(n);
    }
    return words;
  } catch (e) {
    return `${words} ${e}`;
  }
}
export async function open(n: i64): Promise<i64> {
  return n > 0 ? await gone(n) : n;
}
export function fail(why: string): never {
  throw new RangeError(why);
}
export function hold(k: i64): void {
  keep((n) => refuse(`${k + n}`));
}
export function failer(): (n: i64) => never {
  return (n) => refuse(`given ${n}`);
}
"#;

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

struct Doc;

impl Resource for Doc {
    fn name() -> String {
        "Doc".to_owned()
    }
}

type Fails = Kept<(i64,), Infallible>;
type C<'a> = Cx<'a, Option<Fails>>;

fn no<X>(name: &str, words: impl std::fmt::Display) -> Result<X, Error> {
    Err(Thrown::named(name, words.to_string()).into())
}

fn host(e: Engine) -> Host<Option<Fails>> {
    let mut h = Host::new(e);
    h.func("doc", |cx: &mut C<'_>| cx.new_res(Doc));
    h.resource::<Doc>()
        .method("close", |_: &mut C<'_>, _: Res<Doc>, why: String| {
            no::<Infallible>("Closed", why)
        })
        .params(&["why"]);
    h.namespace("app")
        .func("halt", |_: &mut C<'_>, n: i64| no::<Infallible>("Halt", n))
        .params(&["n"]);
    h.func("refuse", |_: &mut C<'_>, words: String| {
        no::<Infallible>("Refused", words)
    })
    .params(&["words"]);
    let n = || vec![Field::new("n", Wit::S64)];
    h.func_dyn("data", n(), Some(Wit::Never), |_, args| match args[..] {
        [Val::S64(n)] if n > 90 => Ok((n > 91).then_some(Val::S64(n))),
        _ => no("Data", format!("{args:?}")),
    });
    h.func_async("gone", |cx: &mut C<'_>, n: i64| {
        if n > 5 {
            return no("Gone", n);
        }
        Ok(Answer::<Infallible>::Later(cx.defer()))
    })
    .params(&["n"]);
    h.func(
        "each",
        |cx: &mut C<'_>, f: GuestFn<(i64,), Infallible>, n: i64| match cx.call(&f, (n,)) {
            Err(Error::Thrown(t)) if n < 10 => Ok(format!("kept {}", t.message)),
            Err(e) => Err(e),
        },
    )
    .params(&["f", "n"]);
    h.func("keep", |cx: &mut C<'_>, f: GuestFn<(i64,), Infallible>| {
        let kept = cx.keep(&f)?;
        *cx.data_mut() = Some(kept);
        Ok(())
    })
    .params(&["f"]);
    h.func("maker", |_: &mut C<'_>| {
        Ok(HostFn::<(i64,), Infallible>::new(
            |_: &mut C<'_>, n: i64| no("Made", n),
        ))
    });
    h
}

fn program(e: Engine) -> Program<Option<Fails>> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err}"));
    host(e)
        .instantiate(&out, None)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn thrown<R: std::fmt::Debug>(r: Result<R, Error>) -> Thrown {
    match r {
        Err(Error::Thrown(t)) => *t,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn line_of(t: &Thrown) -> &str {
    let line = t.site.as_ref().expect("the module has its sites").line;
    SRC.lines().nth(line - 1).unwrap_or("").trim()
}

fn waiting<R>(r: Result<Run<R>, Error>) -> Task<R> {
    match r {
        Ok(Run::Waiting(t)) => t,
        Ok(Run::Done(_)) => panic!("expected a wait"),
        Err(e) => panic!("{e}"),
    }
}

fn done<R>(r: Result<Run<R>, Error>) -> R {
    match r {
        Ok(Run::Done(r)) => r,
        Ok(Run::Waiting(t)) => panic!("expected an end, not {t:?}"),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn what_follows_a_call_that_never_returns_is_narrowed() {
    for e in ENGINES {
        let mut p = program(e);
        let got: String = p.call("name", (1_i64, Some("kim".to_owned()))).unwrap();
        assert_eq!(got, "KIM", "{e:?}");
        let t = thrown(p.call::<_, String>("name", (4_i64, None::<String>)));
        assert_eq!(
            (&*t.name, &*t.message),
            ("Refused", "row 4 has no name"),
            "{e:?}"
        );
        assert_eq!(line_of(&t), "refuse(`row ${row.id} has no name`);", "{e:?}");
    }
}

#[test]
fn a_program_catches_what_such_a_function_throws() {
    let small = [
        "3",
        "3",
        "Data: [S64(3)]!",
        "Closed: shut!",
        "kept 3",
        "Made: 3!",
        "Refused: no case 6!",
    ];
    let large = [
        "Halt: 30!",
        "Refused: too many!",
        "Data: [S64(30)]!",
        "Closed: shut!",
        "Refused: 30!",
        "Made: 30!",
        "Refused: no case 6!",
    ];
    for e in ENGINES {
        let mut p = program(e);
        for (n, wants) in [(3_i64, small), (30, large)] {
            for (k, want) in (0_i64..).zip(wants) {
                let got: String = p.call("each1", (k, n)).unwrap();
                assert_eq!(got, want, "{e:?}, case {k}");
            }
        }
    }
}

#[test]
fn a_promise_of_never_is_refused_now_or_later() {
    for e in ENGINES {
        let mut p = program(e);
        assert_eq!(done::<String>(p.call_async("wait", (0_i64,))), "0", "{e:?}");
        let got: String = done(p.call_async("wait", (6_i64,)));
        assert_eq!(got, "6 Gone: 6", "{e:?}");
        let t: Task<String> = waiting(p.call_async("wait", (3_i64,)));
        let got = done(p.refuse(t.waits()[0].ticket(), t, Thrown::new("late")));
        assert_eq!(got, "3 Error: late", "{e:?}");
        let t: Task<i64> = waiting(p.call_async("open", (3_i64,)));
        let r = p.refuse(t.waits()[0].ticket(), t, Thrown::new("late"));
        assert_eq!(thrown(r.map(|_| ())).message, "late", "{e:?}");
        for v in [None, Some(Val::S64(1))] {
            let t: Task<i64> = waiting(p.call_async("open", (3_i64,)));
            let r = p.complete(t.waits()[0].ticket(), t, v).map(|_| ());
            assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {r:?}");
        }
        let t: Task<i64> = waiting(p.call_async("open", (3_i64,)));
        let r = p.complete(t.waits()[0].ticket(), t, 1_i64).map(|_| ());
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {r:?}");
    }
}

#[test]
fn the_host_runs_functions_that_never_return() {
    for e in ENGINES {
        let mut p = program(e);
        let t = thrown(p.call::<_, Infallible>("fail", ("no".to_owned(),)));
        assert_eq!((&*t.name, &*t.message), ("RangeError", "no"), "{e:?}");
        p.call::<_, ()>("hold", (40_i64,)).unwrap();
        let f = p.data_mut().take().expect("kept");
        for n in 0..20_i64 {
            assert_eq!(
                thrown(p.run(&f, (n,))).message,
                format!("{}", 40 + n),
                "{e:?}"
            );
        }
        let f: GuestFn<(i64,), Infallible> = p.call("failer", ()).unwrap();
        let f = p.keep(&f).unwrap();
        assert_eq!(thrown(p.run(&f, (2_i64,))).message, "given 2", "{e:?}");
    }
}

#[test]
fn a_host_that_returns_all_the_same_ends_the_call() {
    for e in ENGINES {
        let mut p = program(e);
        for n in [91_i64, 92] {
            let r = p.call::<_, String>("each1", (2_i64, n));
            assert!(
                r.as_ref()
                    .is_err_and(|e| e.to_string().contains("`never` returned")),
                "{e:?}: {r:?}"
            );
        }
        let mut h = Host::<()>::new(e);
        h.func("refuse", |_: &mut Cx<'_, ()>| Ok(1_i64));
        let out = tsw::compile(
            "declare function refuse(): never; export function run(): i64 { refuse(); }",
        )
        .unwrap();
        let r = h.instantiate(&out, ()).map(|_| ());
        assert!(matches!(r, Err(Error::Link(_))), "{e:?}: {r:?}");
    }
}

#[test]
fn a_world_declares_functions_that_never_return() {
    let mut h = host(Engine::Wasmi);
    h.export::<(String,), Infallible>("fail");
    h.export_async::<(i64,), Infallible>("lost");
    let w = h.world().unwrap();
    let text = w.declarations();
    for line in [
        "close(why: string): never;",
        "function halt(n: i64): never;",
        "declare function refuse(words: string): never;",
        "declare function gone(n: i64): Promise<never>;",
        "declare function keep(f: (a: i64) => never): void;",
        "export declare function fail(a: string): never;",
        "export declare function lost(a: i64): Promise<never>;",
    ] {
        assert!(text.contains(line), "`{line}` in\n{text}");
    }
    assert_eq!(
        World::from_declarations(&text).unwrap().declarations(),
        text,
        "reads back"
    );
    let src = "export function fail(why: string): never { refuse(why); }
export async function lost(n: i64): Promise<never> { return await gone(n); }";
    let out = tsw::compile_for(src, &w).unwrap_or_else(|e| panic!("compile: {e}"));
    for e in ENGINES {
        let mut p = host(e).instantiate(&out, None).unwrap();
        let t = thrown(p.call::<_, Infallible>("fail", ("no".to_owned(),)));
        assert_eq!(t.message, "no", "{e:?}");
        let t: Task<Infallible> = waiting(p.call_async("lost", (1_i64,)));
        let r = p.refuse(t.waits()[0].ticket(), t, Thrown::new("late"));
        assert_eq!(thrown(r.map(|_| ())).message, "late", "{e:?}");
    }
}

#[test]
fn never_is_only_a_result_in_a_world() {
    let never = |t: Wit| {
        let mut h = Host::<()>::new(Engine::Wasmi);
        h.func_dyn("f", vec![Field::new("a", t)], None, |_, _| Ok(None));
        h.world().map(|_| ())
    };
    for t in [
        Wit::Never,
        Wit::Option(Box::new(Wit::Never)),
        Wit::List(Box::new(Wit::Never)),
    ] {
        let r = never(t);
        assert!(matches!(r, Err(Error::World(_))), "{r:?}");
    }
    for text in [
        "declare function f(a: never): void;",
        "declare function f(): never[];",
        "declare function f(): never | null;",
        "type Row = { a: never };",
    ] {
        assert!(World::from_declarations(text).is_err(), "`{text}`");
        assert!(
            tsw::compile(text).is_err() || text.starts_with("type"),
            "`{text}`"
        );
    }
}
