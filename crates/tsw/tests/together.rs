const HEAD: &str = "declare function load(n: i64): Promise<i64>;
declare function save(n: i64): Promise<void>;
declare function plain(n: i64): i64;
async function own(n: i64): Promise<i64> { return await load(n); }
";

fn refused(body: &str) -> (String, String) {
    let src =
        format!("{HEAD}export async function f(n: i64, ns: i64[]): Promise<i64> {{ {body} }}");
    let e = tsw::compile(&src).err().expect("the program is refused");
    (e.rule.unwrap_or("-").to_owned(), e.msg)
}

fn accepted(body: &str) {
    let src =
        format!("{HEAD}export async function f(n: i64, ns: i64[]): Promise<i64> {{ {body} }}");
    if let Err(e) = tsw::compile(&src) {
        panic!("{body}: {e}");
    }
}

#[test]
fn what_is_no_call_is_refused() {
    let all = [
        (
            "const xs = await Promise.all([load(1), plain(2)]); return 1;",
            "is not async",
        ),
        (
            "const xs = await Promise.all([load(1), 2]); return 1;",
            "takes calls of async",
        ),
        (
            "const xs = await Promise.all(ns); return 1;",
            "no list holds a promise",
        ),
        (
            "const xs = await Promise.all([...ns.map(own)]); return 1;",
            "a spread holds no calls",
        ),
        (
            "const xs = await Promise.all([load(1), , load(2)]); return 1;",
            "a call in each place",
        ),
        (
            "const xs = await Promise.all([load(1), await load(2)]); return 1;",
            "leave out `await`",
        ),
        (
            "const xs = await Promise.all([load(await load(2))]); return 1;",
            "hold up the calls after it",
        ),
        (
            "const xs = await Promise.all(ns.map((x) => x + 1)); return 1;",
            "begins no call",
        ),
        (
            "const xs = await Promise.all(ns.map((x) => { return load(x); })); return 1;",
            "begins no call",
        ),
        (
            "const xs = await Promise.all(ns.slice(1)); return 1;",
            "a call gives no list of promises",
        ),
        (
            "const xs = await Promise.all(); return 1;",
            "takes one list",
        ),
        (
            "const xs = await Promise.all<i64>([load(1)]); return 1;",
            "no type arguments",
        ),
        (
            "await Promise.allSettled([load(1)]); return 1;",
            "no `Promise.allSettled`",
        ),
        (
            "await Promise.race([load(1)]); return 1;",
            "no `Promise.race`",
        ),
        (
            "await Promise.resolve(1); return 1;",
            "no `Promise.resolve`",
        ),
        (
            "const xs = await Promise.all([load(1), save(2)]); return 1;",
            "leave its place empty",
        ),
        (
            "const [a, b] = await Promise.all([load(1), save(2)]); return a;",
            "leave its place empty",
        ),
    ];
    for (body, part) in all {
        let (rule, msg) = refused(body);
        assert_eq!(rule, "promise-all", "{body}: {msg}");
        assert!(msg.contains(part), "{body}: {msg}");
    }
}

#[test]
fn calls_that_nobody_waits_for_are_refused() {
    let all = [
        ("Promise.all([load(1)]); return 1;", "no-floating-promise"),
        (
            "const p = Promise.all([load(1)]); return 1;",
            "no-stored-promise",
        ),
        (
            "const xs = ns.map(async (x) => await load(x)); return 1;",
            "no-async-callback",
        ),
        ("const xs = ns.map(own); return 1;", "no-async-callback"),
        (
            "const xs = ns.map((x) => load(x)); return 1;",
            "await-in-async",
        ),
    ];
    for (body, rule) in all {
        let (got, msg) = refused(body);
        assert_eq!(got, rule, "{body}: {msg}");
        assert!(
            rule.starts_with("no-") && !rule.ends_with("callback") || msg.contains("Promise.all"),
            "{body}: {msg}"
        );
    }
}

#[test]
fn a_place_without_a_value_stays_empty() {
    for body in [
        "await Promise.all([load(1), save(2)]); return 1;",
        "const [a] = await Promise.all([load(1), save(2)]); return a;",
        "const [a, , b] = await Promise.all([load(1), save(2), own(3)]); return a + b;",
        "const [, a] = await Promise.all([Promise.all(ns.map((x) => save(x))), load(1)]); return a;",
        "await Promise.all(ns.map(save)); return 1;",
    ] {
        accepted(body);
    }
}

#[test]
fn the_first_fix_takes_the_await_out() {
    let src = format!(
        "{HEAD}export async function f(): Promise<void> {{ await Promise.all([own(1), await own(2)]); }}"
    );
    let e = tsw::compile(&src).err().expect("refused");
    let text = e.fix.expect("a fix").apply(&src).expect("applies");
    assert!(text.contains("[own(1), own(2)]"), "{text}");
    tsw::compile(&text).expect("the fixed program compiles");
}

#[test]
fn a_name_of_the_program_hides_it() {
    let src = "class Promise { static all(n: i64): i64 { return n; } }
export function f(n: i64): i64 { return Promise.all(n); }";
    if let Err(e) = tsw::compile(src) {
        assert_ne!(e.rule, Some("promise-all"), "{e}");
    }
}

#[test]
fn a_module_without_it_carries_nothing_of_it() {
    let one = format!(
        "{HEAD}export async function f(n: i64): Promise<i64> {{ return (await own(n)) + (await own(1)); }}"
    );
    let all = format!(
        "{HEAD}export async function f(n: i64): Promise<i64> {{ const [a, b] = await Promise.all([own(n), own(1)]); return a + b; }}"
    );
    let size = |src: &str| {
        let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
        (tsw::strip_sites(&out.wasm).len(), out.wasm)
    };
    let holds = |wasm: &[u8]| {
        let name = tsw::ANSWER_GLOBAL.as_bytes();
        wasm.windows(name.len()).any(|w| w == name)
    };
    let ((small, one), (big, all)) = (size(&one), size(&all));
    assert!(!holds(&one) && holds(&all));
    assert!(big > small && big < small + 6000, "{small} {big}");
}
