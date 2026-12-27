use tsw_host::{
    Answer, Async, Cx, Engine, Enum, Error, GuestFn, Host, Kept, Record, Res, Resource, Run, Ticket,
};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

#[derive(Enum, Debug, PartialEq, Clone, Copy)]
enum Color {
    Red,
    Green,
    Blue,
}

#[derive(Record, Debug, PartialEq, Clone)]
struct Point {
    x: i64,
    y: i64,
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Quad {
    a: i64,
    b: i64,
    c: f64,
    d: f64,
}

#[test]
fn enums_and_many_params() {
    let out = build(
        r#"
type Color = "red" | "green" | "blue";
export function next(c: Color): Color { return c === "red" ? "green" : c === "green" ? "blue" : "red"; }
type Quad = { a: i64; b: i64; c: f64; d: f64 };
declare function wide(p: Quad, q: Quad, r: Quad, s: Quad, n: i64): f64;
export function sum(p: Quad, q: Quad, r: Quad, s: Quad, n: i64): f64 {
  return p.c + q.c + r.c + s.c + wide(p, q, r, s, n);
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "wide",
            |_: &mut Cx<'_, ()>,
             p: Quad,
             q: Quad,
             r: Quad,
             s: Quad,
             n: i64|
             -> Result<f64, Error> { Ok((p.a + q.a + r.b + s.b + n) as f64) },
        );
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(Color,), Color>("next", (Color::Blue,))
                .expect("next"),
            Color::Red,
            "{e:?}"
        );
        let f = p.func::<(Color,), Color>("next").expect("func");
        assert_eq!(
            p.invoke(&f, (Color::Red,)).expect("invoke"),
            Color::Green,
            "{e:?}"
        );
        let q = |a: i64| Quad {
            a,
            b: a * 2,
            c: 0.5,
            d: 0.25,
        };
        let s: f64 = p.call("sum", (q(1), q(2), q(3), q(4), 9i64)).expect("sum");
        assert!(
            (s - (2.0 + 1.0 + 2.0 + 6.0 + 8.0 + 9.0)).abs() < 1e-9,
            "{e:?}: {s}"
        );
    }
}

#[test]
fn wrong_types_are_refused() {
    let out = build("export function f(a: i64): i64 { return a; }");
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiate");
        assert!(
            matches!(p.func::<(String,), i64>("f"), Err(Error::Type(_))),
            "{e:?}"
        );
        assert!(
            matches!(p.func::<(i64,), i64>("g"), Err(Error::Link(_))),
            "{e:?}"
        );
    }
}

#[test]
fn missing_and_mistyped_imports_are_refused() {
    let out = build(
        "declare function point(k: i64): i64;\nexport function f(a: i64): i64 { return point(a); }",
    );
    for e in Engine::ALL {
        let h = Host::<()>::new(*e);
        assert!(
            matches!(h.instantiate(&out, ()), Err(Error::Link(_))),
            "{e:?}"
        );
        let mut h = Host::<()>::new(*e);
        h.func(
            "point",
            |_: &mut Cx<'_, ()>, s: String| -> Result<i64, Error> {
                Ok(i64::try_from(s.len()).unwrap_or(0))
            },
        );
        assert!(
            matches!(h.instantiate(&out, ()), Err(Error::Link(_))),
            "{e:?}"
        );
    }
}

#[test]
fn abi_version_is_checked() {
    let out = build("export function f(a: i64): i64 { return a; }");
    assert_eq!(
        tsw::abi_version(&out.wasm),
        Some(tsw::ABI_VERSION),
        "the compiler writes the version"
    );
    let bare = wasm_without_abi(&out.wasm);
    let mut wrong = bare.clone();
    append_custom(&mut wrong, "tsw.abi", &(tsw::ABI_VERSION + 1).to_le_bytes());
    for e in Engine::ALL {
        let h = Host::<()>::new(*e);
        assert!(
            matches!(
                h.instantiate_wasm(&bare, ()),
                Err(Error::Abi { got: None, .. })
            ),
            "{e:?}"
        );
        let got = h.instantiate_wasm(&wrong, ());
        assert!(
            matches!(got, Err(Error::Abi { got: Some(v), .. }) if v == tsw::ABI_VERSION + 1),
            "{e:?}"
        );
    }
}

