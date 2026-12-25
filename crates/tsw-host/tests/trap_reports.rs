use tsw::TrapKind;
use tsw_host::{Cx, DEFAULT_NESTED, Engine, Error, GuestFn, Host, Stop};
use wasmparser::{Operator, Parser, Payload};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn kind(e: &Error) -> Option<TrapKind> {
    e.trap().and_then(|t| t.site.as_ref().map(|s| s.kind))
}

fn line(e: &Error) -> Option<usize> {
    e.trap().and_then(|t| t.site.as_ref().map(|s| s.line))
}

const CALLBACKS: &str = r#"
export function inMap(a: i64): i64 {
  const xs: i64[] = [1, 2];
  const ys = xs.map((x) => x * a);
  return ys[0] ?? 0;
}
export function inForEach(a: i64): i64 {
  const xs: i64[] = [1, 2];
  let s = 0;
  xs.forEach((x) => {
    s = s + x * a;
  });
  return s;
}
export function inSort(a: i64): i64 {
  const xs: i64[] = [3, 1, 2];
  xs.sort((p, q) => p * a - q);
  return xs[0] ?? 0;
}
export function inFilter(a: i64): i64 {
  const xs: i64[] = [1, 2];
  return xs.filter((x) => x * a > 0).length;
}
export function inSome(a: i64): i64 {
  const xs: i64[] = [1, 2];
  return xs.some((x) => {
    assert(a > 0);
    return x > 5;
  })
    ? 1
    : 0;
}
export function inEvery(a: i64): i64 {
  const xs: i64[] = [1, 2];
  return xs.every((x) => x << a > 0) ? 1 : 0;
}
export function loopInForEach(a: i64): i64 {
  const xs: i64[] = [1, 2];
  let s = 0;
  xs.forEach((x) => {
    for (let i = 0; i < a; i++) {
      s = s + i;
    }
  });
  return s;
}
"#;

#[test]
fn a_trap_inside_a_callback_keeps_its_kind_and_place() {
    let out = build(CALLBACKS);
    let cases = [
        ("inMap", i64::MAX, TrapKind::Overflow, 4),
        ("inForEach", i64::MAX, TrapKind::Overflow, 11),
        ("inSort", i64::MAX, TrapKind::Overflow, 17),
        ("inFilter", i64::MAX, TrapKind::Overflow, 22),
        ("inSome", 0, TrapKind::Assert, 27),
        ("inEvery", 70, TrapKind::Shift, 35),
        ("loopInForEach", 100, TrapKind::Budget, 41),
    ];
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        for (f, a, want, at) in cases {
            p.set_budget(Some(50));
            let err = p.call::<(i64,), i64>(f, (a,)).expect_err(f);
            assert_eq!(kind(&err), Some(want), "{e:?} {f}: {err}");
            assert_eq!(line(&err), Some(at), "{e:?} {f}: {err}");
        }
    }
}

fn exported_global(wasm: &[u8], name: &str) -> Option<u32> {
    for p in Parser::new(0).parse_all(wasm) {
        if let Ok(Payload::ExportSection(r)) = p {
            for ex in r.into_iter().flatten() {
                if ex.name == name && ex.kind == wasmparser::ExternalKind::Global {
                    return Some(ex.index);
                }
            }
        }
    }
    None
}

fn global_sets(wasm: &[u8], g: u32) -> usize {
    let mut n = 0;
    for p in Parser::new(0).parse_all(wasm) {
        if let Ok(Payload::CodeSectionEntry(body)) = p {
            let mut r = body.get_operators_reader().expect("operators");
            while !r.eof() {
                if let Ok(Operator::GlobalSet { global_index }) = r.read()
                    && global_index == g
                {
                    n += 1;
                }
            }
        }
    }
    n
}

