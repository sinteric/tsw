const HEAD: &str = "type P = 1 | 2 | 3;
type Q = 1 | 2;
function id<T>(x: T): T { return x; }
function all<T>(x: T): T[] { return [x]; }
export function run(n: i64, x: f64): i64 {
const p: P = n > 1 ? 1 : 2;
";
const NONE: &str = "compare it with each of them first, or write one of them";

fn told(body: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{body}\nreturn n + p;\n}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_place_takes_only_its_own_numbers() {
    let cases = [
        ("let q: P = 1; q++;", 15, "1 | 2 | 3", "i64"),
        ("let q: P = 1; q += 1;", 15, "1 | 2 | 3", "i64"),
        (
            "const o: { p: P } = { p: 1 }; o.p++;",
            31,
            "1 | 2 | 3",
            "i64",
        ),
        (
            "const o: { p: P } = { p: 1 }; o.p = n;",
            37,
            "1 | 2 | 3",
            "i64",
        ),
        ("const o: P[] = [1, 2]; o.push(4);", 31, "1 | 2 | 3", "4"),
        ("const o: P[] = [1, 2]; o[0] = n;", 31, "1 | 2 | 3", "i64"),
        (
            "const a: P = n > 1 ? 1 : 3; const q: Q = a;",
            42,
            "1 | 2",
            "1 | 3",
        ),
        ("const y = all(p); y.push(n);", 26, "1 | 2", "i64"),
        ("const s = new Set<P>(); s.add(n);", 31, "1 | 2 | 3", "i64"),
        (
            "let q: P | null = null; q ??= n;",
            31,
            "1 | 2 | 3 | null",
            "i64",
        ),
        ("const h: 0.5 | 1 = x;", 20, "0.5 | 1", "f64"),
        ("for (let i: P = 1; i < 3; i++) {}", 27, "1 | 2 | 3", "i64"),
    ];
    for (body, col, want, got) in cases {
        let msg = format!("7:{col} known-literal: expected {want}, got {got}: {NONE}");
        assert_eq!(told(body), [msg], "{body}");
    }
}

#[test]
fn a_wider_place_does_not_let_other_numbers_in() {
    let cases = [
        (
            "const o: P[] = [1]; const xs: i64[] = o;",
            "7:39 type-mismatch: expected i64[], got (1 | 2 | 3)[] (other elements could be put in the list there: take `readonly i64[]`)",
        ),
        (
            "const o: { p: P } = { p: 1 }; const w: { p: i64 } = o;",
            "7:53 type-mismatch: expected { p: i64 }, got { p: 1 | 2 | 3 } (`p` could be set to i64 there, and it is 1 | 2 | 3 here: write `readonly p` in { p: i64 })",
        ),
        (
            "const s = new Set<P>(); const t: Set<i64> = s;",
            "7:45 type-mismatch: expected Set<i64>, got Set<1 | 2 | 3>",
        ),
    ];
    for (body, want) in cases {
        assert_eq!(told(body), [want], "{body}");
    }
    for body in [
        "const o: P[] = [1]; const xs: readonly i64[] = o;",
        "const o: { p: P } = { p: 1 }; const w: { readonly p: i64 } = o;",
        "const xs: i64[] = [p, p]; xs.push(n);",
        "const w = p * n; let sum = 0; sum += p; const h: number = p / 2 + w;",
        "const f = (a: P): Q => (a === 3 ? 1 : a); f(p);",
    ] {
        assert_eq!(told(body), [""; 0], "{body}");
    }
}

#[test]
fn a_value_known_to_be_some_numbers_says_so() {
    let cases = [
        (
            "let y = id(p); y = 5;",
            "7:20 known-literal: this variable holds only 1 or 2, because it starts from a value known to be that: write its type where it is declared, `let x: i64 = ...`",
        ),
        (
            "const y = [p]; y.push(n);",
            "7:23 known-literal: this list holds only 1 or 2, because it was made from those values: write its type where it is made, `const xs: i64[] = ...`",
        ),
        (
            "if (p === 4) return 1;",
            "7:5 known-literal: one side is 1 or 2 here and the other 4, so this test is always the same",
        ),
    ];
    for (body, want) in cases {
        assert_eq!(told(body), [want], "{body}");
    }
}

#[test]
fn a_switch_on_every_number_needs_no_default() {
    let word = |cases: &str| {
        let src = format!(
            "type P = 1 | 2 | 3;\nfunction word(p: P): string {{ switch (p) {{ {cases} }} }}\nexport function run(): string {{ return word(1); }}"
        );
        tsw::compile(&src).err().map(|e| e.rule)
    };
    let two = "case 1: return \"a\"; case 2: return \"b\";";
    assert_eq!(word(two), Some(Some("every-path-returns")));
    assert_eq!(word(&format!("{two} case 3: return \"c\";")), None);
}

#[test]
fn a_type_of_numbers_that_cannot_be() {
    let cases = [
        ("1 | \"a\"", "literals-only-union"),
        ("1 | string", "no-unions-across"),
        ("9007199254740993", "number-in-range"),
        ("{ s: 200; a: i64 } | { s: 404; b: i64 }", "tag-in-unions"),
    ];
    for (ty, rule) in cases {
        let src = format!("type P = {ty};\nexport function run(): void {{}}");
        let e = tsw::compile(&src).err().unwrap_or_else(|| panic!("{ty}"));
        assert_eq!((e.line, e.rule), (1, Some(rule)), "{ty}: {}", e.msg);
    }
}

#[test]
fn numbers_of_a_union_stay_in_the_program() {
    for src in [
        "export function run(p: 1 | 2): void {}",
        "export function run(): { p: 1 | 2 } { return { p: 1 }; }",
        "declare function put(p: (1 | 2)[]): void;\nexport function run(): void { put([1]); }",
    ] {
        let e = tsw::compile(src).err().unwrap_or_else(|| panic!("{src}"));
        assert_eq!(e.rule, Some("stays-in-program"), "{src}: {}", e.msg);
        assert!(
            e.msg.contains("give the host the whole number type"),
            "{}",
            e.msg
        );
    }
}