fn wasm_without_abi(wasm: &[u8]) -> Vec<u8> {
    let mut out = wasm[..8].to_vec();
    for p in wasmparser::Parser::new(0).parse_all(wasm) {
        let p = p.expect("parse");
        if let Some((id, range)) = p.as_section() {
            if let wasmparser::Payload::CustomSection(c) = &p
                && c.name() == "tsw.abi"
            {
                continue;
            }
            out.push(id);
            let mut len = Vec::new();
            let range = usize::try_from(range.start).expect("start")
                ..usize::try_from(range.end).expect("end");
            leb(&mut len, range.len());
            out.extend(len);
            out.extend(&wasm[range]);
        }
    }
    out
}

fn leb(out: &mut Vec<u8>, mut n: usize) {
    loop {
        let b = u8::try_from(n & 0x7f).expect("seven bits");
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn append_custom(wasm: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut body = Vec::new();
    leb(&mut body, name.len());
    body.extend(name.as_bytes());
    body.extend(data);
    wasm.push(0);
    leb(wasm, body.len());
    wasm.extend(body);
}

#[test]
fn traps_name_their_site() {
    let out = build(
        "export function f(a: i64): i64 {\n  const xs: i64[] = [1, 2];\n  return idiv(xs.length, a);\n}\nexport function g(a: i64): i64 { return a + 1; }",
    );
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiate");
        let err = p.call::<(i64,), i64>("f", (0,)).expect_err("out of range");
        let t = err
            .trap()
            .unwrap_or_else(|| panic!("{e:?}: not a trap: {err}"));
        let site = t
            .site
            .as_ref()
            .unwrap_or_else(|| panic!("{e:?}: no site: {err}"));
        assert_eq!(site.line, 3, "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("g", (1,)).expect("after a trap"),
            2,
            "{e:?}"
        );
    }
}

#[test]
fn memory_is_capped() {
    let out = build(
        "export function f(n: i64): i64 {\n  const xs: i64[] = [];\n  for (let i = 0; i < n; i++) { xs.push(i); }\n  return xs.length;\n}",
    );
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.max_memory(2 << 20);
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(i64,), i64>("f", (100,)).expect("small"),
            100,
            "{e:?}"
        );
        assert!(p.call::<(i64,), i64>("f", (10_000_000,)).is_err(), "{e:?}");
    }
}

#[test]
fn host_runs_a_function_while_the_call_runs() {
    let out = build(
        r#"
type Point = { x: i64; y: i64 };
declare function applyNow(f: (x: i64) => i64): i64;
declare function applyAt(f: (p: Point) => i64): i64;
export function show(n: i64): i64 {
  const base = n * 10;
  return applyNow((x) => x + base) + applyAt((q) => q.x * q.y + base);
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "applyNow",
            |cx: &mut Cx<'_, ()>, f: GuestFn<(i64,), i64>| -> Result<i64, Error> {
                Ok(cx.call(&f, (1,))? + cx.call(&f, (2,))?)
            },
        );
        h.func(
            "applyAt",
            |cx: &mut Cx<'_, ()>, f: GuestFn<(Point,), i64>| -> Result<i64, Error> {
                cx.call(&f, (Point { x: 3, y: 4 },))
            },
        );
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(i64,), i64>("show", (1,)).expect("show"),
            1 + 10 + 2 + 10 + 12 + 10,
            "{e:?}"
        );
    }
}

#[derive(Default)]
struct Keeper {
    later: Vec<Kept<(), i64>>,
    hear: Vec<Kept<(String,), String>>,
}