fn depth_sets(body: &str) -> usize {
    let src = format!(
        "function g(x: i64): i64 {{\n  return x + 1;\n}}\nexport function f(): i64 {{\n  const xs: i64[] = [1];\n  {body}\n}}\n"
    );
    let out = tsw::compile_with(
        &src,
        &tsw::Options {
            call_stack: true,
            ..tsw::Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("compile: {e:?}"));
    let d = exported_global(&out.wasm, tsw::DEPTH_GLOBAL).expect("__depth");
    global_sets(&out.wasm, d)
}

#[test]
fn a_call_inside_a_callback_is_counted_on_the_call_stack_once() {
    let for_of = depth_sets("let s = 0;\n  for (const x of xs) {\n    s = g(x);\n  }\n  return s;")
        - depth_sets("return 0;");
    let map = depth_sets("return xs.map((x) => g(x))[0] ?? 0;")
        - depth_sets("return xs.map((x) => x + 1)[0] ?? 0;");
    let nested = depth_sets("return xs.map((x) => xs.map((y) => g(y))[0] ?? 0)[0] ?? 0;")
        - depth_sets("return xs.map((x) => xs.map((y) => y + 1)[0] ?? 0)[0] ?? 0;");
    assert_eq!(for_of, 2, "for-of");
    assert_eq!(map, 2, "map");
    assert_eq!(nested, 2, "map inside map");
}

const NESTED: &str = r#"
export function nested(xs: i64[]): i64 {
  let s = 0;
  xs.forEach((a) => {
    xs.forEach((b) => {
      xs.forEach((c) => {
        s = s + 1;
      });
    });
  });
  return s;
}
export function sorted(xs: i64[]): i64 {
  const ys = xs.toSorted((a, b) => b - a);
  return ys[0] ?? 0;
}
export function summed(xs: i64[]): i64 {
  return xs.reduce((s, x) => s + x, 0);
}
"#;

#[test]
fn array_callbacks_spend_the_budget() {
    let out = build(NESTED);
    let xs: Vec<i64> = (0..200).collect();
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        for f in ["nested", "sorted", "summed"] {
            p.set_budget(Some(5));
            let err = p.call::<(Vec<i64>,), i64>(f, (xs.clone(),)).expect_err(f);
            assert_eq!(kind(&err), Some(TrapKind::Budget), "{e:?} {f}: {err}");
        }
        p.set_budget(Some(10));
        let got: i64 = p
            .call("summed", ((0..10).collect::<Vec<i64>>(),))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(got, 45, "{e:?}");
        assert_eq!(
            p.budget_left().unwrap_or_else(|err| panic!("{e:?}: {err}")),
            Some(0),
            "{e:?}"
        );
        p.set_budget(None);
        let all: i64 = p
            .call("nested", (xs.clone(),))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(all, 8_000_000, "{e:?}");
    }
}

const REENTER: &str = r#"
declare function applyNow(f: () => i64): i64;
function f(): i64 {
  return applyNow(() => f());
}
export function run(): i64 {
  return f();
}
"#;

fn reenter(e: Engine, budget: Option<u64>) -> (Result<i64, Error>, u32) {
    reenter_to(e, budget, None)
}

fn reenter_to(e: Engine, budget: Option<u64>, nested: Option<u32>) -> (Result<i64, Error>, u32) {
    let out = build(REENTER);
    let mut h = Host::<u32>::new(e);
    if let Some(levels) = nested {
        h.max_nested(levels);
    }
    h.func(
        "applyNow",
        |cx: &mut Cx<'_, u32>, g: GuestFn<(), i64>| -> Result<i64, Error> {
            *cx.data_mut() += 1;
            cx.call(&g, ())
        },
    );
    let mut p = h
        .instantiate(&out, 0)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"));
    p.set_budget(budget);
    let r = p.call::<(), i64>("run", ());
    let n = *p.data();
    (r, n)
}

#[test]
fn calling_back_through_the_host_spends_the_budget() {
    for e in Engine::ALL {
        let (r, n) = reenter(*e, Some(5));
        let err = r.expect_err("budget");
        assert_eq!(kind(&err), Some(TrapKind::Budget), "{e:?}: {err}");
        assert!(n <= 6, "{e:?}: {n} host entries");
    }
}

#[test]
fn calling_back_through_the_host_without_end_is_an_error() {
    for e in Engine::ALL {
        let (r, n) = reenter(*e, None);
        let err = r.expect_err("nesting");
        assert_eq!(
            err.trap().map(|t| t.stop),
            Some(Stop::Nested),
            "{e:?}: {err}"
        );
        assert!(
            err.to_string()
                .contains(&format!("more than {DEFAULT_NESTED} levels deep")),
            "{e:?}: {err}"
        );
        assert_eq!(n, DEFAULT_NESTED + 1, "{e:?}: {n} host entries");
    }
}

