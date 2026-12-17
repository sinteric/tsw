use std::collections::HashMap;
use std::time::{Duration, Instant};

const NESTED_ANGLE_PARENS: &str = "uS<(S<(nV=(S<(S<(S<(nV=(S<(S<(nV=S<(S<(nV=(S<(S<(nV=(un<(nV=S<(S<(nV=(S<(S<(S<(nV=(S<(S<(S<(nV=(S<(S<(nV=S<(S<(nV=(S<(S<(nV=(un<(nV=S<(S<(nV=(unnVown)";

#[test]
fn nested_angle_parens_are_rejected_quickly() {
    let start = Instant::now();
    assert!(tsw::compile(NESTED_ANGLE_PARENS).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}

const FUZZ_57: &str = "[[<({[<({[<({[_\n\n\n``[[<({[e[[<({[<({[<({[_\n\n\n``[[<({[d({[<({[_\n\n\n``[[<({[({[<({[_\n[<({[<({[<({[_\n\n\n``[[<({[e[[<({[<({[<({[_\n\n\n``[[<({[d({[<({[_\n\n\n``[[<({[({[<({[_\n\n\n``[[<({\n\n``[[<({Y/@<.";

fn rejected_quickly(src: &str) -> tsw::CompileError {
    let start = Instant::now();
    let Err(e) = tsw::compile(src) else {
        panic!("expected an error")
    };
    assert!(start.elapsed() < Duration::from_secs(2), "{e}");
    let files: HashMap<String, String> = [("main.ts".to_owned(), src.to_owned())].into();
    let start = Instant::now();
    let Err(many) = tsw::compile_files("main.ts", &|p: &str| files.get(p).cloned()) else {
        panic!("expected an error from compile_files")
    };
    assert!(start.elapsed() < Duration::from_secs(2), "{many}");
    assert_eq!(many.msg, e.msg, "compile_files and compile disagree");
    e
}

#[test]
fn the_fuzz_input_of_issue_57_is_rejected_before_parsing() {
    let e = rejected_quickly(FUZZ_57);
    assert!(e.msg.contains("more than 16 `<(`"), "{e}");
    assert_eq!((e.line, e.col), (14, 17));
}

#[test]
fn nested_prefix_angle_parens_stop_at_the_cap() {
    for group in ["[<({", "<({[", "{[<("] {
        let e = rejected_quickly(&group.repeat(40));
        assert!(e.msg.contains("more than 16 `<(`"), "{group}: {e}");
    }
    let at_cap = rejected_quickly(&"[<({".repeat(16));
    assert!(!at_cap.msg.contains("`<(`"), "{at_cap}");
}

#[test]
fn comparisons_and_generic_calls_do_not_count_toward_the_cap() {
    let depth = 40;
    let cmp = format!(
        "export function f(a: i64): bool {{ return {}a{}; }}\n",
        "a < (".repeat(depth),
        ")".repeat(depth)
    );
    let e = tsw::compile(&cmp).err();
    assert!(e.as_ref().is_none_or(|e| !e.msg.contains("`<(`")), "{e:?}");
    let calls = format!(
        "function id<T>(x: T): T {{ return x; }}\nexport function f(): i64 {{ return {}1{}; }}\n",
        "id<i64>(".repeat(depth),
        ")".repeat(depth)
    );
    tsw::compile(&calls).unwrap_or_else(|e| panic!("{e}"));
}