#[test]
fn host_keeps_functions_and_runs_them_later() {
    let out = build(
        r#"
declare function later(f: () => i64): void;
declare function laterHear(f: (s: string) => string): void;
function bonus(x: i64): i64 { return x + 1; }
export function show(n: i64): void {
  const base = n * 10;
  const names: string[] = ["a", "b"];
  later(() => bonus(base));
  laterHear((s) => `${s} ${base} ${names.join(",")}`);
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<Keeper>::new(*e);
        h.func(
            "later",
            |cx: &mut Cx<'_, Keeper>, f: GuestFn<(), i64>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().later.push(k);
                Ok(())
            },
        );
        h.func(
            "laterHear",
            |cx: &mut Cx<'_, Keeper>, f: GuestFn<(String,), String>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().hear.push(k);
                Ok(())
            },
        );
        let mut p = h.instantiate(&out, Keeper::default()).expect("instantiate");
        for n in 1..=20 {
            p.call::<(i64,), ()>("show", (n,)).expect("show");
        }
        let later = p.data_mut().later.clone();
        let hear = p.data_mut().hear.clone();
        for (i, k) in later.iter().enumerate() {
            let n = i64::try_from(i).expect("small") + 1;
            assert_eq!(p.run(k, ()).expect("run"), n * 10 + 1, "{e:?}");
        }
        assert_eq!(
            p.run(&hear[4], ("x".to_owned(),)).expect("hear"),
            "x 50 a,b",
            "{e:?}"
        );
        drop((later, hear));
        p.data_mut().later.clear();
        p.data_mut().hear.truncate(1);
        p.compact().expect("compact");
        assert_eq!(p.held(), 1, "{e:?}");
        let hear = p.data_mut().hear.clone();
        assert_eq!(
            p.run(&hear[0], ("y".to_owned(),)).expect("hear"),
            "y 10 a,b",
            "{e:?}"
        );
        for n in 1..=40 {
            p.call::<(i64,), ()>("show", (n,)).expect("show");
            p.data_mut().later.clear();
            p.data_mut().hear.truncate(1);
        }
        assert!(p.held() < 12, "{e:?}: held {}", p.held());
        assert_eq!(
            p.run(&hear[0], ("z".to_owned(),)).expect("hear"),
            "z 10 a,b",
            "{e:?}"
        );
    }
}

#[derive(Default)]
struct Pending {
    tickets: Vec<(Ticket, i64)>,
    now: bool,
}

fn load_host(e: Engine) -> Host<Pending> {
    let mut h = Host::<Pending>::new(e);
    h.func_async(
        "loadNum",
        |cx: &mut Cx<'_, Pending>, k: i64| -> Result<Answer<i64>, Error> {
            if cx.data().now {
                return Ok(Answer::Now(k * 2));
            }
            let t = cx.defer();
            cx.data_mut().tickets.push((t, k));
            Ok(Answer::Later(t))
        },
    );
    h
}

#[test]
fn async_exports_wait_for_the_host() {
    let out = build(
        r#"
declare function loadNum(k: i64): Promise<i64>;
export async function total(n: i64): Promise<i64> {
  let sum = 0;
  const parts: string[] = [];
  for (let i = 0; i < n; i++) {
    const v = await loadNum(i);
    sum += v;
    parts.push(`${v}`);
  }
  return sum + parts.length;
}
export function plain(n: i64): i64 { return n + 1; }
"#,
    );
    for e in Engine::ALL {
        let mut p = load_host(*e)
            .instantiate(&out, Pending::default())
            .expect("instantiate");
        let mut run = p.call_async::<(i64,), i64>("total", (4,)).expect("start");
        let mut answered = 0;
        loop {
            match run {
                Run::Done(v) => {
                    assert_eq!(v, 3 * (1 + 2 + 3) + 4, "{e:?}");
                    break;
                }
                Run::Waiting(task) => {
                    assert_eq!(task.waits()[0].import(), "loadNum", "{e:?}");
                    let (t, k) = p.data_mut().tickets.pop().expect("a ticket");
                    assert_eq!(t, task.waits()[0].ticket(), "{e:?}");
                    assert_eq!(
                        p.call::<(i64,), i64>("plain", (k,)).expect("between"),
                        k + 1,
                        "{e:?}"
                    );
                    answered += 1;
                    run = p
                        .complete(task.waits()[0].ticket(), task, k * 3)
                        .expect("complete");
                }
            }
        }
        assert_eq!(answered, 4, "{e:?}");
        p.data_mut().now = true;
        let v = p
            .call_async::<(i64,), i64>("total", (4,))
            .expect("start")
            .done();
        assert_eq!(v, Some(12 + 4), "{e:?}");
    }
}