fn nests_to(levels: u32) -> Vec<(Engine, Stop, String, u32)> {
    Engine::ALL
        .iter()
        .map(|e| {
            let e = *e;
            std::thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn(move || {
                    let (r, n) = reenter_to(e, None, Some(levels));
                    let err = r.expect_err("nesting");
                    let stop = err.trap().map(|t| t.stop);
                    (
                        e,
                        stop.unwrap_or_else(|| panic!("{e:?}: {err}")),
                        err.to_string(),
                        n,
                    )
                })
                .unwrap_or_else(|err| panic!("{e:?}: {err}"))
                .join()
                .unwrap_or_else(|_| panic!("{e:?}: the thread panicked"))
        })
        .collect()
}

#[test]
fn a_host_can_call_back_deeper_than_the_default() {
    for (e, stop, msg, n) in nests_to(64) {
        assert_eq!(stop, Stop::Nested, "{e:?}: {msg}");
        assert!(msg.contains("more than 64 levels deep"), "{e:?}: {msg}");
        assert_eq!(n, 65, "{e:?}: {n} host entries");
    }
}

#[test]
fn a_host_can_stop_callbacks_sooner_than_the_default() {
    for (e, stop, msg, n) in nests_to(3) {
        assert_eq!(stop, Stop::Nested, "{e:?}: {msg}");
        assert!(msg.contains("more than 3 levels deep"), "{e:?}: {msg}");
        assert_eq!(n, 4, "{e:?}: {n} host entries");
    }
}

#[test]
fn a_host_with_no_nesting_refuses_every_callback() {
    for (e, stop, msg, n) in nests_to(0) {
        assert_eq!(stop, Stop::Nested, "{e:?}: {msg}");
        assert_eq!(n, 1, "{e:?}: {n} host entries");
    }
}

#[test]
fn calling_back_to_the_limit_fits_a_small_thread() {
    for e in Engine::ALL {
        let e = *e;
        let got = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(move || {
                let out = build(REENTER);
                let mut h = Host::<u32>::new(e);
                h.func(
                    "applyNow",
                    |cx: &mut Cx<'_, u32>, g: GuestFn<(), i64>| -> Result<i64, Error> {
                        *cx.data_mut() += 1;
                        if *cx.data() > DEFAULT_NESTED {
                            return Ok(i64::from(*cx.data()));
                        }
                        cx.call(&g, ())
                    },
                );
                let mut p = h
                    .instantiate(&out, 0)
                    .unwrap_or_else(|err| panic!("{e:?}: {err}"));
                p.call::<(), i64>("run", ())
                    .unwrap_or_else(|err| panic!("{e:?}: {err}"))
            })
            .unwrap_or_else(|err| panic!("{e:?}: {err}"))
            .join()
            .unwrap_or_else(|_| panic!("{e:?}: the thread panicked"));
        assert_eq!(got, i64::from(DEFAULT_NESTED + 1), "{e:?}");
    }
}

const SITES: &str = r#"
declare function id(x: i64): i64;
export function mul(a: i64, b: i64): i64 {
  return a * b;
}
export function mulAfterCall(a: i64, b: i64): i64 {
  const c = id(a);
  return c * b;
}
export function div(a: i64, b: i64): i64 {
  return idiv(a, b);
}
export function boom(a: i64): i64 {
  assert(a > 0);
  return a;
}
export function take(s: string): i64 {
  return s.length;
}
"#;

#[test]
fn every_stop_names_its_own_place() {
    let out = build(SITES);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.max_memory(2 << 20);
        h.func("id", |_: &mut Cx<'_, ()>, x: i64| -> Result<i64, Error> {
            Ok(x)
        });
        let mut p = h
            .instantiate(&out, ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let calls: [(&str, (i64, i64), TrapKind, usize); 5] = [
            ("mul", (-1, i64::MIN), TrapKind::Overflow, 4),
            ("mul", (i64::MIN, -1), TrapKind::Overflow, 4),
            ("mulAfterCall", (-1, i64::MIN), TrapKind::Overflow, 8),
            ("div", (i64::MIN, -1), TrapKind::Overflow, 11),
            ("div", (1, 0), TrapKind::Divide, 11),
        ];
        for (f, a, want, at) in calls {
            let b = p.call::<(i64,), i64>("boom", (0,)).expect_err("boom");
            assert_eq!(kind(&b), Some(TrapKind::Assert), "{e:?}");
            let err = p.call::<(i64, i64), i64>(f, a).expect_err(f);
            assert_eq!(kind(&err), Some(want), "{e:?} {f}{a:?}: {err}");
            assert_eq!(line(&err), Some(at), "{e:?} {f}{a:?}: {err}");
        }
        let _ = p.call::<(i64,), i64>("boom", (0,));
        let oom = p
            .call::<(String,), i64>("take", ("x".repeat(4 << 20),))
            .expect_err("out of memory");
        assert_ne!(kind(&oom), Some(TrapKind::Assert), "{e:?}: {oom}");
    }
}

