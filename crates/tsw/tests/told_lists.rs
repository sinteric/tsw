const HEAD: &str = "type Mode = \"on\" | \"off\";
type Row = { name: string };
const isText = (x: unknown): x is string => typeof x === \"string\";
const isTexts = (x: unknown): x is readonly string[] => Array.isArray(x) && x.every(isText);
export function run(n: i64, own: readonly string[]): i64 {
const v: unknown = n > 1 ? [\"a\"] : n;
const u: unknown = n > 2 ? v : null;
const all: unknown[] = [v];
";

fn compiled(body: &str) -> Result<tsw::Output, tsw::CompileError> {
    tsw::compile(&format!("{HEAD}{body}\nreturn n;\n}}"))
}

fn refused(cases: &[(&str, &str, &str)]) {
    for (body, rule, has) in cases {
        let Err(e) = compiled(body) else {
            panic!("{body} compiles");
        };
        let all: Vec<String> = e
            .all()
            .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
            .collect();
        let [one] = &all[..] else {
            panic!("{body}: {all:?}");
        };
        assert!(one.starts_with(&format!("{rule}: ")), "{body}: {one}");
        assert!(one.contains(has), "{body}: {one}");
    }
}

#[test]
fn a_list_in_an_unknown_is_told_by_a_guard_or_as() {
    for body in [
        "if (isTexts(v)) { const all: readonly string[] = v; own = all; }",
        "if (isTexts(v)) for (const s of v) n += s.length;",
        "if (isTexts(v) && isTexts(u) && u === v) n += 1;",
        "if (isTexts(v) && all.some((x) => x === v)) n += 1;",
        "const lists: readonly (readonly string[])[] = all.filter(isTexts);",
        "const modes = v as readonly Mode[];",
        "const rows = v as readonly (readonly number[])[];",
        "const grid = v as readonly number[][];",
        "const maybe = v as readonly (string | null)[] | null;",
        "const mixed = v as readonly (string | number)[];",
        "const months = v as ReadonlyArray<`${number}-${number}`>;",
        "const texts = all as readonly unknown[] as readonly string[];",
    ] {
        if let Err(e) = compiled(body) {
            panic!("{body}: {e:?}");
        }
    }
}

#[test]
fn what_no_test_tells_is_refused() {
    let rule = "unknown-holds-data";
    refused(&[
        ("const x = v as readonly i64[];", rule, "`readonly f64[]`"),
        ("const x = v as readonly Row[];", rule, "parseJson"),
        (
            "const x = v as string | readonly string[];",
            rule,
            "ask for the list and for the other kinds one by one",
        ),
        (
            "const x = (y: unknown): y is string | readonly string[] => isText(y) || isTexts(y);",
            rule,
            "ask for the list and for the other kinds one by one",
        ),
        ("own = v;", "typeof-first", "`v as readonly string[]`"),
        (
            "if (Array.isArray(v)) own = v;",
            "typeof-first",
            "`value is readonly string[]`",
        ),
    ]);
}

#[test]
fn a_told_list_is_only_read() {
    refused(&[
        (
            "if (isTexts(v)) v.push(\"b\");",
            "readonly-no-change",
            "[...v]",
        ),
        ("if (isTexts(v)) v.sort();", "sort-readonly", "toSorted"),
        (
            "if (isTexts(v)) { const x: string[] = v; }",
            "readonly-value",
            "[...v]",
        ),
    ]);
    for (body, fixed) in [
        ("const x = v as string[];", "v as readonly string[];"),
        (
            "const x = v as string[] | null;",
            "v as readonly string[] | null;",
        ),
        (
            "const is = (y: unknown): y is string[] => isTexts(y);",
            "y is readonly string[] =>",
        ),
    ] {
        let Err(e) = compiled(body) else {
            panic!("{body} compiles");
        };
        assert_eq!(e.rule, Some("readonly-value"), "{body}: {e:?}");
        let src = format!("{HEAD}{body}\nreturn n;\n}}");
        let fix = e.fix.unwrap_or_else(|| panic!("{body} has a fix"));
        let src = fix.apply(&src).expect("inside the text");
        assert!(src.contains(fixed), "{src}");
        if let Err(e) = tsw::compile(&src) {
            panic!("{src}: {e:?}");
        }
    }
}

#[test]
fn a_told_list_is_never_the_same_as_one_with_its_own_type() {
    let rule = "new-is-never-the-same";
    refused(&[
        (
            "if (isTexts(v) && v === own) n = 1;",
            rule,
            "`v` comes from",
        ),
        (
            "if (isTexts(v) && own !== v) n = 1;",
            rule,
            "`v` comes from",
        ),
        (
            "if ((v as readonly string[]) === own) n = 1;",
            rule,
            "compare what is in it",
        ),
        ("if (isTexts(v) && [own].includes(v)) n = 1;", rule, "`v`"),
        ("if (isTexts(v)) n = [own].indexOf(v);", rule, "`v`"),
        ("if (isTexts(v)) n = [own].lastIndexOf(v);", rule, "`v`"),
        (
            "if (isTexts(v) && new Set([own]).has(v)) n = 1;",
            rule,
            "`v`",
        ),
        (
            "if (isTexts(v)) n = new Map([[own, 1]]).get(v) ?? 0;",
            rule,
            "`v`",
        ),
    ]);
}

#[test]
fn only_a_program_that_tells_a_list_holds_the_code_for_it() {
    let size = |src: &str| tsw::compile(src).expect("compiles").wasm.len();
    let tested = |body: &str| {
        format!("export function run(n: i64): boolean {{ const v: unknown = [n]; return {body}; }}")
    };
    let (plain, told) = (
        size(&tested("Array.isArray(v)")),
        size(&tested("(v as readonly number[]).join() === \"\"")),
    );
    assert!(plain < told, "{plain} {told}");
    let twice = size(&tested(
        "(v as readonly number[]).join() === (v as readonly number[]).join()",
    ));
    assert!(twice - told < 500, "{told} {twice}");
}