#[derive(Default)]
struct AsyncKeeper {
    inner: Pending,
    kept: Vec<Kept<(), Async<i64>>>,
}

#[test]
fn kept_async_functions_run_later() {
    let out = build(
        r#"
declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;
export function arm(k: i64): void {
  const base = k * 100;
  laterAsync(async () => {
    const a = await loadNum(k);
    const b = await loadNum(k + 1);
    return a + b + base;
  });
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<AsyncKeeper>::new(*e);
        h.func(
            "laterAsync",
            |cx: &mut Cx<'_, AsyncKeeper>, f: GuestFn<(), Async<i64>>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().kept.push(k);
                Ok(())
            },
        );
        h.func_async(
            "loadNum",
            |cx: &mut Cx<'_, AsyncKeeper>, k: i64| -> Result<Answer<i64>, Error> {
                let t = cx.defer();
                cx.data_mut().inner.tickets.push((t, k));
                Ok(Answer::Later(t))
            },
        );
        let mut p = h
            .instantiate(&out, AsyncKeeper::default())
            .expect("instantiate");
        p.call::<(i64,), ()>("arm", (1,)).expect("arm");
        p.call::<(i64,), ()>("arm", (5,)).expect("arm");
        let kept = p.data_mut().kept.clone();
        let mut run = p.start(&kept[1], ()).expect("start");
        loop {
            match run {
                Run::Done(v) => {
                    assert_eq!(v, 5 * 7 + 6 * 7 + 500, "{e:?}");
                    break;
                }
                Run::Waiting(task) => {
                    p.compact().expect("compact while waiting");
                    let (_, k) = p.data_mut().inner.tickets.pop().expect("ticket");
                    run = p
                        .complete(task.waits()[0].ticket(), task, k * 7)
                        .expect("complete");
                }
            }
        }
    }
}

struct Counter {
    n: i64,
}

impl Resource for Counter {
    fn name() -> String {
        "Counter".to_owned()
    }
}

#[test]
fn resources_live_in_the_host() {
    let out = build(
        r#"
declare class Counter {
  bump(by: i64): i64;
}
declare function counter(start: i64): Counter;
export function f(n: i64): i64 {
  const c = counter(n);
  c.bump(1);
  const v = c.bump(2);
  drop(c);
  return v;
}
export function keep(n: i64): Counter { return counter(n); }
export function use(c: Counter): i64 { return c.bump(10); }
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "counter",
            |cx: &mut Cx<'_, ()>, n: i64| -> Result<Res<Counter>, Error> {
                cx.new_res(Counter { n })
            },
        );
        h.func(
            "[method]Counter.bump",
            |cx: &mut Cx<'_, ()>, c: Res<Counter>, by: i64| -> Result<i64, Error> {
                let c = cx.res(c)?;
                c.n += by;
                Ok(c.n)
            },
        );
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        assert_eq!(p.call::<(i64,), i64>("f", (10,)).expect("f"), 13, "{e:?}");
        assert_eq!(p.resources(), 0, "{e:?}: dropped");
        let c = p.call::<(i64,), Res<Counter>>("keep", (1,)).expect("keep");
        assert_eq!(
            p.call::<(Res<Counter>,), i64>("use", (c,)).expect("use"),
            11,
            "{e:?}"
        );
        assert_eq!(p.res(c).expect("res").n, 11, "{e:?}");
        assert_eq!(p.resources(), 1, "{e:?}");
    }
}

