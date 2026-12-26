const HEAD: &str = "interface Mail { id: i64; subject: string; note?: string }
type Shape = { kind: \"circle\"; r: f64 } | { kind: \"dot\" };
const SIZES = [1, 2] as const;
";

fn told(rest: &str) -> Vec<String> {
    let src = format!("{HEAD}{rest}\nexport function run(m: Mail): void {{}}");
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_type_made_from_another_checks_its_values() {
    for (ty, value) in [
        ("keyof Mail", "\"from\""),
        ("Mail[\"id\"]", "\"a\""),
        ("Pick<Mail, \"id\">", "{ id: 1, subject: \"a\" }"),
        ("Omit<Mail, \"id\">", "{ note: \"a\" }"),
        ("Required<Mail>", "{ id: 1, subject: \"a\" }"),
        (
            "Extract<Shape, { kind: \"dot\" }>",
            "{ kind: \"circle\", r: 1 }",
        ),
        ("Exclude<\"a\" | \"b\", \"b\">", "\"b\""),
        ("NonNullable<string | null>", "null"),
        ("(typeof SIZES)[number]", "3"),
        ("typeof SIZES", "[1, 3]"),
        ("Mail[\"note\"]", "null"),
    ] {
        let line = format!("const v: {ty} = {value};");
        assert_eq!(told(&line).len(), 1, "{line}: {:?}", told(&line));
    }
    for (ty, value) in [
        ("keyof Mail", "\"note\""),
        ("Mail[\"note\"]", "\"n\""),
        ("Partial<Mail>", "{}"),
        ("Partial<Record<keyof Mail, string>>", "{ id: \"a\" }"),
        ("Pick<Mail, \"id\" | \"note\">", "{ id: 1 }"),
        ("Shape[\"kind\"]", "\"dot\""),
        ("(typeof SIZES)[number]", "2"),
    ] {
        let line = format!("const v: {ty} = {value};");
        assert_eq!(told(&line), [""; 0], "{line}");
    }
}

#[test]
fn a_type_that_cannot_be_made_is_told_why() {
    let keys = "keys-of-a-type";
    let form = "known-type-form";
    for (ty, col, rule, says) in [
        (
            "keyof i64",
            10,
            form,
            "`keyof` is for object types, and i64 is not one",
        ),
        (
            "keyof Map<string, i64>",
            10,
            form,
            "`keyof` is for object types",
        ),
        ("Partial<string>", 10, form, "`Partial` is for object types"),
        ("Pick<i64, \"a\">", 10, form, "`Pick` is for object types"),
        ("Mail[\"from\"]", 10, keys, "Mail has no field `from`"),
        ("Mail[string]", 15, keys, "string is not a key of Mail"),
        ("Pick<Mail, \"from\">", 21, keys, "Mail has no field `from`"),
        ("Omit<Mail, \"from\">", 21, keys, "Mail has no field `from`"),
        ("Shape[\"r\"]", 10, keys, "Shape has no field `r`"),
        (
            "Exclude<Shape, Shape>",
            10,
            form,
            "`Exclude` leaves nothing here",
        ),
        (
            "Required<Shape>",
            10,
            form,
            "write it for each member, `Required<A> | Required<B>`",
        ),
        (
            "Pick<Mail>",
            10,
            "type-argument-count",
            "write `Pick<T, \"a\" | \"b\">`",
        ),
        ("typeof nothing", 17, "known-name", "unknown name `nothing`"),
    ] {
        let all = told(&format!("type X = {ty};"));
        let [one] = &all[..] else {
            panic!("{ty}: {all:?}");
        };
        assert!(one.starts_with(&format!("4:{col} {rule}: ")), "{ty}: {one}");
        assert!(one.contains(says), "{ty}: {one}");
    }
}
