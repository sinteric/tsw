const HEAD: &str = "type Color = { r: i64; g: i64 };
type Row = { id: i64; tags: string[] };
type Tree = { name: string; kids: Tree[] };
const WHITE: Color = { r: 9, g: 8 };
const ALL: Color[] = [WHITE, { r: 1, g: 2 }];
const ROWS: Row[] = [{ id: 1, tags: [\"a\"] }];
const TREE: Tree = { name: \"a\", kids: [] };
";

fn told(body: &str) -> Vec<String> {
    match tsw::compile(&format!("{HEAD}{body}\n")) {
        Ok(_) => vec![],
        Err(e) => e
            .all()
            .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
            .collect(),
    }
}

fn taken(body: &str) {
    assert_eq!(told(body), Vec::<String>::new(), "{body}");
}

fn refused(body: &str, says: &[&str]) {
    let all = told(body);
    let fits = all.len() == says.len() && all.iter().zip(says).all(|(e, s)| e.contains(s));
    assert!(fits, "{body}: {all:#?}");
}

#[test]
fn a_function_that_only_reads_takes_a_constant() {
    for body in [
        "function light(c: Color): i64 { return c.r + c.g; }\nexport function f(): i64 { return light(WHITE); }",
        "function light(c: Color) { return c.r; }\nfunction two(c: Color) { return light(c) + light(c); }\nexport function f(): i64 { return two(WHITE); }",
        "function best(rows: Row[]): Row | null { let out: Row | null = null; for (const r of rows) if (r.id > 0) out = r; return out; }\nexport function f(): i64 { return best(ROWS)?.id ?? 0; }",
        "function some(rows: Row[]): Row[] { const out: Row[] = []; for (const r of rows) out.push(r); return out; }\nexport function f(): i64 { const own = some(ROWS); own.pop(); return own.length; }",
        "function by(rows: Row[]): Map<i64, Row[]> { const out = new Map<i64, Row[]>(); for (const r of rows) out.set(r.id, [r]); return out; }\nexport function f(): i64 { return by(ROWS).size; }",
        "function count(rows: Row[]): i64 { return rows.length; }\nexport function f(n: i64): i64 { const by = new Map([[1, ROWS[0]!]]); return count([...ROWS]) + count([ROWS[0]!]) + count([...by.values()]) + count(n > 1 ? ROWS : []); }",
        "function last(a: Color, b: Color, n: i64): Color { let c = a; if (n > 1) c = b; return c; }\nexport function f(n: i64): i64 { const mine: Color = { r: n, g: n }; return last(mine, WHITE, n).r + last(WHITE, mine, n).g; }",
        "type Bag = { n: i64; at: { x: i64; y: i64 } };\nconst BAGS: { n: i64; at: { x: i64; y: i64 } }[] = [{ n: 1, at: { x: 1, y: 2 } }];\nfunction some(xs: { n: i64; at: { x: i64; y: i64 } }[]): { n: i64; at: { x: i64; y: i64 } }[] { const out: { n: i64; at: { x: i64; y: i64 } }[] = []; for (const x of xs) out.push(x); return out; }\nexport function f(): i64 { return some(BAGS).length; }",
        "class Pen { r: i64; constructor(c: Color) { this.r = c.r; } add(c: Color): void { this.r += c.g; } }\nexport function f(): i64 { const p = new Pen(WHITE); p.add(WHITE); return p.r; }",
        "function sum(...all: Color[]): i64 { return all.length; }\nexport function f(): i64 { return sum(WHITE, ...ALL); }",
        "function red(c: Color): i64 { return c.r; }\nexport function f(): i64 { return ALL.map(red).length + ALL.map((c: Color) => c.g).length; }",
        "function run(f: (c: Readonly<Color>) => i64): i64 { return f(WHITE); }\nfunction red(c: Color): i64 { return c.r; }\nexport function f(): i64 { return run(red) + run((c: Color) => c.g); }",
        "function id<T extends { r: i64 }>(x: T): i64 { return x.r; }\nexport function f(): i64 { return id(WHITE); }",
        "export function f(): i64 { const g = (c: Color): i64 => c.r; return g(WHITE) + ALL.map(g).length; }",
        "export function f(): i64 { function count(t: Tree): i64 { return t.kids.map(count).length; } return count(TREE) + TREE.kids.map(count).length; }",
        "export function f(): i64 { const n = (t: Tree): i64 => 1; function up(t: Tree, k: i64): i64 { return k > 0 ? down(TREE, k - 1) : n(t); } function down(t: Tree, k: i64): i64 { return k > 0 ? up(TREE, k - 1) : n(t); } return up(TREE, 3); }",
        "async function g(c: Color): Promise<i64> { return c.r; }\nexport async function f(): Promise<i64> { const h = async (c: Color): Promise<i64> => c.g; return (await g(WHITE)) + (await h(WHITE)); }",
        "function* walk(rows: Row[]): Generator<Row> { for (const r of rows) yield r; }\nexport function f(): i64 { let n = 0; for (const r of walk(ROWS)) n += r.id; const all = [...walk(ROWS)]; all.pop(); return n + (walk(ROWS).next().value?.id ?? 0); }",
        "function by(rows: Row[]): Map<i64, Row> { return new Map(rows.map((r) => [r.id, r])); }\nexport function f(): i64 { const m = by(ROWS); m.set(9, { id: 9, tags: [] }); for (const [k, r] of m) m.set(k + r.id, { id: k, tags: [] }); m.delete(1); return m.get(9)!.id + m.size; }",
    ] {
        taken(body);
    }
}

#[test]
fn a_function_that_changes_or_keeps_it_is_refused_at_the_call() {
    for (body, says) in [
        (
            "function dim(c: Color): void { c.r = 0; }\nexport function f(): void { dim(WHITE); }",
            "readonly-value: expected Color, got Readonly<Color>: `dim` does more than read it, at 8:32; copy it, `{ ...WHITE }`, or declare that place as Readonly<Color>",
        ),
        (
            "function dim(c: Color): void { c.r = 0; }\nfunction two(c: Color): void {\ndim(c); }\nexport function f(): void { two(WHITE); }",
            "`two` does more than read it, at 10:5",
        ),
        (
            "function add(xs: Color[]): void { xs.push({ r: 1, g: 1 }); }\nexport function f(): void { add(ALL); }",
            "`add` does more than read it, at 8:35; copy it, `ALL.map(r => ({ ...r }))`",
        ),
        (
            "function keep(xs: Color[], c: Color): void { xs.push(c); }\nexport function f(): void { const xs: Color[] = []; keep(xs, WHITE); }",
            "`keep` does more than read it, at 8:54",
        ),
        (
            "function put(xs: Color[], c: Color): Color[] { xs.push(c); return xs; }\nexport function f(): void { const xs: Color[] = []; put(xs, WHITE)[0]!.r = 1; }",
            "`put` does more than read it, at 8:56",
        ),
        (
            "class Pen { c: Color; constructor(c: Color) { this.c = c; } }\nexport function f(): i64 { return new Pen(WHITE).c.r; }",
            "`new Pen` does more than read it, at 8:56",
        ),
        (
            "function inner(row: Row): void { row.tags.push(\"b\"); }\nexport function f(): void { inner(ROWS[0]!); }",
            "`inner` does more than read it, at 8:34",
        ),
        (
            "function giver(c: Color): () => Color { return () => c; }\nexport function f(): i64 { return giver(WHITE)().r; }",
            "`giver` does more than read it",
        ),
        (
            "function red(c: Color): i64 { c.r = 1; return 1; }\nexport function f(): i64 { return ALL.map(red).length; }",
            "type-mismatch: `red` takes Color, but this method passes Readonly<Color>: `red` does more than read it, at 8:31; write Readonly<Color>",
        ),
        (
            "export function f(): void { const dim = (c: Color): void => { c.r = 0; }; dim(WHITE); }",
            "`dim` does more than read it, at 8:63",
        ),
        (
            "export function f(): void { function cut(t: Tree): void { t.name = \"\"; for (const k of t.kids) cut(k); } cut(TREE); }",
            "`cut` does more than read it, at 8:59; copy it into a new value, or declare that place as Readonly<Tree>",
        ),
        (
            "export function f(): i64 { function a(t: Tree, n: i64): i64 { return n > 0 ? b(t, n - 1) : 0; } function b(t: Tree, n: i64): i64 { t.name = \"\"; return a(t, n); } return a(TREE, 1); }",
            "`a` does more than read it",
        ),
    ] {
        refused(body, &[says]);
    }
}

#[test]
fn functions_that_call_each_other_are_read_together() {
    let two = |odd: &str| {
        format!(
            "function even(c: Color, n: i64): boolean {{ return n === 0 || odd(c, n - 1); }}\nfunction odd(c: Color, n: i64): boolean {{ {odd}return n !== 0 && even(c, n - 1); }}\nexport function f(): boolean {{ return even(WHITE, 4); }}\nexport function g(): boolean {{ return odd(WHITE, 4); }}"
        )
    };
    taken(&two(""));
    refused(
        &two("c.r = 1; "),
        &[
            "`even` does more than read it, at 8:66",
            "`odd` does more than read it, at 9:43",
        ],
    );
}

#[test]
fn what_comes_back_of_a_constant_stays_readonly() {
    let same = "function same(c: Color): Color { return c; }\n";
    refused(
        &format!("{same}export function f(): void {{ const c = same(WHITE); c.r = 1; }}"),
        &["readonly-no-change: `c` is Readonly<Color>, because it holds `same(WHITE)` itself"],
    );
    taken(&format!(
        "{same}export function f(): i64 {{ const mine: Color = {{ r: 1, g: 1 }}; const c = same(mine); c.r = 2; return mine.r; }}"
    ));
    refused(
        "function all(rows: Row[]): Row[] { const out: Row[] = []; for (const r of rows) out.push(r); return out; }\nexport function f(): void { const xs = all(ROWS); xs.push({ id: 1, tags: [] }); xs[0]!.id = 2; }",
        &["readonly-no-change: `xs[0]!` is Readonly<Row>"],
    );
    for (made, use_it, says) in [
        (
            "const g = walk(ROWS);",
            "for (const r of g) r.id = 1;",
            "`r` is Readonly<Row>",
        ),
        (
            "const g: Generator<Row> = walk(ROWS);",
            "",
            "expected Generator<Row>, got Generator<Readonly<Row>>: its parts are readonly",
        ),
        (
            "const m = by(ROWS);",
            "m.get(1)!.id = 2;",
            "`m.get(1)!` is Readonly<Row>",
        ),
        (
            "const m = by(ROWS);",
            "m.forEach((r) => { r.id = 2; });",
            "`r` is Readonly<Row>",
        ),
        (
            "const m = by(ROWS);",
            "for (const [, r] of m) r.id = 2;",
            "`r` is Readonly<Row>",
        ),
        (
            "const m = by(ROWS);",
            "const [first] = m.values(); if (first) first.id = 2;",
            "`first` is Readonly<Row>",
        ),
        (
            "const m: Map<i64, Row> = by(ROWS);",
            "",
            "expected Map<i64, Row>, got Map<i64, Readonly<Row>>: its parts are readonly",
        ),
        (
            "const m = by(ROWS);",
            "take(m);",
            "expected Map<i64, Row>, got Map<i64, Readonly<Row>>: `take` does more than read it, at 10:41",
        ),
    ] {
        refused(
            &format!(
                "function* walk(rows: Row[]): Generator<Row> {{ for (const r of rows) yield r; }}\nfunction by(rows: Row[]): Map<i64, Row> {{ return new Map(rows.map((r) => [r.id, r])); }}\nfunction take(m: Map<i64, Row>): void {{ m.get(1)!.id = 2; }}\nexport function f(): void {{ {made} {use_it} }}"
            ),
            &[says],
        );
    }
    taken(
        "function mix(a: Color, b: Color): Color { return { r: a.r, g: b.g }; }\nexport function f(): i64 { const c = mix(WHITE, WHITE); c.r = 2; return c.r; }",
    );
}

#[test]
fn a_function_whose_body_is_not_known_takes_no_constant() {
    let plain = "a readonly value cannot go where it could be changed";
    for body in [
        "function run(f: (c: Color) => i64): i64 { return f(WHITE); }\nexport function f(): i64 { return run((c) => c.r); }",
        "interface Pen { draw(c: Color): i64 }\nfunction run(p: Pen): i64 { return p.draw(WHITE); }\nexport function f(): i64 { return run({ draw: (c) => c.r }); }",
        "declare function paint(c: Color): void;\nexport function f(): void { paint(WHITE); }",
    ] {
        refused(body, &[plain]);
    }
}

#[test]
fn a_list_written_readonly_still_goes_only_where_the_type_says_so() {
    refused(
        "function size(xs: Color[]): i64 { return xs.length; }\nexport function f(xs: readonly Color[]): i64 { return size(xs); }",
        &[
            "got readonly Color[]: a readonly value cannot go where it could be changed; copy it, `[...xs]`",
        ],
    );
}

#[test]
fn an_error_in_a_function_is_not_told_again_where_it_is_called() {
    refused(
        "function bad(c: Color): i64 { return c.q; }\nfunction two(c: Color): i64 { return bad(c); }\nexport function f(): i64 { return bad(WHITE) + two(WHITE); }",
        &["known-field: Color has no field `q`"],
    );
}

#[test]
fn a_generic_that_changes_what_it_is_given_names_the_call() {
    refused(
        "function set<T extends { r: i64 }>(x: T): void { x.r = 1; }\nexport function f(): void { set(WHITE); }",
        &["readonly-no-change: in `set<Readonly<Color>>` called at 9:29: `x` is Readonly<Color>"],
    );
}

#[test]
fn a_function_read_once_more_is_written_once() {
    let size = |param: &str, given: &str| {
        let src = format!(
            "{HEAD}function pick<T>(xs: readonly T[]): T | null {{ return xs.length > 1 ? xs[1]! : null; }}\nfunction sum(xs: {param}): i64 {{ const red = (c: {given}): i64 => c.r; return (pick(xs)?.r ?? 0) + xs.map(red).length; }}\nexport function f(): i64 {{ return sum(ALL); }}\n"
        );
        let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{e}"));
        tsw::strip_sites(&out.wasm).len()
    };
    let written = size("readonly Readonly<Color>[]", "Readonly<Color>");
    assert_eq!(size("Color[]", "Color"), written);
}

#[test]
fn many_functions_inside_each_other_are_followed_in_time() {
    let one = |k: usize| {
        let next = if k == 39 {
            "c.r".to_owned()
        } else {
            let (a, b) = (k + 1, (k + 7) % 40);
            format!("f{a}(c, n) + f{a}(WHITE, n) + f{b}(c, n)")
        };
        format!("function f{k}(c: Color, n: i64): i64 {{ return n > 9 ? 0 : {next}; }}\n")
    };
    let all: String = (0..40).map(one).collect();
    let body = format!("export function f(): i64 {{\n{all}return f0(WHITE, 1); }}");
    let start = std::time::Instant::now();
    told(&body);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
