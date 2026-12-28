fn told(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{src}\nexport function run(): void {{}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_part_of_typescript_that_is_left_out_says_what_to_write() {
    for (src, at, says) in [
        (
            "enum Color { Red, Blue }",
            "1:1 no-enum",
            "`type Color = \"Red\" | \"Blue\"`, and `\"Red\"` where `Color.Red` stood",
        ),
        (
            "const enum Color { Red = 4 }",
            "1:1 no-enum",
            "`enum` is not part of the language",
        ),
        (
            "function g(a: string): string;\nfunction g(a: string): string { return a; }",
            "1:1 one-signature",
            "`g` has one signature, on its body",
        ),
        (
            "class A { m(a: string): void; m(a: string): void {} }",
            "1:11 one-signature",
            "`m` has one signature, on its body",
        ),
        (
            "class A { x: i64 = 1; }\nclass B extends A {}",
            "2:17 no-extends",
            "keep the other object in a field, or write what the two share as an `interface`",
        ),
        (
            "abstract class A { x: i64 = 1; }",
            "1:1 no-abstract",
            "write what the classes share as an `interface`, and let each class `implements` it",
        ),
        (
            "type M = { [K in \"a\" | \"b\"]: boolean };",
            "1:10 no-mapped-types",
            "`Record<\"a\" | \"b\", boolean>`",
        ),
        (
            "type M<T> = { [K in keyof T]: T[K] | null };",
            "1:13 no-mapped-types",
            "write the object type out",
        ),
        (
            "type M<T> = T extends string ? i64 : boolean;",
            "1:13 no-conditional-types",
            "name each type you need",
        ),
        (
            "function g(p: { x: i64 }): void { for (const k in p) {} }",
            "1:35 known-statement",
            "`for (const k of Object.keys(r))`",
        ),
    ] {
        let all = told(src);
        let one = all.first().unwrap_or_else(|| panic!("{src}"));
        assert!(one.starts_with(at), "{src}: {all:?}");
        assert!(one.contains(says), "{src}: {all:?}");
    }
}
