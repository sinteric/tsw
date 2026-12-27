use tsw::Wit;
use tsw_host::{
    Answer, Async, Cx, Engine, Error, Field, GuestFn, Host, HostFn, Kept, Program, Record, Res,
    Resource, Run, Scope, Stop, Task, Thrown, Val,
};

const SRC: &str = r#"
type Row = { id: i64; name: string; tags: string[] };
type Size = "small" | "large";
declare class Item {
  rename(name: string): boolean;
}
declare function item(): Item;
declare function num(n: i64): i64;
declare function text(n: i64): string;
declare function row(n: i64): Row;
declare function rows(n: i64): Row[];
declare function maybe(n: i64): f64 | null;
declare function flag(n: i64): boolean;
declare function size(n: i64): Size;
declare function save(n: i64): void;
declare function broken(): i64;
declare function data(n: i64): i64;
declare function apply(f: (n: i64) => i64, n: i64): i64;
declare function orElse(f: (n: i64) => i64, n: i64, other: i64): i64;
declare function stash(f: (n: i64) => i64, n: i64): void;
declare function again(): void;
declare function keep(f: (n: i64) => i64): void;
declare function load(n: i64): Promise<Row>;
declare function push(n: i64): Promise<void>;
declare function maker(): (n: i64) => i64;
declare function loader(): (n: i64) => Promise<i64>;

class NotFound extends Error {
  name = "NotFound";
  readonly id: i64;
  constructor(id: i64) {
    super(`no item ${id}`);
    this.id = id;
  }
}
function find(n: i64): i64 {
  if (n > 2) {
    throw new NotFound(n);
  }
  return n;
}
function said(e: unknown): string {
  if (e instanceof NotFound) {
    return `${e.id}|${e}`;
  }
  return e instanceof Error ? `${e.name}|${e.message}` : "";
}
export function each(k: i64, n: i64): string {
  let after = "";
  try {
    switch (k) {
      case 0: return `${num(n)}`;
      case 1: return text(n);
      case 2: return row(n).tags.join();
      case 3: return `${rows(n).length}`;
      case 4: return `${maybe(n) ?? -1}`;
      case 5: return `${flag(n)}`;
      case 6: return size(n);
      case 7: {
        save(n);
        return "saved";
      }
      case 8: return `${data(n)}`;
      case 9: return `${[1, n].map(num).length}`;
      case 10: {
        const f: (n: i64) => i64 = num;
        return `${f(n)}`;
      }
      case 11: return `${maker()(n)}`;
      case 12: return `${item().rename(`${n}`)}`;
    }
    return "none";
  } catch (e) {
    after = said(e);
  } finally {
    after += "!";
  }
  return after;
}
export function plain(n: i64): i64 {
  return num(n) + 1;
}
export function hostFails(): i64 {
  try {
    return broken();
  } catch {
    return -1;
  }
}
export function through(n: i64): string {
  try {
    return `${apply((k) => apply(find, k), n)}`;
  } catch (e) {
    return said(e);
  }
}
export function uncaught(n: i64): i64 {
  return apply(find, n);
}
export function instead(n: i64): i64 {
  return orElse(find, n, 40) + orElse(find, 1, 0);
}
export function later(n: i64): string {
  stash(find, n);
  let sum = 0;
  for (let i = 0; i < 100; i++) {
    sum += [i].length;
  }
  try {
    again();
  } catch (e) {
    return `${said(e)} ${sum}`;
  }
  return "";
}
export function onlyAgain(): string {
  try {
    again();
  } catch (e) {
    return said(e);
  }
  return "";
}
export function hold(): void {
  keep(find);
}
export async function loaded(n: i64): Promise<string> {
  const word = `${n}`;
  try {
    const r = await load(n);
    await push(n);
    return r.name;
  } catch (e) {
    return `${word} ${said(e)}`;
  } finally {
    await push(0);
  }
}
export async function wait(n: i64): Promise<i64> {
  const f = loader();
  const v = await f(n);
  return v;
}
export async function open(n: i64): Promise<string> {
  const r = await load(n);
  return r.name;
}
"#;

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    id: i64,
    name: String,
    tags: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, tsw_host::Enum)]
enum Size {
    Small,
    Large,
}

struct Item;

impl Resource for Item {
    fn name() -> String {
        "Item".to_owned()
    }
}

#[derive(Default)]
struct App {
    kept: Option<Kept<(i64,), i64>>,
    error: Option<Thrown>,
}

type C<'a> = Cx<'a, App>;

fn row(n: i64) -> Row {
    Row {
        id: n,
        name: format!("row {n}"),
        tags: vec!["a".into(), "b".into()],
    }
}

fn given<X>(n: i64, x: X) -> Result<X, Error> {
    if n > 5 {
        return Err(Thrown::named("Denied", format!("{n} is over 5 가")).into());
    }
    Ok(x)
}

fn answer<X>(cx: &mut C<'_>, n: i64, x: X) -> Result<Answer<X>, Error> {
    match n {
        0 => Ok(Answer::Now(x)),
        1..=5 => Ok(Answer::Later(cx.defer())),
        n => given(n, Answer::Now(x)),
    }
}

