use harness::Checker;

const PROGRAMS: &[(&str, &str)] = &[
    (
        "async arrow with two waits",
        "declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  laterAsync(async () => {
    const a = await loadNum(k);
    const b = await loadNum(a);
    return a + b;
  });
}",
    ),
    (
        "expression body",
        "declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  laterAsync(async () => await loadNum(k));
}",
    ),
    (
        "host argument and a loop of waits",
        "declare function laterAsyncWith(f: (n: i64) => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  const step = k % 5;
  laterAsyncWith(async (n: i64) => {
    let s = 0;
    let i = 0;
    while (i < n) {
      const v = await loadNum(i + step);
      s = s + v;
      i = i + 1;
    }
    return s;
  });
}",
    ),
    (
        "captured string and record",
        "declare function laterAsyncText(f: () => Promise<string>): void;
declare function loadNum(k: i64): Promise<i64>;

type Box = { name: string; n: i64 };

export function arm(name: string, k: i64): void {
  const b: Box = { name: name + \"!\", n: k % 100 };
  const parts = [\"a\", \"b\"];
  laterAsyncText(async () => {
    const v = await loadNum(b.n);
    const w = await loadNum(v);
    return `${b.name}:${parts.join(\"-\")}:${v}:${w}`;
  });
}",
    ),
    (
        "void callback that can trap",
        "declare function laterAsyncVoid(f: () => Promise<void>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  laterAsyncVoid(async () => {
    const v = await loadNum(k);
    assert(v % 3 !== 0);
  });
}",
    ),
    (
        "top-level async function",
        "declare function laterAsync(f: () => Promise<i64>): void;
declare function laterAsyncWith(f: (n: i64) => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

async function load(): Promise<i64> {
  const a = await loadNum(11);
  return a * 2;
}

async function loadN(n: i64): Promise<i64> {
  const v = await loadNum(n);
  return v - n;
}

export function arm(): void {
  laterAsync(load);
  laterAsyncWith(loadN);
}",
    ),
    (
        "several kept runs, sync and async",
        "declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  const xs = [k, k + 1, k + 2];
  for (const x of xs) {
    laterAsync(async () => {
      const v = await loadNum(x);
      return v + xs.length;
    });
    later(() => x * 2);
  }
}",
    ),
    (
        "wait on another app function",
        "declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

async function twice(k: i64): Promise<i64> {
  const a = await loadNum(k);
  const b = await loadNum(a);
  return a + b;
}

export function arm(k: i64): void {
  const label = `k${k}`;
  laterAsync(async () => {
    const t = await twice(k);
    return t + label.length;
  });
}",
    ),
];

#[test]
fn async_kept_functions_match_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in PROGRAMS {
        match c.check(src) {
            Ok(r) => assert!(r.calls > 0, "{name}: no calls"),
            Err(m) => panic!("{name}: {m}"),
        }
    }
}

#[test]
fn async_kept_functions_are_in_the_interface() {
    let out = tsw::compile(PROGRAMS[0].1).expect("compiles");
    let i = &out.interface;
    let ft = tsw::FuncType::new(vec![], Some(tsw::Wit::S64), true);
    let name = tsw::call_export_name(&ft);
    assert_eq!(name, "[call]() => Promise<i64>");
    let start = i.export(&name).expect("start export");
    assert_eq!(start.params, [tsw::Wit::Func(Box::new(ft))]);
    assert_eq!(start.result, None);
    let result = i.export(&format!("{name}$result")).expect("result export");
    assert_eq!(result.result, Some(tsw::Wit::S64));
    let host = i
        .import(&tsw::call_host_name(&tsw::FuncType::new(
            vec![],
            Some(tsw::Wit::S64),
            true,
        )))
        .expect("the import that calls a host function value");
    assert_eq!(host.result, None);
}

const HEAD: &str = "declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;
";

const ERRORS: &[(&str, &str, &str)] = &[
    (
        "async arrow to a function run to the end",
        "export function arm(k: i64): void {
  later(async () => {
    const n = await loadNum(k);
    return n;
  });
}
",
        "5:9: this function is async, but this place wants () => i64: drop `async` and `await`, or give the place a type returning `Promise` [async-matches-type]",
    ),
    (
        "plain arrow to a function the host starts",
        "export function arm(k: i64): void {
  laterAsync(() => k);
}
",
        "5:14: this place wants () => Promise<i64>: write `async` before the arrow [async-matches-type]",
    ),
    (
        "plain top-level function to a function the host starts",
        "function plain(): i64 {
  return 1;
}

export function arm(): void {
  laterAsync(plain);
}
",
        "9:14: `plain` is not async, but this place wants () => Promise<i64>: declare it `async function plain(...): Promise<...>`, or give `async () => plain(...)` here [async-matches-type]",
    ),
];

#[test]
fn async_mismatch_errors_name_their_rule() {
    for (name, body, want) in ERRORS {
        let src = format!("{HEAD}{body}");
        match tsw::compile(&src) {
            Ok(_) => panic!("{name}: compiled"),
            Err(e) => assert_eq!(&e.to_string(), want, "{name}"),
        }
    }
}

#[test]
fn a_plain_arrow_gets_async_added() {
    let src = format!("{HEAD}{}", ERRORS[1].1);
    let Err(e) = tsw::compile(&src) else {
        panic!("compiled");
    };
    let fixed = e.fix.expect("a fix").apply(&src).expect("the fix applies");
    assert!(fixed.contains("laterAsync(async () => k);"), "{fixed}");
    let mut c = Checker::new().expect("node and wasmtime start");
    if let Err(m) = c.check(&fixed) {
        panic!("{m}");
    }
}
