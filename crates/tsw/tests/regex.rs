use tsw::{CompileError, compile};

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn body(code: &str) -> String {
    format!("export function f(s: string): void {{ {code} }}")
}

type Case = (&'static str, &'static str, &'static str);

const PATTERNS: &[Case] = &[
    (
        "regex-no-memory",
        r"const x = /\d/gi.test(s);",
        r"const x = /\d/i.test(s);",
    ),
    (
        "regex-no-memory",
        "const x = /a/g.exec(s);",
        "const x = /a/.exec(s);",
    ),
    (
        "regex-needs-g",
        "const x = [...s.matchAll(/a/i)];",
        "const x = [...s.matchAll(/a/ig)];",
    ),
    (
        "regex-needs-g",
        r#"const x = s.replaceAll(/a/, "b");"#,
        r#"const x = s.replaceAll(/a/g, "b");"#,
    ),
    (
        "regex-needs-g",
        "const x = [...s.matchAll(/a/iy)];",
        "const x = [...s.matchAll(/a/iyg)];",
    ),
    (
        "regex-left-out",
        r"const x = s.split(/\s/gy);",
        r"const x = s.split(/\s/g);",
    ),
    (
        "regex-needs-u",
        r"const x = /\p{L}+/.test(s);",
        r"const x = /\p{L}+/u.test(s);",
    ),
    (
        "regex-needs-u",
        r"const x = /\u{61}/i.test(s);",
        r"const x = /\u{61}/iu.test(s);",
    ),
    (
        "regex-well-formed",
        r"const x = /\Aab\Z/.test(s);",
        r"const x = /^ab\Z/.test(s);",
    ),
    (
        "regex-well-formed",
        r"const x = /ab\Z/.test(s);",
        r"const x = /ab$/.test(s);",
    ),
    (
        "regex-well-formed",
        r"const x = /^\h+a/.test(s);",
        r"const x = /^[ \t]+a/.test(s);",
    ),
    (
        "regex-well-formed",
        "const x = /a{,3}b/.test(s);",
        "const x = /a{0,3}b/.test(s);",
    ),
    (
        "regex-well-formed",
        "const x = /a}/u.test(s);",
        r"const x = /a\}/u.test(s);",
    ),
    (
        "regex-well-formed",
        "const x = /a)/.test(s);",
        r"const x = /a\)/.test(s);",
    ),
    (
        "regex-well-formed",
        r"const x = /[\w\-]/u.test(s) || /a\_b/u.test(s);",
        r"const x = /[\w\-]/u.test(s) || /a_b/u.test(s);",
    ),
];

const USES: &[Case] = &[
    (
        "regex-in-program",
        r#"const x = new RegExp("a/b[/]\\d+\n", "gi");"#,
        r"const x = /a\/b[/]\d+\n/gi;",
    ),
    (
        "regex-in-program",
        r#"const x = RegExp("a|b").test(s);"#,
        "const x = /a|b/.test(s);",
    ),
    (
        "regex-in-program",
        r#"const x = new RegExp(s + "$", "g");"#,
        r#"const x = parseRegExp(s + "$", "g");"#,
    ),
    (
        "type-mismatch",
        r#"const x = s.search("a\\.b");"#,
        r"const x = s.search(/a\.b/);",
    ),
    (
        "type-mismatch",
        r#"const x = [...s.matchAll("ab")];"#,
        "const x = [...s.matchAll(/ab/g)];",
    ),
    (
        "replacement-as-written",
        r#"const x = s.replace(/(\w+) (\w+)/, "$2 $1");"#,
        r"const x = s.replace(/(\w+) (\w+)/, (found, g1, g2) => `${g2} ${g1}`);",
    ),
    (
        "replacement-as-written",
        r#"const x = s.replace(/(?<a>.)(?<b>.)?/g, "$<b>`$<a>$$ $9");"#,
        r#"const x = s.replace(/(?<a>.)(?<b>.)?/g, (found, g1, g2) => `${g2 ?? ""}\`${g1}$ $9`);"#,
    ),
    (
        "replacement-as-written",
        r#"const x = s.replace(/a/g, "[$&]");"#,
        r"const x = s.replace(/a/g, (found) => `[${found}]`);",
    ),
];

#[test]
fn a_mistake_with_a_fix() {
    for (rule, wrong, right) in PATTERNS.iter().chain(USES) {
        let src = body(wrong);
        let e = first(&src);
        assert_eq!(e.rule, Some(*rule), "{wrong}: {e}");
        let fixed = e.fix.as_ref().and_then(|f| f.apply(&src));
        assert_eq!(fixed.as_deref(), Some(&*body(right)), "{wrong}: {e}");
        if let Err(e) = compile(&body(right)) {
            assert_eq!(e.rule, Some(*rule), "{right}: {e}");
        }
    }
}

#[test]
fn what_a_pattern_may_not_hold() {
    let cases = [
        ("/(/", "regex-well-formed", "Unterminated"),
        (
            "/a**/",
            "regex-well-formed",
            "nothing before this that can repeat",
        ),
        ("/[z-a]/", "regex-well-formed", "out of order"),
        (r"/\11/", "regex-well-formed", r"write `\x09`"),
        (
            r"/(a)\2/u",
            "regex-well-formed",
            "no group for this back-reference",
        ),
        (r"/[\1]/", "regex-well-formed", "names no group"),
        (r"/\x1/", "regex-well-formed", "two digits"),
        (r"/\c/", "regex-well-formed", "from `A` to `Z`"),
        (r"/[\q]/", "regex-well-formed", "means nothing"),
        (r"/[\w-z]/u", "regex-well-formed", "put the `-` last"),
        (r"/\p{Nothing}/u", "regex-well-formed", "no such property"),
        ("/a/y", "regex-needs-g", "at the end of the one before it"),
        (
            "/a/gy",
            "regex-no-memory",
            "begin the pattern with `^` and leave `gy` out",
        ),
        ("/a/d", "regex-left-out", "`index` says"),
        ("/a/v", "regex-left-out", "write the flag `u`"),
        ("/(?i:a)/", "regex-left-out", "flags for a part"),
        (
            "/(?<a>x)|(?<a>y)/",
            "regex-left-out",
            "give each group its own",
        ),
        (r"/(a)\1/i", "regex-left-out", "without regard to case"),
        (r"/\ud83d/", "regex-left-out", "half of a character"),
        (
            r"/\p{Changes_When_NFKC_Casefolded}/u",
            "regex-left-out",
            "properties the language knows",
        ),
        ("/(?:ab|c){5000}/", "regex-size", "repeats are written out"),
    ];
    for (pattern, rule, says) in cases {
        let e = first(&body(&format!("const x = {pattern}.test(s);")));
        assert_eq!(e.rule, Some(rule), "{pattern}: {e}");
        assert!(e.msg.contains(says), "{pattern}: {e}");
    }
}

#[test]
fn a_pattern_with_too_many_groups_is_refused_quickly() {
    let of = |pattern: &str| compile(&body(&format!("const x = /{pattern}/.test(s);")));
    let deep = |n: usize| format!("{}a{}", "(?:".repeat(n), ")".repeat(n));
    assert!(of(&deep(100)).is_ok());
    let wide = "(a|b)*".repeat(100_000);
    let classes = r"[(]\(".repeat(200);
    assert!(of(&classes).is_ok());
    for (pattern, says) in [(deep(101), "100"), (deep(200_000), "100"), (wide, "2000")] {
        let start = std::time::Instant::now();
        let Err(e) = of(&pattern) else {
            panic!("compiled")
        };
        assert_eq!(e.rule, Some("regex-size"), "{e}");
        assert!(e.msg.contains(says), "{e}");
        assert!(start.elapsed().as_secs() < 2, "{e}");
    }
}

#[test]
fn a_pattern_from_text_is_looked_at_before_it_is_used() {
    let of = |code: &str| compile(&body(code)).map_err(|e| e.rule).err();
    let used = "const r = parseRegExp(s); const x = r.pattern.test(s);";
    assert_eq!(of(used), Some(Some("check-kind-first")));
    let checked = "const r = parseRegExp(s, \"i\"); if (r.ok) { const x = r.pattern.test(s); } else { const e: string = r.error; }";
    assert_eq!(of(checked), None);
}

#[test]
fn only_a_module_that_reads_patterns_holds_the_reader() {
    let size = |code: &str| {
        let out = compile(&body(code)).unwrap_or_else(|e| panic!("{code}: {e}"));
        out.wasm.len()
    };
    assert!(size("const x = /a+/.test(s);") < 11_000);
    assert!(size("const x = parseRegExp(s).ok;") < 77_000);
}

#[test]
fn a_slash_after_any_character_is_read() {
    for before in ["\u{1F600}", "\u{10ffff}", "é", "가"] {
        let e = first(&format!("export function f(): void {{ {before}/a/ }}"));
        assert_eq!(e.rule, Some("valid-syntax"), "{e}");
    }
}

#[test]
fn letters_that_mean_themselves_need_no_flag() {
    for pattern in [
        r"/\-\_\@\#\ \%/",
        "/{a}/",
        "/a{b}/",
        "/]/",
        "/x{2/",
        r"/[\w-.]/",
        "/[{,3}]/",
        r"/\cA[\b]\0/",
    ] {
        let r = compile(&body(&format!("const x = {pattern}.test(s);")));
        assert!(r.is_ok(), "{pattern}");
    }
}

#[test]
fn what_a_match_holds_follows_its_pattern() {
    let takes = |pattern: &str, i: usize| {
        compile(&format!(
            "export function f(s: string): string {{ const m = {pattern}.exec(s); return m === null ? \"\" : m[{i}]; }}"
        ))
        .map_err(|e| e.rule)
        .err()
    };
    for (pattern, i) in [
        ("/(a)(b)/", 2),
        ("/(?:(a)|(a)b)c(d)/", 3),
        ("/(a)+/", 1),
        ("/(?=(a))a/", 1),
        ("/a/", 0),
    ] {
        assert_eq!(takes(pattern, i), None, "{pattern} {i}");
    }
    for (pattern, i) in [
        ("/(a)|b/", 1),
        ("/(a)?/", 1),
        ("/(a){0,2}/", 1),
        ("/(?!(a))b/", 1),
    ] {
        assert_eq!(
            takes(pattern, i),
            Some(Some("index-is-nullable")),
            "{pattern} {i}"
        );
    }
    assert_eq!(takes("/(a)/", 2), Some(Some("match-has-group")));
}

#[test]
fn a_pattern_with_g_is_refused_where_it_is_tested() {
    let of = |code: &str| compile(code).map_err(|e| (e.rule, (e.line, e.col))).err();
    let has = "function has(p: RegExp, t: string): boolean { return p.test(t); }\n";
    let through =
        format!("{has}function any(t: string, p: RegExp): boolean {{ return has(p, t); }}\n");
    let known = format!(
        "{has}const G = /a/g;\nexport function f(t: string): boolean {{ return has(G, t); }}"
    );
    let later =
        format!("{through}export function f(t: string): boolean {{ return any(t, /a/g); }}");
    let rule = Some("regex-no-memory");
    assert_eq!(of(&known), Some((rule, (3, 52))));
    assert_eq!(of(&later), Some((rule, (3, 55))));
    let apart = format!(
        "{has}function n(p: RegExp, t: string): i64 {{ return [...t.matchAll(p)].length; }}\nexport function f(t: string): boolean {{ return n(/a/g, t) > 1 && has(/b/, t); }}"
    );
    assert_eq!(of(&apart), None);
    let in_a_row =
        format!("{has}export function f(t: string): boolean {{ return has(/a/gy, t); }}");
    let e = first(&in_a_row);
    assert_eq!(e.rule, rule, "{e}");
    assert!(e.msg.contains("leave `gy` out"), "{e}");
    assert!(e.fix.is_none(), "{e}");
}

#[test]
fn a_loop_of_exec_in_a_row_becomes_one_over_matches() {
    let src = "export function f(s: string): string[] {\n  const p = /\\s*(\\w+)/gy;\n  const out: string[] = [];\n  let m: RegExpExecArray | null = null;\n  while ((m = p.exec(s)) !== null) {\n    out.push(m[1]);\n  }\n  return out;\n}\n";
    let fix = first(src).fix.expect("the loop has a fix");
    let fixed = fix.apply(src).expect("the fix is in the text");
    assert!(
        fixed.contains("for (const m of s.matchAll(p)) {"),
        "{fixed}"
    );
    compile(&fixed).unwrap_or_else(|e| panic!("{fixed}: {e}"));
}

#[test]
fn a_pattern_stays_in_the_program() {
    for (src, says) in [
        (
            "export function f(p: RegExp): boolean { return p.test(\"a\"); }",
            "x.source",
        ),
        (
            "export function f(s: string): RegExpExecArray | null { return /a/.exec(s); }",
            "[...m]",
        ),
        (
            "declare function g(p: RegExp): void;\nexport function f(): void { g(/a/); }",
            "x.source",
        ),
    ] {
        let e = first(src);
        assert_eq!(e.rule, Some("stays-in-program"), "{e}");
        assert!(e.msg.contains(says), "{e}");
    }
}

#[test]
fn a_module_holds_only_the_patterns_it_uses() {
    let size = |src: &str| {
        compile(src)
            .unwrap_or_else(|e| panic!("{src}: {e}"))
            .wasm
            .len()
    };
    let one = "export function f(s: string): boolean { return /a+b/.test(s); }";
    let unused = format!("const P = /[^\\p{{L}}]{{2,9}}x|y(z)+/u;\n{one}");
    assert_eq!(size(&unused), size(one));
    let twice = one.replace(".test(s)", ".test(s) || /a+b/.test(s + s)");
    let other = one.replace(".test(s)", ".test(s) || /a+c/.test(s + s)");
    assert!(size(&twice) < size(&other));
    assert!(size(one) < 12_000, "{}", size(one));
}