fn host(e: Engine) -> Host<App> {
    let mut h = Host::<App>::new(e);
    h.func("item", |cx: &mut C<'_>| cx.new_res(Item));
    h.resource::<Item>()
        .method("rename", |_: &mut C<'_>, _: Res<Item>, name: String| {
            given(name.parse().unwrap_or(0), true)
        });
    h.func("num", |_: &mut C<'_>, n: i64| given(n, n));
    h.func("text", |_: &mut C<'_>, n: i64| given(n, "ok".to_owned()));
    h.func("row", |_: &mut C<'_>, n: i64| given(n, row(n)));
    h.func("rows", |_: &mut C<'_>, n: i64| given(n, vec![row(n)]));
    h.func("maybe", |_: &mut C<'_>, n: i64| given(n, Some(1.5_f64)));
    h.func("flag", |_: &mut C<'_>, n: i64| given(n, true));
    h.func("size", |_: &mut C<'_>, n: i64| {
        given(n, if n > 1 { Size::Large } else { Size::Small })
    });
    h.func("save", |_: &mut C<'_>, n: i64| given(n, ()));
    h.func("broken", |_: &mut C<'_>| -> Result<i64, Error> {
        Err(Error::host("the disk is full"))
    });
    let param = Field::new("n", Wit::S64);
    h.func_dyn("data", vec![param], Some(Wit::S64), |_, args| {
        let [Val::S64(n)] = args[..] else {
            return Err(Error::host("one number"));
        };
        given(n, Some(Val::S64(n)))
    });
    h.func(
        "apply",
        |cx: &mut C<'_>, f: GuestFn<(i64,), i64>, n: i64| cx.call(&f, (n,)),
    );
    h.func(
        "orElse",
        |cx: &mut C<'_>, f: GuestFn<(i64,), i64>, n: i64, other: i64| match cx.call(&f, (n,)) {
            Err(Error::Thrown(t)) if t.name == "NotFound" => cx.call(&f, (other - 38,)),
            done => done,
        },
    );
    h.func(
        "stash",
        |cx: &mut C<'_>, f: GuestFn<(i64,), i64>, n: i64| {
            if let Err(Error::Thrown(t)) = cx.call(&f, (n,)) {
                cx.data_mut().error = Some(*t);
            }
            Ok(())
        },
    );
    h.func("again", |cx: &mut C<'_>| match cx.data().error.clone() {
        Some(t) => Err(t.into()),
        None => Ok(()),
    });
    h.func("keep", |cx: &mut C<'_>, f: GuestFn<(i64,), i64>| {
        let kept = cx.keep(&f)?;
        cx.data_mut().kept = Some(kept);
        Ok(())
    });
    h.func_async("load", |cx: &mut C<'_>, n: i64| answer(cx, n, row(n)));
    h.func_async("push", |cx: &mut C<'_>, n: i64| answer(cx, n, ()));
    h.func("maker", |_: &mut C<'_>| {
        Ok(HostFn::<(i64,), i64>::new(|_: &mut C<'_>, n: i64| {
            given(n, n)
        }))
    });
    h.func("loader", |_: &mut C<'_>| {
        Ok(HostFn::<(i64,), Async<i64>>::new_async(
            |cx: &mut C<'_>, n: i64| answer(cx, n, n),
        ))
    });
    h
}

