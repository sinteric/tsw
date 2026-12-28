fn told(line: &str) -> Vec<String> {
    let src = format!(
        "export function run(n: i64): i64 {{
  const t: [i64, i64] = [n, 2];
  const xs = [n, 2];
  {line}
  return 1;
}}
"
    );
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn fixed(line: &str) -> String {
    let src = format!(
        "function made(): i64[] {{ return [1, 2]; }}
export function run(n: i64): i64 {{
  const t: [i64, i64] = [n, 2];
  const xs = [n, 2];
  {line}
  return t[0] + xs.length;
}}
"
    );
    let e = tsw::compile(&src).err().expect("the program is refused");
    let fix = e.fix.unwrap_or_else(|| panic!("no fix: {}", e.msg));
    let after = fix.apply(&src).expect("the fix is in the text");
    if let Err(e) = tsw::compile(&after) {
        panic!("{e}\n{after}");
    }
    after.lines().nth(4).expect("the line").trim().to_owned()
}

#[test]
fn what_a_tuple_refuses_as_a_list() {
    for (line, says) in [
        (
            "t.push(3);",
            "tuple-values: `push` changes how many values there are, and [i64, i64] always has the same number: make it a list, `T[]`",
        ),
        (
            "t.sort((a, b) => a - b);",
            "tuple-values: `sort` changes a list in place, and in [i64, i64] each value keeps its own place: change a copy, `[...t].sort(...)`",
        ),
        (
            "const last = t.findLast((x) => x > 1);",
            "tuple-values: this goes over a list, and a tuple is kept in another form: copy it first, `[...t].findLast(...)`",
        ),
        (
            "t[n] = 4;",
            "tuple-index: [i64, i64] is a tuple, and each of its values has its own type: set one with a number written in place, `t[0] = x`",
        ),
        (
            "const [a, b, ...rest] = t;",
            "destructure-names: [i64, i64] has no value left for `...`",
        ),
        (
            "const list: i64[] = t;",
            "type-mismatch: expected i64[], got [i64, i64] (a tuple is kept in another form than a list: copy it, `[...t]`)",
        ),
        (
            "const pair = xs as [i64, i64];",
            "as-checks-one-value: a list is kept in another form than [i64, i64], so this makes a new one, and a change of one would not be seen in the other: copy it, `[...xs]`",
        ),
        (
            "const pair = xs.map((x) => x) as [i64, string];",
            "type-mismatch: expected string, got i64",
        ),
        (
            "const at: i64 = t[n];",
            "index-is-nullable: expected i64, got i64 | null (check `!== null` first, or use `??`, or `t[n]!` when it is always there, which stops the program if it is not)",
        ),
        (
            "const all = [\"a\", [\"b\"]].flat();",
            "known-method: `flat` takes a list whose elements are all lists, and these are string | string[]: `flatMap((x) => x)` puts each element in, or what it holds",
        ),
    ] {
        assert_eq!(told(line), [says], "{line}");
    }
}

#[test]
fn a_fix_copies_what_is_kept_in_another_form() {
    for (line, after) in [
        (
            "const list: readonly i64[] = t;",
            "const list: readonly i64[] = [...t];",
        ),
        (
            "for (const [i, x] of t.entries()) xs[i] = x;",
            "for (const [i, x] of [...t].entries()) xs[i] = x;",
        ),
        (
            "const more = Array.from(t, (x) => x + 1);",
            "const more = Array.from([...t], (x) => x + 1);",
        ),
        (
            "const pair = made() as [i64, i64];",
            "const pair = [...made()] as [i64, i64];",
        ),
        (
            "const pair = xs.reverse() as [i64, i64];",
            "const pair = [...xs.reverse()] as [i64, i64];",
        ),
        ("const at: i64 = t[n];", "const at: i64 = t[n]!;"),
        (
            "const all = [\"a\", [\"b\"]].flat();",
            "const all = [\"a\", [\"b\"]].flatMap((x) => x);",
        ),
    ] {
        assert_eq!(fixed(line), after, "{line}");
    }
}

#[test]
fn a_new_list_is_given_as_a_tuple() {
    for list in [
        "xs.map((x) => x + 1)",
        "[...xs]",
        "xs.filter((x) => x > 0).reverse()",
        "xs.concat([1]).sort((a, b) => a - b)",
        "xs.slice(0, 2)",
        "Array.from(xs, (x) => x)",
        "new Array(2).fill(n)",
    ] {
        let line = format!("const pair = {list} as [i64, i64]; pair[0] += 1;");
        assert_eq!(told(&line), [""; 0], "{list}");
    }
}

#[test]
fn a_number_in_a_new_map_is_a_number_only_where_it_must_be() {
    for line in [
        "const m = new Map([[\"a\", 0]]); m.set(\"b\", n); const x: i64 = m.get(\"a\") ?? 0;",
        "const m = new Map([[\"a\", 0]]); m.set(\"b\", 0.5); const x: number = m.get(\"a\") ?? 0;",
        "const s = new Set([1]); s.add(n); const x: i64[] = [...s];",
        "const s = new Set([1]); s.add(n / 2); const x: number[] = [...s];",
    ] {
        assert_eq!(told(line), [""; 0], "{line}");
    }
    let all = told("const m = new Map<string, i64>([[\"a\", 0]]); m.set(\"b\", 0.5);");
    assert_eq!(all, ["number-in-range: 0.5 is not an i64"]);
}
