use tsw::{CompileError, compile};

fn in_run(body: &str) -> String {
    format!("export function run(n: i64, text: string): i64 {{\n{body}\nreturn n;\n}}\n")
}

fn first(body: &str) -> CompileError {
    match compile(&in_run(body)) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {body}"),
    }
}

fn fixed(src: &str) -> String {
    let mut text = src.to_owned();
    for _ in 0..10 {
        let Err(e) = compile(&text) else {
            return text;
        };
        let fix = e.all().find_map(|e| e.fix.as_ref());
        let fix = fix.unwrap_or_else(|| panic!("{e}: {text}"));
        text = fix.apply(&text).expect("the fix fits");
    }
    panic!("more than ten fixes: {src}");
}

#[test]
fn a_change_without_its_own_parentheses_gets_them() {
    for (body, want) in [
        (
            "let x = 0; const y = x = n = 3;",
            "let x = 0; const y = (x = n = 3);",
        ),
        (
            "let x = 0; const y = x += n;",
            "let x = 0; const y = (x += n);",
        ),
        (
            "let x = 0; n = Math.max(x = 1, x -= 2);",
            "let x = 0; n = Math.max((x = 1), (x -= 2));",
        ),
        ("return n = 3;", "return (n = 3);"),
        (
            "const f = () => n = 3; f();",
            "const f = () => (n = 3); f();",
        ),
        (
            "let s: string | null = null; const t = s ??= text;",
            "let s: string | null = null; const t = (s ??= text);",
        ),
    ] {
        assert_eq!(
            first(body).rule,
            Some("assignment-in-parentheses"),
            "{body}"
        );
        assert_eq!(fixed(&in_run(body)), in_run(want), "{body}");
    }
}

#[test]
fn one_change_right_after_another_needs_no_parentheses() {
    for body in [
        "let x = 0; n = x = 3;",
        "let x = 0; let y = 0; n = x = y = 3;",
        "const xs: i64[] = [1, 2]; let i = 0; xs[i] = xs[i + 1] = i = 1;",
        "let s: string | null = null; let t = text; t = s ??= text;",
        "let x = 0; n += x = 3;",
        "let a = 0; let b = 0; a = b = 1.5; const c: number = a + b;",
        "let p: [i64, i64] = [0, 0]; let a = 0; let b = 0; [a, b] = p = [1, 2];",
    ] {
        compile(&in_run(body)).unwrap_or_else(|e| panic!("{e}: {body}"));
    }
    for body in [
        "let x = 0; n = 1 + x = 3;",
        "let x = 0; n = n > 1 ? x = 3 : 4;",
        "let x = 0; n = x || x = 3;",
    ] {
        assert!(compile(&in_run(body)).is_err(), "{body}");
    }
}

#[test]
fn a_change_of_what_is_there_takes_its_mark() {
    for body in [
        "const xs: i64[] = [1, 2]; xs[0]!++; xs[1]! += 2; n = xs[0]!--;",
        "const xs: (i64 | null)[] = [1, null]; xs[0]! *= 2;",
        "const g: i64[][] = [[1]]; g[0]![0]! += 1; --(g[0]![0]!);",
        "let k: i64 | null = n > 2 ? n : null; k! += 1; n = k ?? 0;",
        "let k: i64 | null = n > 2 ? n : null; n = k! += 1;",
        "const o: { m: i64 | null } = { m: n }; o.m! += 1; n = o.m ?? 0; n = o.m!--;",
        "const r: Record<string, i64> = { a: 1 }; r[\"a\"]! += 1; r[text]!++;",
        "let i = 0; const f = () => i; i! += 1; n = f();",
    ] {
        compile(&in_run(body)).unwrap_or_else(|e| panic!("{e}: {body}"));
    }
    for (body, rule) in [
        ("const c = 1; c! += 2;", "only-let-changes"),
        (
            "const xs: readonly i64[] = [1]; xs[0]! += 1;",
            "readonly-no-change",
        ),
        ("let k: i64 | null = null; k! += 1;", "never-null"),
        (
            "let k: i64 | null = n > 2 ? n : null; k! += 1; n = k;",
            "index-is-nullable",
        ),
        (
            "const o: { m: i64 | null } = { m: n > 2 ? n : null }; o.m! += 1; n = o.m;",
            "index-is-nullable",
        ),
    ] {
        let e = first(body);
        assert_eq!(e.rule, Some(rule), "{}: {body}", e.msg);
    }
}

#[test]
fn a_place_that_is_only_set_needs_no_mark() {
    for (body, want) in [
        ("const xs: i64[] = [1]; xs[0]! = n;", "xs[0] = n;"),
        ("const xs: i64[] = [1]; (xs[0]!) = n;", "(xs[0]) = n;"),
        (
            "const o: { m: i64 | null } = { m: null }; o.m! ??= n;",
            "o.m ??= n;",
        ),
        (
            "const xs: i64[] = [1, 2]; [xs[0]!, n] = [n, 1];",
            "[xs[0], n] = [n, 1];",
        ),
    ] {
        assert_eq!(first(body).rule, Some("never-null"), "{body}");
        let text = fixed(&in_run(body));
        assert!(text.contains(want), "{text}");
    }
}

