use tsw::{CompileError, compile};

const WEIGHTS: usize = include_bytes!("../src/order/weights.bin").len();

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn on(code: &str) -> String {
    format!("export function f(a: string, b: string): i64 {{ {code} }}")
}

fn size(code: &str) -> usize {
    let out = compile(&on(code)).unwrap_or_else(|e| panic!("{e}: {code}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn a_language_is_dropped_by_the_fix() {
    for more in [", \"ko\"", ", undefined", ", [\"ko\", \"en\"]"] {
        let src = on(&format!("return a.localeCompare(b{more});"));
        let e = first(&src);
        assert_eq!(e.rule, Some("one-text-order"), "{}: {src}", e.msg);
        let fix = e.fix.as_ref().expect("it has a fix");
        let fixed = fix.apply(&src).expect("the fix fits");
        assert_eq!(fixed, on("return a.localeCompare(b);"), "{src}");
        compile(&fixed).unwrap_or_else(|e| panic!("{e}: {fixed}"));
    }
}

#[test]
fn options_are_refused_without_a_fix_that_changes_the_order() {
    let src = on("return a.localeCompare(b, \"en\", { sensitivity: \"base\" });");
    let e = first(&src);
    assert_eq!(e.rule, Some("one-text-order"), "{}", e.msg);
    assert!(e.msg.contains("toLowerCase"), "{}", e.msg);
    assert!(
        e.fix.is_none(),
        "leaving the options out gives another order"
    );
}

#[test]
fn only_a_program_that_sorts_names_holds_the_table_and_once() {
    let plain = size("return a < b ? -1 : 1;");
    let one = size("return a.localeCompare(b);");
    let two = size("return a.localeCompare(b) + b.localeCompare(a);");
    assert!(plain < 12_000, "{plain}");
    assert!(one > WEIGHTS && one < WEIGHTS + 17_000, "{one}");
    assert!(two < one + 100, "{two} after {one}");
}