fn program(e: Engine) -> Program<App> {
    let options = tsw::Options {
        call_stack: true,
        ..tsw::Options::default()
    };
    let out = tsw::compile_with(SRC, &options).unwrap_or_else(|err| panic!("compile: {err}"));
    host(e)
        .instantiate(&out, App::default())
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

#[test]
fn a_refusal_is_an_error_the_program_catches() {
    let fine = [
        "1", "ok", "a,b", "1", "1.5", "true", "small", "saved", "1", "2", "1", "1", "true",
    ];
    for e in ENGINES {
        let mut p = program(e);
        for (k, want) in (0_i64..).zip(fine) {
            let got: String = p.call("each", (k, 1_i64)).unwrap();
            assert_eq!(got, want, "{e:?}, case {k}");
            let got: String = p.call("each", (k, 9_i64)).unwrap();
            assert_eq!(got, "Denied|9 is over 5 가!", "{e:?}, case {k}");
        }
    }
}

#[test]
fn a_refusal_that_nothing_catches_names_the_call() {
    for e in ENGINES {
        let mut p = program(e);
        let t = thrown(p.call::<_, i64>("plain", (7_i64,)));
        assert_eq!((&*t.name, &*t.message), ("Denied", "7 is over 5 가"));
        assert_eq!(line_of(&t), "return num(n) + 1;", "{e:?}");
        assert_eq!(p.call::<_, i64>("plain", (1_i64,)).unwrap(), 2, "{e:?}");
    }
}

#[test]
fn a_failed_host_is_not_caught() {
    for e in ENGINES {
        let mut p = program(e);
        let r = p.call::<_, i64>("hostFails", ());
        assert!(matches!(r, Err(Error::Host(_))), "{e:?}: {r:?}");
    }
}

#[test]
fn an_error_passes_through_the_host_as_it_is() {
    for e in ENGINES {
        let mut p = program(e);
        let got: String = p.call("through", (2_i64,)).unwrap();
        assert_eq!(got, "2", "{e:?}");
        let got: String = p.call("through", (8_i64,)).unwrap();
        assert_eq!(got, "8|NotFound: no item 8", "{e:?}");
        let t = thrown(p.call::<_, i64>("uncaught", (8_i64,)));
        assert_eq!(line_of(&t), "throw new NotFound(n);", "{e:?}");
        assert_eq!(p.call::<_, i64>("instead", (8_i64,)).unwrap(), 3, "{e:?}");
        let got: String = p.call("later", (8_i64,)).unwrap();
        assert_eq!(got, "8|NotFound: no item 8 100", "{e:?}");
        let got: String = p.call("onlyAgain", ()).unwrap();
        assert_eq!(got, "NotFound|no item 8", "{e:?}: a later call");
    }
}

#[test]
fn a_kept_function_gives_its_error_to_the_host() {
    for e in ENGINES {
        let mut p = program(e);
        p.call::<_, ()>("hold", ()).unwrap();
        let f = p.data_mut().kept.take().expect("kept");
        for _ in 0..20 {
            let t = thrown(p.run(&f, (5_i64,)));
            assert_eq!((&*t.name, &*t.message), ("NotFound", "no item 5"));
            assert_eq!(line_of(&t), "throw new NotFound(n);", "{e:?}");
            assert_eq!(p.run(&f, (2_i64,)).unwrap(), 2, "{e:?}");
        }
    }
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
fn an_async_call_is_refused_now_or_later() {
    for e in ENGINES {
        let mut p = program(e);
        let got: String = done(p.call_async("loaded", (0_i64,)));
        assert_eq!(got, "row 0", "{e:?}");
        let got: String = done(p.call_async("loaded", (6_i64,)));
        assert_eq!(got, "6 Denied|6 is over 5 가", "{e:?}");
        let t: Task<String> = waiting(p.call_async("loaded", (3_i64,)));
        let got = done(p.refuse(t.waits()[0].ticket(), t, Thrown::new("no such row")));
        assert_eq!(got, "3 Error|no such row", "{e:?}");
        let t: Task<String> = waiting(p.call_async("loaded", (4_i64,)));
        let t = waiting(p.complete(t.waits()[0].ticket(), t, row(4)));
        assert_eq!(t.waits()[0].import(), "push", "{e:?}");
        let (r, scope) = p.refuse_with(7_u8, t.waits()[0].ticket(), t, Thrown::named("Full", ""));
        assert_eq!((done(r), scope), ("4 Full|".to_owned(), 7), "{e:?}");
        let t: Task<String> = waiting(p.call_async("open", (3_i64,)));
        let t = thrown(
            p.refuse(t.waits()[0].ticket(), t, Thrown::new("gone"))
                .map(|_| ()),
        );
        assert_eq!(line_of(&t), "const r = await load(n);", "{e:?}");
        let got: String = done(p.call_async("open", (0_i64,)));
        assert_eq!(got, "row 0", "{e:?}");
    }
}

struct Lent;

impl Scope for Lent {
    type Cx<'a> = u8;
}

#[test]
fn an_async_function_of_the_host_is_refused() {
    for e in ENGINES {
        let mut p = program(e);
        assert_eq!(done::<i64>(p.call_async("wait", (0_i64,))), 0, "{e:?}");
        let t = thrown(p.call_async::<_, i64>("wait", (8_i64,)).map(|_| ()));
        assert_eq!(t.message, "8 is over 5 가", "{e:?}");
        let t: Task<i64> = waiting(p.call_async("wait", (2_i64,)));
        let r = p.refuse_in::<Lent, _>(&mut 1, t.waits()[0].ticket(), t, Thrown::new("late"));
        assert_eq!(thrown(r.map(|_| ())).message, "late", "{e:?}");
        let mut other = program(e);
        let t: Task<i64> = waiting(p.call_async("wait", (2_i64,)));
        let r = other
            .refuse(t.waits()[0].ticket(), t, Thrown::new("late"))
            .map(|_| ());
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {r:?}");
    }
}

#[test]
fn a_refusal_past_the_memory_limit_stops() {
    let out = tsw::compile(
        "declare function f(): i64; export function run(): i64 { try { return f(); } catch { return 1; } }",
    )
    .unwrap();
    for e in ENGINES {
        let mut h = Host::<()>::new(e);
        h.max_memory(1 << 20);
        h.func("f", |_: &mut Cx<'_, ()>| -> Result<i64, Error> {
            Err(Thrown::new("x".repeat(2 << 20)).into())
        });
        let mut p = h.instantiate(&out, ()).unwrap();
        let r = p.call::<_, i64>("run", ());
        let stop = r.as_ref().err().and_then(Error::trap).map(|t| t.stop);
        assert_eq!(stop, Some(Stop::Memory), "{e:?}: {r:?}");
    }
}