#[test]
fn namespaces_and_small_numbers() {
    let out = build(
        r#"
declare namespace calc {
  function scale(k: i64): i64;
  function load(k: i64): Promise<i64>;
}
declare namespace app {
  function scale(k: i64): i64;
}
declare function scale(k: i64): i64;
declare function half(v: f32): f32;
declare function wrap(n: u32): u32;
declare function neg(n: i32): i32;
export function f(k: i64): i64 {
  return calc.scale(k) + app.scale(k) * 10 + scale(k) * 100;
}
export function g(x: f64, n: i64): f64 {
  return toF64(half(toF32(x))) + toF64(toI64(wrap(toU32(n))) + toI64(neg(toI32(n))));
}
export async function h(k: i64): Promise<i64> {
  const v = await calc.load(k);
  return v + app.scale(1);
}
"#,
    );
    for e in Engine::ALL {
        let mut host = Host::<Vec<Ticket>>::new(*e);
        host.func(
            "calc.scale",
            |_: &mut Cx<'_, Vec<Ticket>>, k: i64| -> Result<i64, Error> { Ok(k + 1) },
        )
        .func(
            "app.scale",
            |_: &mut Cx<'_, Vec<Ticket>>, k: i64| -> Result<i64, Error> { Ok(k + 2) },
        )
        .func(
            "scale",
            |_: &mut Cx<'_, Vec<Ticket>>, k: i64| -> Result<i64, Error> { Ok(k + 3) },
        )
        .func(
            "half",
            |_: &mut Cx<'_, Vec<Ticket>>, v: f32| -> Result<f32, Error> { Ok(v / 2.0) },
        )
        .func(
            "wrap",
            |_: &mut Cx<'_, Vec<Ticket>>, n: u32| -> Result<u32, Error> { Ok(n.wrapping_add(1)) },
        )
        .func(
            "neg",
            |_: &mut Cx<'_, Vec<Ticket>>, n: i32| -> Result<i32, Error> { Ok(-n) },
        )
        .func_async(
            "calc.load",
            |cx: &mut Cx<'_, Vec<Ticket>>, _: i64| -> Result<Answer<i64>, Error> {
                let t = cx.defer();
                cx.data_mut().push(t);
                Ok(Answer::Later(t))
            },
        );
        let mut p = host.instantiate(&out, Vec::new()).expect("instantiate");
        assert_eq!(
            p.call::<(i64,), i64>("f", (5,)).expect("f"),
            6 + 70 + 800,
            "{e:?}"
        );
        assert_eq!(
            p.call::<(f64, i64), f64>("g", (3.0, 4)).expect("g"),
            1.5 + 5.0 - 4.0,
            "{e:?}"
        );
        let Run::Waiting(task) = p.call_async::<(i64,), i64>("h", (9,)).expect("start") else {
            panic!("h should wait on {e:?}");
        };
        assert_eq!(task.waits()[0].import(), "calc.load", "{e:?}");
        let v = p
            .complete(task.waits()[0].ticket(), task, 40i64)
            .expect("complete")
            .done();
        assert_eq!(v, Some(43), "{e:?}");
    }
}

#[test]
fn a_namespaced_function_is_named_with_its_namespace() {
    let out = build(
        r#"
declare namespace calc { function scale(k: i64): i64; }
export function f(k: i64): i64 { return calc.scale(k); }
"#,
    );
    for e in Engine::ALL {
        let mut host = Host::<()>::new(*e);
        host.func(
            "scale",
            |_: &mut Cx<'_, ()>, k: i64| -> Result<i64, Error> { Ok(k) },
        );
        match host.instantiate(&out, ()) {
            Err(Error::Link(m)) => assert!(m.contains("`calc.scale`"), "{m} on {e:?}"),
            Err(other) => panic!("{other} on {e:?}"),
            Ok(_) => panic!("linked `calc.scale` to `scale` on {e:?}"),
        }
    }
}