fn overlong_first_section(wasm: &[u8]) -> Vec<u8> {
    let mut r = wasmparser::BinaryReader::new(&wasm[8..], 8);
    let id = r.read_u8().expect("id");
    let size = r.read_var_u32().expect("size");
    let body = usize::try_from(r.original_position()).unwrap_or(wasm.len());
    let mut out = wasm[..8].to_vec();
    out.push(id);
    let mut v = size;
    for k in 0..5 {
        let mut b = u8::try_from(v & 0x7f).unwrap_or(0);
        v >>= 7;
        if k < 4 {
            b |= 0x80;
        }
        out.push(b);
    }
    out.extend_from_slice(&wasm[body..]);
    out
}

#[test]
fn stripping_sites_keeps_a_module_with_long_section_sizes_valid() {
    let out = build("export function f(a: i64): i64 { return a + 1; }");
    let long = overlong_first_section(&out.wasm);
    assert!(wasmparser::validate(&long).is_ok(), "the input is valid");
    let stripped = tsw::strip_sites(&long);
    assert!(
        wasmparser::validate(&stripped).is_ok(),
        "stripped output is valid"
    );
    assert_eq!(stripped, tsw::strip_sites(&out.wasm));
}

const HOST_FAILS: &str = r#"
declare function save(n: i64): i64;
declare function tryThenSave(f: (n: i64) => i64): i64;
function half(n: i64): i64 {
  assert(n % 2 === 0);
  return save(idiv(n, 2));
}
export function outer(n: i64): i64 {
  const a = 1;
  return tryThenSave((k) => half(k)) + a;
}
export function inner(n: i64): i64 {
  return half(n) + 1;
}
"#;

#[test]
fn a_failed_host_function_names_the_call_in_the_source() {
    let out = tsw::compile_with(
        HOST_FAILS,
        &tsw::Options {
            call_stack: true,
            ..tsw::Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("compile: {e:?}"));
    for e in Engine::ALL {
        let mut h = Host::<i64>::new(*e);
        h.func(
            "save",
            |_: &mut Cx<'_, i64>, n: i64| -> Result<i64, Error> {
                if n > 10 {
                    return Err(Error::host("too large"));
                }
                Ok(n)
            },
        );
        h.func(
            "tryThenSave",
            |cx: &mut Cx<'_, i64>, f: GuestFn<(i64,), i64>| -> Result<i64, Error> {
                let k = *cx.data();
                match cx.call(&f, (k,)) {
                    Err(e @ Error::Host(_)) => Err(e),
                    Err(_) => Err(Error::host("not even")),
                    Ok(_) => Err(Error::host("not saved")),
                }
            },
        );
        let mut p = h.instantiate(&out, 0).expect("instantiate");
        let fails = |p: &mut tsw_host::Program<i64>, k: i64, f: &str| {
            *p.data_mut() = k;
            match p.call::<(i64,), i64>(f, (k,)) {
                Err(Error::Host(h)) => (
                    h.error.to_string(),
                    h.site.map(|s| s.line),
                    h.stack.iter().map(|s| s.line).collect::<Vec<_>>(),
                ),
                r => panic!("{e:?}: {r:?}"),
            }
        };
        let seen =
            |m: &str, line: usize, stack: &[usize]| (m.to_owned(), Some(line), stack.to_vec());
        assert_eq!(
            fails(&mut p, 40, "inner"),
            seen("too large", 6, &[6, 13]),
            "{e:?}"
        );
        assert_eq!(
            fails(&mut p, 40, "outer"),
            seen("too large", 6, &[6, 10, 10]),
            "{e:?}"
        );
        assert_eq!(
            fails(&mut p, 4, "outer"),
            seen("not saved", 10, &[10]),
            "{e:?}"
        );
        assert_eq!(
            fails(&mut p, 3, "outer"),
            seen("not even", 10, &[10]),
            "{e:?}"
        );
    }
}
