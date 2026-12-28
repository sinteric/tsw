fn first(src: &str) -> Option<tsw::CompileError> {
    tsw::compile(src).err()
}

fn good(src: &str) {
    if let Some(e) = first(src) {
        panic!("{e}: {src}");
    }
}

fn bad(src: &str, rule: &str, says: &str) -> tsw::CompileError {
    let e = first(src).unwrap_or_else(|| panic!("compiled: {src}"));
    assert_eq!(e.rule, Some(rule), "{e}: {src}");
    assert!(e.msg.contains(says), "{e}: {src}");
    e
}

#[test]
fn a_function_of_the_language_is_a_value() {
    for src in [
        "const F = { floor: Math.floor, pow: Math.pow } as const;
export function f(x: number): number { return F.floor(x) + F.pow(x, 2); }",
        "const F: Record<string, (x: number) => number> = { sqrt: Math.sqrt };
export function f(x: number): number { return F[\"sqrt\"]!(x); }",
        "const root = Math.sqrt;
export function f(x: number): number { return root(x); }",
        "export function f(xs: number[]): number[] { return xs.map(Math.round); }",
        "export function f(xs: i64[]): number[] { return xs.map(Math.sqrt); }",
        "export function f(xs: number[]): boolean { return xs.every(Number.isInteger); }",
        "export function f(xs: string[]): string[] { return xs.map(encodeURIComponent); }",
        "export function f(xs: string[]): (number | null)[] { return xs.map(parseF64); }",
        "export function f(x: number): number { return (x > 1 ? Math.sin : Math.cos)(x); }",
        "export function f(x: number): number { return (Math.floor)(x); }",
        "export function f(n: i64): i64 { const Math = { floor: (x: i64): i64 => x }; const g = Math.floor; return g(n); }",
    ] {
        good(src);
    }
}

#[test]
fn one_that_takes_any_count_is_written_with_its_values() {
    let src = "const F = { max: Math.max } as const;
export function f(x: number): number { return F.max(x, 2); }";
    let e = bad(
        src,
        "function-value-type",
        "`(...xs: number[]) => Math.max(...xs)`",
    );
    let fix = e.fix.as_ref().expect("the values are named");
    good(&fix.apply(src).expect("the fix fits"));
    for (value, says) in [
        ("xs.reduce(Math.min)", "`(a, b) => Math.min(a, b)`"),
        ("[\"1\"].map(parseI64)", "`(x) => parseI64(x)`"),
        ("xs.map(JSON.stringify)", "`(x) => JSON.stringify(x)`"),
        ("xs.forEach(console.log)", "`(x) => console.log(x)`"),
    ] {
        let src = format!("export function f(xs: number[]): void {{ const y = {value}; }}");
        bad(&src, "no-detached-method", says);
    }
    let src = "const T = { read: parseI64 };";
    bad(src, "no-detached-method", "`(x) => parseI64(x)`");
}

#[test]
fn flat_map_takes_one_value_or_a_list() {
    let within = |body: &str| {
        format!(
            "type Row = {{ id: i64; note?: string; tags: string[] }};
export function f(rows: Row[], n: i64): void {{ {body} }}"
        )
    };
    for body in [
        "const all: string[] = rows.flatMap((r) => r.note ?? []);",
        "const all: string[] = rows.flatMap((r) => (r.id > 1 ? r.tags : `${r.id}`));",
        "const all: i64[] = rows.flatMap((r) => { if (r.id > 1) return []; return r.id; });",
        "const all: number[] = rows.flatMap((r) => (r.id > 1 ? r.id : 0.5));",
        "const all: { id: i64; more?: i64 }[] = rows.flatMap((r) => ({ id: r.id }));",
        "const all: i64[][] = rows.flatMap((r) => [[r.id]]);",
        "const all = rows.flatMap((r) => r); all.push(rows[0]!);",
    ] {
        good(&within(body));
    }
    for (body, rule) in [
        (
            "rows.flatMap((r) => (r.id > 1 ? null : [r.id]));",
            "write-type-arguments",
        ),
        (
            "rows.flatMap((r) => (r.id > 1 ? [\"a\"] : r.id));",
            "type-mismatch",
        ),
        (
            "rows.flatMap((r): string => `${r.id}`);",
            "write-type-arguments",
        ),
        (
            "const all: string[] = rows.flatMap((r) => r.id);",
            "type-mismatch",
        ),
    ] {
        bad(&within(body), rule, "");
    }
    bad(
        "function g<T>(xs: T[]): T[] { return xs.flatMap((x) => x); }",
        "type-mismatch",
        "got T",
    );
}

#[test]
fn promise_all_takes_a_list_made_from_places() {
    let within = |list: &str| {
        format!(
            "declare function load(id: i64): Promise<i64>;
async function work(id: i64): Promise<i64> {{ return await load(id); }}
export async function f(n: i64, ids: i64[]): Promise<void> {{
  const again = async (): Promise<void> => {{ await load(n); }};
  await Promise.all({list});
}}"
        )
    };
    for list in [
        "Array.from({ length: n }, again)",
        "Array.from({ length: n }, (_, i) => work(i))",
        "Array.from({ length: n }, async (_, i) => { await work(i); })",
        "Array.from(ids, work)",
        "Array.from(new Set(ids), (id) => load(id))",
        "Array.from(new Map([[n, n]]), ([k, v]) => load(k + v))",
    ] {
        good(&within(list));
    }
    for (list, rule, says) in [
        (
            "Array.from({ length: n })",
            "promise-all",
            "no list of promises",
        ),
        (
            "Array.from({ length: n }, work)",
            "type-mismatch",
            "`work` is not",
        ),
        (
            "Array.from({ length: n }, (_, i) => i)",
            "promise-all",
            "begins no call",
        ),
        (
            "Array.from({ length: n }, (x, i) => work(x === null ? i : 0))",
            "new-array",
            "a new place holds nothing",
        ),
    ] {
        bad(&within(list), rule, says);
    }
}

#[test]
fn a_list_from_places_takes_the_name_of_a_function() {
    good(
        "function twice(_: unknown, i: i64): i64 { return i * 2; }
export function f(n: i64): i64[] { return Array.from({ length: n }, twice); }",
    );
    bad(
        "export function f(n: i64): void { const xs = Array.from({ length: n }); }",
        "new-array",
        "a function that gives each value",
    );
}