#[test]
fn an_element_set_on_the_way_is_never_null_as_a_plain_one() {
    for body in [
        "const xs: i64[] = [1]; let x: i64 | null = null; let y = (x = xs[0]); y = null;",
        "const xs: i64[] = [1]; let x: i64 | null = null; let y = xs[0]; y = (x = xs[0]); y = null;",
    ] {
        let e = first(body);
        assert_eq!(e.rule, Some("null-with-a-type"), "{}: {body}", e.msg);
        fixed(&in_run(body));
    }
    let same = "const xs: i64[] = [1]; let x: i64 | null = null; let y = xs[0]; y = (x = xs[0]); n = y ?? 0;";
    compile(&in_run(same)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_test_that_sets_says_both_ways_to_write_it() {
    for (body, both) in [
        ("if (n = 5) n = 1;", ["`n === 5`", "`(n = 5)`"]),
        (
            "while (n = n - 1) n -= 1;",
            ["`n === (n - 1)`", "`(n = n - 1)`"],
        ),
    ] {
        let e = first(body);
        assert_eq!(e.rule, Some("assignment-in-parentheses"), "{}", e.msg);
        for way in both {
            assert!(e.msg.contains(way), "{way} is not in: {}", e.msg);
        }
        assert!(e.fix.is_none(), "either may be meant: {body}");
    }
    compile(&in_run("let on = false; if ((on = n > 5)) n = 1;")).expect("it is meant");
}

#[test]
fn the_value_of_a_change_follows_the_rules_of_its_place() {
    for (body, rule) in [
        ("const c = 1; n = (c = 2);", "only-let-changes"),
        (
            "const xs: readonly i64[] = [1]; n = (xs[0] = 2);",
            "readonly-no-change",
        ),
        ("let u: i64; n = u++;", "set-before-read"),
        (
            "let u: i64; if (n > 1 && (u = 4) > 2) n = 1; n = u;",
            "set-before-read",
        ),
        ("let x: 1 | 2 = 1; n = x++;", "known-literal"),
        ("let s = \"a\"; n = (s++).length;", "known-operator"),
        (
            "const r: Record<string, i64> = {}; n = r[\"a\"]++;",
            "index-is-nullable",
        ),
        (
            "let x: i64 | null = null; if ((x = n > 1 ? 1 : null)) n = 1;",
            "zero-is-not-missing",
        ),
        ("(n = 3) + 1;", "statement-does-something"),
        ("n > 3 && (n = 3);", "statement-does-something"),
        (
            "let a = 0; let b = 0; const q = ([a, b] = [1, 2]);",
            "assignment-in-parentheses",
        ),
    ] {
        let e = first(body);
        assert_eq!(e.rule, Some(rule), "{}: {body}", e.msg);
    }
}

#[test]
fn a_changed_variable_is_known_to_hold_what_it_was_given() {
    for body in [
        "let x: i64 | null = null; n = (x = 4) + x;",
        "let u: i64; if ((u = n) > 2 && u < 9) n = u;",
        "let m: RegExpExecArray | null; while ((m = /a/.exec(text)) !== null) { n = m.index; break; }",
        "let x: string | i64 = 0; n = (x = text).length + x.length;",
    ] {
        compile(&in_run(body)).unwrap_or_else(|e| panic!("{e}: {body}"));
    }
}

const LOOP: &str = "const p = /a(b)?/g;\nlet m: RegExpExecArray | null;\n";

#[test]
fn a_loop_of_exec_becomes_one_of_match_all() {
    for head in [
        "while ((m = p.exec(text)) !== null) ",
        "while ((m = p.exec(text))) ",
    ] {
        let src = in_run(&format!(
            "{LOOP}{head}{{ if (m.index > 3) break; n += 1; }}"
        ));
        let e = compile(&src).err().expect("it is refused");
        assert_eq!(e.rule, Some("regex-no-memory"), "{}", e.msg);
        assert!(
            e.msg.contains("for (const m of text.matchAll(p))"),
            "{}",
            e.msg
        );
        assert_eq!(e.all().count(), 1, "one mistake is one error: {src}");
        let fix = e.fix.as_ref().expect("it has a fix");
        let text = fix.apply(&src).expect("the fix fits");
        assert_eq!(
            text,
            src.replace(head, "for (const m of text.matchAll(p)) ")
        );
        compile(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    }
}

#[test]
fn a_loop_that_would_mean_something_else_is_left_to_its_writer() {
    for body in [
        "while ((m = p.exec(text)) !== null) n += 1;\nif (m === null) n = 0;",
        "while ((m = p.exec(text)) !== null) text = text.slice(1);",
        "while ((m = p.exec(text)) !== null) m = null;",
        "while (n < 9 && (m = p.exec(text)) !== null) n += 1;",
        "while (p.test(text)) n += 1;",
    ] {
        let e = first(&format!("{LOOP}{body}"));
        assert_eq!(e.rule, Some("regex-no-memory"), "{}: {body}", e.msg);
        assert!(
            !e.msg.contains("leave `g` out"),
            "it never ends then: {}",
            e.msg
        );
        assert!(e.fix.is_none(), "{body}");
    }
}

#[test]
fn a_test_that_fails_brings_no_errors_of_its_own_after_it() {
    let lines = |body: &str| -> Vec<usize> {
        let e = compile(&in_run(body)).err().expect("it is refused");
        e.all().map(|e| e.line).collect()
    };
    let x = "const x: string | null = text === \"\" ? null : text;\n";
    let after = format!("{x}if (x === null || nope(n)) return 1;\nn = x.length;");
    assert_eq!(lines(&after), [3], "what the test would have told");
    let other = format!("{x}if (nope(n)) return 1;\nn = x.length;");
    assert_eq!(lines(&other), [3, 4], "the test says nothing of `x`");
    let outside =
        format!("{x}if (n > 1) {{\n  if (x !== null && nope(n)) n = x.length;\n}}\nn = x.length;");
    assert_eq!(lines(&outside), [4, 6], "past the block of the test");
    let written = format!("{x}if (x !== undefined) console.log(`${{x}}`);");
    assert_eq!(lines(&written), [3], "written as text");
}
