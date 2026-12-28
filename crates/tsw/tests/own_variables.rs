use std::time::{Duration, Instant};

const HOST: &str = "type Next = () => i64;
type Row = { next: Next };
declare function later(f: Next): void;
declare function laterRow(r: Row): void;
declare namespace app { function onOpen(f: Next): void; }
declare class Shop { onSold(f: Next): void; }
declare function shop(): Shop;
function each(xs: i64[], f: (x: i64) => void): void { for (const x of xs) f(x); }
function give(f: Next): void { later(f); }
function wrap(f: Next): void { later(() => f() + 1); }
";

fn told(body: &str) -> Vec<String> {
    let src = format!("{HOST}export function run(n: i64): i64 {{ let c = n;\n{body}\nreturn c; }}");
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    let line = |e: &tsw::CompileError| e.line - HOST.lines().count() - 1;
    e.all()
        .map(|e| format!("{}:{} {}", line(e), e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn marked(body: &str) -> bool {
    let src = format!("{HOST}export function run(n: i64): i64 {{ let c = n;\n{body}\nreturn c; }}");
    let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{body}: {e:?}"));
    out.sites.iter().any(|s| s.kind == tsw::TrapKind::Changes)
}

#[test]
fn one_that_the_host_gets_is_refused_where_it_is_seen() {
    for (body, want) in [
        ("later(() => { c += 1; return 1; });", "1:15 capture-const"),
        ("later(() => c);\nc += 1;", "1:13 capture-const"),
        ("laterRow({ next: () => c++ });", "1:24 capture-const"),
        ("app.onOpen(() => c++);", "1:18 capture-const"),
        ("shop().onSold(() => c++);", "1:21 capture-const"),
        ("give(() => c++);", "1:12 capture-const"),
        ("wrap(() => c++);", "1:12 capture-const"),
        (
            "const f = (): i64 => c++;\nlater(f);",
            "2:7 local-function-stays",
        ),
        (
            "function f(): i64 { return c++; }\nlater(() => f());",
            "2:13 local-function-stays",
        ),
        (
            "const f = (): i64 => c++;\neach([1, 2], (x) => { later(f); });",
            "2:29 local-function-stays",
        ),
    ] {
        assert_eq!(told(body)[0], want, "{body}");
    }
}

#[test]
fn a_change_to_a_list_that_the_host_would_hold_is_refused() {
    let list = "const xs: i64[] = [];
const add = (): i64 => { xs.push(n); return xs.length; };";
    for give in [
        "later(add);",
        "each([1, 2], (x) => { later(add); });",
        "wrap(add);",
        "give(add);",
        "laterRow({ next: add });",
    ] {
        let all = told(&format!("{list}\n{give}"));
        assert!(all[0].ends_with("no-change-captured"), "{give}: {all:?}");
    }
}

#[test]
fn one_that_stays_in_the_program_keeps_its_variables() {
    for body in [
        "const fs: Next[] = [() => c++];",
        "const r: Row = { next: () => c++ };",
        "const f = (): i64 => c++;\nconst fs = [f];",
        "const fs: Next[] = [];\nfor (let i = 0; i < 3; i++) fs.push(() => i++);",
        "const xs: i64[] = [];\nconst r: Row = { next: () => xs.push(n) };",
        "const m = new Map<string, Next>();\nm.set(\"a\", () => c++);",
    ] {
        assert!(marked(body), "{body}");
    }
}

#[test]
fn a_program_without_one_has_no_place_for_it() {
    for body in [
        "const fs: Next[] = [() => n];\nlater(fs[0]!);",
        "each([1, 2], (x) => { c += x; });",
        "const now = c;\nlater(() => now);\nc += 1;",
        "const f = (): i64 => c++;\nf();",
        "for (let i = 0; i < 3; i++) later(() => i);",
    ] {
        assert!(!marked(body), "{body}");
    }
}

#[test]
fn functions_that_change_inside_each_other_compile_in_time() {
    const DEEP: usize = 40;
    let one = |i: usize| {
        let next = i + 1;
        format!("() => {{ let v{next} = v{i}; v{i} += 1; v{next} += v{i}; return ")
    };
    let open: String = (0..DEEP).map(one).collect();
    let (ends, calls) = ("; }".repeat(DEEP), "()".repeat(DEEP));
    let src =
        format!("export function run(v0: i64): i64 {{ return ({open}v{DEEP}{ends}){calls}; }}");
    let from = Instant::now();
    tsw::compile(&src).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(from.elapsed() < Duration::from_secs(10), "too slow");
}