#[test]
fn running_or_starting_a_kept_function_uses_its_compacted_address() {
    let out = build(
        r#"
declare function keepSync(f: (s: string) => string): void;
declare function keepAsync(f: (s: string) => Promise<string>): void;
declare function load(s: string): Promise<string>;
export function armSync(tag: string): void {
  const saved = `sync:${tag}`;
  keepSync((s) => `${saved}:${s}`);
}
export function armAsync(tag: string): void {
  const saved = `async:${tag}`;
  keepAsync(async (s) => {
    const got = await load(`${saved}:${s}`);
    return `${saved}:${got}`;
  });
}
"#,
    );
    #[derive(Default)]
    struct St {
        syncs: Vec<Kept<(String,), String>>,
        asyncs: Vec<Kept<(String,), Async<String>>>,
        tickets: Vec<Ticket>,
    }
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "keepSync",
            |cx: &mut Cx<'_, St>, f: GuestFn<(String,), String>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().syncs.push(k);
                Ok(())
            },
        )
        .func(
            "keepAsync",
            |cx: &mut Cx<'_, St>, f: GuestFn<(String,), Async<String>>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().asyncs.push(k);
                Ok(())
            },
        )
        .func_async(
            "load",
            |cx: &mut Cx<'_, St>, _: String| -> Result<Answer<String>, Error> {
                let t = cx.defer();
                cx.data_mut().tickets.push(t);
                Ok(Answer::Later(t))
            },
        );
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        for i in 0..8 {
            p.call::<(String,), ()>("armSync", (format!("drop-{i}-{}", "x".repeat(64)),))
                .expect("armSync");
        }
        p.call::<(String,), ()>("armSync", ("live".to_owned(),))
            .expect("armSync live");
        let live_sync = p.data_mut().syncs.pop().expect("live sync");
        p.data_mut().syncs.clear();
        let got = p
            .run(&live_sync, ("a".repeat(20_000),))
            .unwrap_or_else(|err| panic!("{e:?}: run after auto-compact: {err}"));
        assert_eq!(got, format!("sync:live:{}", "a".repeat(20_000)), "{e:?}");

        for i in 0..8 {
            p.call::<(String,), ()>("armAsync", (format!("drop-{i}-{}", "y".repeat(64)),))
                .expect("armAsync");
        }
        p.call::<(String,), ()>("armAsync", ("live".to_owned(),))
            .expect("armAsync live");
        let live_async = p.data_mut().asyncs.pop().expect("live async");
        p.data_mut().asyncs.clear();
        let Run::Waiting(task) = p
            .start(&live_async, ("b".repeat(20_000),))
            .unwrap_or_else(|err| panic!("{e:?}: start after auto-compact: {err}"))
        else {
            panic!("{e:?}: async kept did not wait");
        };
        let done = p
            .complete(task.waits()[0].ticket(), task, "ok".to_owned())
            .expect("complete")
            .done();
        assert_eq!(done.as_deref(), Some("async:live:ok"), "{e:?}");
    }
}

#[test]
fn a_guest_fn_from_an_earlier_call_is_refused() {
    let out = build(
        r#"
declare function stash(f: () => i64): void;
declare function runStashed(f: () => i64): i64;
declare function keepStashed(f: () => i64): void;
export function first(): void {
  stash(() => 11);
}
export function second(): i64 {
  return runStashed(() => 99);
}
export function third(): void {
  keepStashed(() => 7);
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<Option<GuestFn<(), i64>>>::new(*e);
        h.func(
            "stash",
            |cx: &mut Cx<'_, Option<GuestFn<(), i64>>>, f: GuestFn<(), i64>| -> Result<(), Error> {
                *cx.data_mut() = Some(f);
                Ok(())
            },
        )
        .func(
            "runStashed",
            |cx: &mut Cx<'_, Option<GuestFn<(), i64>>>,
             _: GuestFn<(), i64>|
             -> Result<i64, Error> {
                let old = cx.data().clone().expect("stashed");
                cx.call(&old, ())
            },
        )
        .func(
            "keepStashed",
            |cx: &mut Cx<'_, Option<GuestFn<(), i64>>>, _: GuestFn<(), i64>| -> Result<(), Error> {
                let old = cx.data().clone().expect("stashed");
                cx.keep(&old).map(drop)
            },
        );
        let mut p = h.instantiate(&out, None).expect("instantiate");
        p.call::<(), ()>("first", ()).expect("first");
        for (name, err) in [
            ("second", p.call::<(), i64>("second", ()).map(drop)),
            ("third", p.call::<(), ()>("third", ())),
        ] {
            let err = err.expect_err(name);
            assert!(
                matches!(err, Error::Type(ref m) if m.contains("earlier call")),
                "{e:?} {name}: {err}"
            );
        }
    }
}
