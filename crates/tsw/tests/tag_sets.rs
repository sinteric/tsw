const HEAD: &str = "type Bin = { kind: \"add\" | \"sub\"; n: i64 };
type Add = { kind: \"add\"; n: i64 };
type Node = Bin | { kind: \"num\"; text: string } | { kind: \"not\"; of: Node };
function add(a: Add): i64 { return a.n; }
function bin(b: Bin): i64 { return b.n; }
export function run(n: i64): i64 {
const e: Node = n > 0 ? { kind: n > 1 ? \"add\" : \"sub\", n } : n < -5 ? { kind: \"num\", text: \"\" } : { kind: \"not\", of: { kind: \"add\", n } };
";

fn told(body: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{body}\nreturn n;\n}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_member_with_several_kinds_is_one_member() {
    for good in [
        "if (e.kind === \"add\") return bin(e);",
        "if (e.kind === \"add\" || e.kind === \"sub\") return bin(e);",
        "if (e.kind === \"num\") return 1; if (e.kind === \"not\") return 2; return bin(e);",
        "switch (e.kind) { case \"num\": return 1; case \"not\": return 2; default: return bin(e); }",
        "switch (e.kind) { case \"add\": case \"sub\": return bin(e); default: return 1; }",
        "switch (e.kind) { case \"add\": return 1; case \"sub\": return 2; case \"num\": return 3; case \"not\": return 4; }",
        "if (e.kind === \"num\" || e.kind === \"not\") return 1; const k: \"add\" | \"sub\" = e.kind;",
        "if (e.kind === \"add\") { const k: \"add\" = e.kind; }",
    ] {
        assert_eq!(told(good), Vec::<String>::new(), "{good}");
    }
}

#[test]
fn one_kind_does_not_make_a_member_narrower() {
    for (bad, rule, says) in [
        (
            "if (e.kind === \"add\") return add(e);",
            "type-mismatch",
            "expected Add, got Bin",
        ),
        (
            "if (e.kind !== \"add\" && e.kind !== \"sub\" && e.kind !== \"num\") return bin(e.of);",
            "check-kind-first",
            "ask for one that does, `.kind === \"not\"`, or write a `switch` on `.kind`",
        ),
        (
            "const x: Node = { kind: e.kind, n };",
            "tag-in-unions",
            "write it here with one of its values, \"add\", \"sub\", \"num\", \"not\"",
        ),
        (
            "const x: Node = { kind: \"mul\", n };",
            "known-kind",
            "Node has no member with `kind: \"mul\"`",
        ),
    ] {
        let all = told(bad);
        let first = all.first().map_or("", String::as_str);
        assert!(
            first.starts_with(rule) && first.contains(says),
            "{bad}: {all:?}"
        );
    }
}

#[test]
fn two_members_do_not_share_a_kind() {
    let src = "type E = { kind: \"a\" | \"b\"; n: i64 } | { kind: \"b\"; s: string };
export function run(e: E): i64 { return 1; }";
    let Err(e) = tsw::compile(src) else {
        panic!("`b` is in two members");
    };
    assert_eq!(e.rule, Some("tag-in-unions"));
    assert!(e.msg.contains("`kind: \"b\"`"), "{}", e.msg);
}
