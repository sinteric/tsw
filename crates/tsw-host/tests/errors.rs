use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop, Thrown};

const SRC: &str = r#"
declare function apply(f: (n: i64) => i64, n: i64): i64;
declare function keep(f: (n: i64) => i64): void;
declare function load(n: i64): Promise<i64>;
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
export function plain(n: i64): i64 {
  return find(n);
}
export function again(n: i64): i64 {
  try {
    return find(n);
  } catch (e) {
    if (e instanceof NotFound && e.id === 3) {
      return -1;
    }
    throw e;
  } finally {
    find(0);
  }
}
export function empty(): void {
  throw new Error();
}
export function text(n: i64): string | null {
  if (n > 2) {
    throw new Error("가나");
  }
  return null;
}
export function callback(n: i64): i64 {
  return apply((k) => find(k), n);
}
export function late(): void {
  keep((n) => find(n));
}
export async function wait(n: i64): Promise<i64> {
  const v = await load(n);
  try {
    return find(v);
  } finally {
    await load(1);
  }
}
export async function early(n: i64): Promise<i64> {
  return find(n);
}
export function spin(n: i64): i64 {
  let k = 0;
  try {
    while (k < n) {
      k += 1;
    }
  } catch {
    return -1;
  } finally {
    k = -2;
  }
  return k;
}
export function fails(n: i64): i64 {
  try {
    assert(n < 3);
    return n * 9223372036854775807;
  } catch {
    return -1;
  }
}
"#;

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

#[derive(Default)]
struct App {
    kept: Option<Kept<(i64,), i64>>,
}

fn program(e: Engine, call_stack: bool) -> Program<App> {
    let options = tsw::Options {
        call_stack,
        ..tsw::Options::default()
    };
    let out = tsw::compile_with(SRC, &options).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<App>::new(e);
    h.func(
        "apply",
        |cx: &mut Cx<'_, App>, f: GuestFn<(i64,), i64>, n: i64| cx.call(&f, (n,)),
    );
    h.func("keep", |cx: &mut Cx<'_, App>, f: GuestFn<(i64,), i64>| {
        let kept = cx.keep(&f)?;
        cx.data_mut().kept = Some(kept);
        Ok(())
    });
    h.func_async(
        "load",
        |cx: &mut Cx<'_, App>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, App::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn thrown(r: Result<i64, Error>) -> Thrown {
    match r {
        Err(Error::Thrown(t)) => *t,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn place(t: &Thrown) -> &str {
    let site = t.site.as_ref().expect("the module has its sites");
    let from = SRC
        .split_inclusive('\n')
        .take(site.line - 1)
        .map(str::len)
        .sum::<usize>();
    let line = &SRC[from + site.col - 1..];
    line.lines().next().unwrap_or("")
}

#[test]
fn an_uncaught_error_reaches_the_host() {
    for e in ENGINES {
        let mut p = program(e, false);
        assert_eq!(p.call::<_, i64>("plain", (2_i64,)).unwrap(), 2, "{e:?}");
        let t = thrown(p.call("plain", (7_i64,)));
        assert_eq!(
            (t.name.as_str(), t.message.as_str()),
            ("NotFound", "no item 7"),
            "{e:?}"
        );
        assert_eq!(place(&t), "throw new NotFound(n);", "{e:?}");
        assert_eq!(p.call::<_, i64>("plain", (1_i64,)).unwrap(), 1, "{e:?}");
        let err = p.call::<_, ()>("empty", ()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the program threw Error at main.ts:35:3",
            "{e:?}"
        );
        let err = p.call::<_, Option<String>>("text", (3_i64,)).unwrap_err();
        assert_eq!(
            err.thrown().map(|t| t.message.as_str()),
            Some("가나"),
            "{e:?}"
        );
        assert!(err.trap().is_none(), "{e:?}");
    }
}

#[test]
fn an_error_thrown_again_keeps_its_place() {
    for e in ENGINES {
        for stack in [false, true] {
            let mut p = program(e, stack);
            assert_eq!(p.call::<_, i64>("again", (3_i64,)).unwrap(), -1, "{e:?}");
            let t = thrown(p.call("again", (4_i64,)));
            assert_eq!(place(&t), "throw new NotFound(n);", "{e:?}");
            assert_eq!(p.call::<_, i64>("again", (1_i64,)).unwrap(), 1, "{e:?}");
        }
    }
}

#[test]
fn the_call_stack_names_the_calls_that_led_to_the_error() {
    for e in ENGINES {
        let mut p = program(e, true);
        let t = thrown(p.call("plain", (7_i64,)));
        let lines: Vec<usize> = t.stack.iter().map(|s| s.line).collect();
        assert_eq!(lines, [20], "{e:?}");
        assert!(t.stack.iter().all(|s| s.kind == TrapKind::Call), "{e:?}");
        let t = thrown(p.call("plain", (7_i64,)));
        assert_eq!(t.stack.len(), 1, "{e:?}: the depth does not grow");
    }
}

#[test]
fn an_error_in_a_callback_ends_the_host_call() {
    for e in ENGINES {
        let mut p = program(e, false);
        assert_eq!(p.call::<_, i64>("callback", (2_i64,)).unwrap(), 2, "{e:?}");
        let t = thrown(p.call("callback", (9_i64,)));
        assert_eq!(t.message, "no item 9", "{e:?}");
        p.call::<_, ()>("late", ()).unwrap();
        let kept = p
            .data_mut()
            .kept
            .take()
            .expect("the program gave a function");
        assert_eq!(p.run(&kept, (1_i64,)).unwrap(), 1, "{e:?}");
        assert_eq!(thrown(p.run(&kept, (5_i64,))).message, "no item 5", "{e:?}");
        assert_eq!(p.run(&kept, (2_i64,)).unwrap(), 2, "{e:?}");
    }
}

#[test]
fn an_error_ends_an_async_call() {
    for e in ENGINES {
        let mut p = program(e, false);
        let err = p.call_async::<_, i64>("early", (8_i64,)).map(|_| 0);
        assert_eq!(thrown(err).message, "no item 8", "{e:?}");
        let Run::Waiting(task) = p.call_async::<_, i64>("wait", (6_i64,)).unwrap() else {
            panic!("{e:?}: `wait` waits");
        };
        let Run::Waiting(task) = p.complete(task.waits()[0].ticket(), task, 6_i64).unwrap() else {
            panic!("{e:?}: the `finally` waits");
        };
        let err = p.complete(task.waits()[0].ticket(), task, 0_i64).map(|_| 0);
        assert_eq!(thrown(err).message, "no item 6", "{e:?}");
    }
}

#[test]
fn a_stop_is_not_caught() {
    for e in ENGINES {
        let mut p = program(e, false);
        p.set_budget(Some(10));
        let err = p.call::<_, i64>("spin", (100_i64,)).unwrap_err();
        assert_eq!(err.trap().map(|t| t.stop), Some(Stop::Budget), "{e:?}");
        p.set_budget(None);
        for (n, kind) in [(5_i64, TrapKind::Assert), (2, TrapKind::Overflow)] {
            let err = p.call::<_, i64>("fails", (n,)).unwrap_err();
            assert_eq!(err.trap().map(|t| t.stop), Some(Stop::Guest(kind)), "{e:?}");
        }
    }
}
