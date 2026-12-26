use tsw::{CompileError, Field, Wit, World, WorldFunc, compile, compile_for};

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn body(code: &str) -> String {
    format!("export function f(xs: i64[], n: i64): void {{ {code} }}")
}

#[test]
fn what_the_console_refuses() {
    let cases = [
        ("template-scalars", "console.log(xs);", "not i64[]"),
        (
            "template-scalars",
            "console.log(\"a\", { n });",
            "write a field of it",
        ),
        (
            "known-name",
            "console.table(xs);",
            "it has debug, error, info, log and warn",
        ),
        (
            "no-detached-method",
            "const g = console.log;",
            "`(x) => console.log(x)`",
        ),
        (
            "rest-parameters",
            "console.log(...xs);",
            "a list is spread only",
        ),
    ];
    for (rule, code, says) in cases {
        let e = first(&body(code));
        assert_eq!(e.rule, Some(rule), "{}: {code}", e.msg);
        assert!(e.msg.contains(says), "{}: {code}", e.msg);
    }
}

#[test]
fn a_program_does_not_declare_the_console() {
    let own = "declare namespace console { function log(text: string): void; }";
    let rest = "\nexport function f(n: i64): void { console.log(n); }";
    let e = first(&format!("{own}{rest}"));
    assert_eq!(e.rule, Some("one-definition"), "{}", e.msg);
    let fix = e.fix.expect("the declaration can go");
    let fixed = fix
        .apply(&format!("{own}{rest}"))
        .expect("a span of the text");
    assert_eq!(fixed, rest);
    assert!(compile(&fixed).is_ok());
}

#[test]
fn a_name_of_the_program_hides_it() {
    let src = "const console = 3;\nexport function f(): i64 { return console; }";
    assert!(compile(src).is_ok());
}

#[test]
fn only_the_functions_used_are_imported() {
    let out = compile(&body(
        "console.warn(n); console.warn(\"a\"); xs.forEach((x) => console.log(x));",
    ));
    let out = out.unwrap_or_else(|e| panic!("{e:?}"));
    let mut names: Vec<_> = out
        .interface
        .imports
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["console.log", "console.warn"]);
    for i in &out.interface.imports {
        assert_eq!(i.func.params, [Field::new("text", Wit::String)]);
        assert_eq!(i.func.result, None);
        assert!(!i.func.is_async);
    }
    assert_eq!(out.interface.exports[0].hosts.len(), 2);
    let quiet = compile(&body("n + 1;").replace("n + 1;", "")).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(quiet.interface.imports.is_empty());
}

fn world(ty: Wit) -> World {
    World {
        imports: vec![WorldFunc {
            name: "console.log".to_owned(),
            type_params: vec![],
            params: vec![Field::new("text", ty)],
            result: None,
            is_async: false,
        }],
        open_exports: true,
        ..World::default()
    }
}

#[test]
fn a_world_says_which_lines_the_host_takes() {
    let given = world(Wit::String);
    assert!(compile_for(&body("console.log(n);"), &given).is_ok());
    let e = compile_for(&body("console.warn(n);"), &given)
        .err()
        .expect("the world has no warn");
    assert_eq!(e.rule, Some("host-from-world"), "{}", e.msg);
    assert!(e.msg.contains("`console.warn`"), "{}", e.msg);
    let e = compile_for(&body("console.log(n);"), &world(Wit::S64))
        .err()
        .expect("other types");
    assert_eq!(e.rule, Some("host-from-world"), "{}", e.msg);
    assert!(e.msg.contains("(text: string) => void"), "{}", e.msg);
    let text = given.declarations();
    assert!(text.contains("declare namespace console {"), "{text}");
    let back = World::from_declarations(&text).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(back.declarations(), text);
}
