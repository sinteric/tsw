use tsw::{Wit, compile};

fn crosses(types: &str, of: &str) -> Wit {
    let src = format!("{types}\nexport function f(x: {of}): i64 {{ return 1; }}\n");
    let out = compile(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let f = &out.interface.export("f").expect("an export").func;
    f.param_types().swap_remove(0)
}

fn size(body: &str) -> usize {
    let src = format!(
        "type Node = {{ id: i64; name: string; kids: Node[] }};
type Row = {{ id: i64; name: string; kids: i64[] }};
declare function node(n: Node): Node;
declare function row(n: Row): Row;
export function f(k: i64): i64 {{ {body} }}
"
    );
    compile(&src)
        .unwrap_or_else(|e| panic!("{body}: {e}"))
        .wasm
        .len()
}

#[test]
fn one_tree_is_one_type_however_it_is_written() {
    let named = crosses(
        "type Box = { w: f64 };\ntype Node = { size: Box; kids: Node[]; up: Node | null };",
        "Node",
    );
    let Wit::Tree(t) = &named else {
        panic!("{named:?} holds itself");
    };
    assert_eq!(t.defs().len(), 1, "only what is on the way round");
    for (types, of) in [
        (
            "type Item = { size: { w: f64 }; kids: Item[]; up: Item | null };",
            "Item",
        ),
        (
            "type Item<T> = { size: T; kids: Item<T>[]; up: Item<T> | null };",
            "Item<{ w: f64 }>",
        ),
        (
            "type A = { size: { w: f64 }; kids: B[]; up: A | null };\ntype B = { size: { w: f64 }; kids: A[]; up: B | null };",
            "A",
        ),
        (
            "type Item = { size: { w: f64 }; kids: Item[]; up: Item | null };",
            "{ size: { w: f64 }; kids: Item[]; up: Item | null }",
        ),
    ] {
        assert_eq!(crosses(types, of), named, "{types}");
    }
    let other = crosses(
        "type Node = { size: { w: f64 }; kids: Node[]; up: Node[] | null };",
        "Node",
    );
    assert_ne!(other, named);
}

#[test]
fn a_union_is_one_type_in_any_order() {
    let one = crosses("", "string | i64 | null | boolean");
    assert_eq!(crosses("", "boolean | null | i64 | string"), one);
    assert_ne!(crosses("", "boolean | null | f64 | string"), one);
}

#[test]
fn a_type_that_no_program_can_cross_is_one_error() {
    for (types, of, rule) in [
        (
            "type Node = { kids: Node[]; at: unknown };",
            "Node",
            "no-unknown-across",
        ),
        (
            "type Node = { kids: Node[]; at: RegExp };",
            "Node",
            "stays-in-program",
        ),
        (
            "class Node { kids: Node[] = []; }",
            "Node",
            "no-classes-across",
        ),
        ("type Many = string | Many[];", "Many", "type-depth"),
    ] {
        let src = format!("{types}\nexport function f(x: {of}): i64 {{ return 1; }}\n");
        let e = compile(&src).err().unwrap_or_else(|| panic!("{src}"));
        let rules: Vec<_> = e.all().map(|e| e.rule).collect();
        assert_eq!(rules, [Some(rule)], "{e}");
    }
}

#[test]
fn only_a_program_that_sends_a_tree_holds_the_code_for_one() {
    let used = "const n: Node = { id: k, name: \"\", kids: [] }; n.kids.push(n); return n.id;";
    let (rows, trees) = (
        size("return row({ id: k, name: \"\", kids: [] }).id;"),
        size("return node({ id: k, name: \"\", kids: [] }).id;"),
    );
    assert!(size(used) < rows, "a tree that stays needs nothing");
    assert!(trees < rows + 600, "{trees} bytes next to {rows}");
}
