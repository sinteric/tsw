use std::collections::HashMap;

const RUN: &str = "export function run(): i64 { return 0; }\n";

fn told(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{src}\n{RUN}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn refused(cases: &[(&str, &str, &str)]) {
    for (src, rule, says) in cases {
        let all = told(src);
        assert!(
            matches!(&all[..], [one] if one.contains(&format!(" {rule}: ")) && one.contains(says)),
            "{src}\n{all:#?}"
        );
    }
}

fn size(src: &str) -> usize {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}: {src}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn a_call_that_does_not_finish_is_told_with_its_line() {
    refused(&[
        (
            "function deep(n: i64): i64 { return n === 0 ? 0 : 1 + deep(n - 1); }\nconst A = deep(100000);",
            "constants-that-finish",
            "its calls nest more than 10,000 deep",
        ),
        (
            "function spin(): i64 {\n  let i = 0;\n  while (true) {\n    i = (i + 1) % 7;\n    if (i > 10) return i;\n  }\n}\nconst A = spin();",
            "constants-that-finish",
            "this takes too long, at 3:3",
        ),
        (
            "function big(): string[] {\n  const out: string[] = [];\n  let s = \"abcdefgh\";\n  for (let i = 0; i < 30; i++) { s = s + s; out.push(s); }\n  return out;\n}\nconst A = big().length;",
            "constants-that-finish",
            "more than 256 MiB of memory",
        ),
        (
            "const A = Array.from({ length: 1000000 }, (_, i) => i);",
            "constants-that-finish",
            "takes more than 4 MiB",
        ),
        (
            "function at(xs: i64[]): i64 {\n  return xs[5]!;\n}\nconst A = at([1]);",
            "constants-that-finish",
            "this stops, at 2:10: assertion failed",
        ),
        (
            "class Far extends Error {}\nfunction go(): i64 {\n  throw new Far(\"no\");\n}\nconst A = go();",
            "constants-that-finish",
            "this throws an error, at 3:3: Error: no",
        ),
        (
            "const A = 9223372036854775807 + 1;",
            "constants-that-finish",
            "1:11: integer overflow",
        ),
    ]);
}

#[test]
fn a_call_has_no_host() {
    let ask = "declare function ask(n: i64): i64;\n";
    refused(&[
        (
            &format!("{ask}const A = ask(1);"),
            "constants-without-host",
            "asks the host for `ask`, at 2:11",
        ),
        (
            &format!("{ask}const f = (n: i64): i64 => ask(n);\nconst A = [1].map(f);"),
            "constants-without-host",
            "asks the host for `ask`, at 2:28",
        ),
        (
            "const A = [1].map((x) => { console.log(`${x}`); return x; });",
            "constants-without-host",
            "`console.log`",
        ),
        (
            "const A = Temporal.Now.instant();",
            "constants-without-host",
            "`Temporal.now`",
        ),
        (
            "declare class Doc { size(): i64; }\ndeclare function open(): Doc;\nconst A = open();",
            "constants-without-host",
            "this comes from the host",
        ),
    ]);
}

#[test]
fn a_constant_uses_what_stands_above_it() {
    let list = "const LATE = [1, 2];";
    refused(&[
        (
            &format!("const A = total();\n{list}\nfunction total(): i64 {{ return LATE.length; }}"),
            "constants-above",
            "at 2:7: move `A` below it",
        ),
        (
            "const A = once(2);\nconst once = (n: i64): i64 => n;",
            "constants-above",
            "`once` is declared further down",
        ),
        (
            "const A = again();\nfunction again(): i64 { return A + 1; }",
            "constants-above",
            "`A` needs its own value",
        ),
    ]);
    assert_eq!(
        told("const A = total();\nconst LATE = 5;\nfunction total(): i64 { return LATE; }"),
        [""; 0]
    );
    assert_eq!(
        told(&format!(
            "{list}\nconst A = total();\nfunction total(): i64 {{ return LATE.length; }}"
        )),
        [""; 0]
    );
}

#[test]
fn a_value_that_changes_by_itself_does_not_stay() {
    let up = "function* up(n: i64): Generator<i64> { for (let i = 0; i < n; i++) yield i; }\n";
    let store = "function store(rows: i64[]) {\n  return { add: (r: i64) => { rows.push(r); }, size: () => rows.length };\n}\n";
    let tally = "class Tally { n: i64 = 0; add(): i64 { this.n += 1; return this.n; } }\n";
    refused(&[
        (
            "function counter(): () => i64 {\n  let n = 0;\n  return () => { n += 1; return n; };\n}\nconst A = counter();",
            "constants-that-stay",
            "at 3:18, and a constant never changes: call `counter()` inside a function",
        ),
        (
            &format!("{store}const A = store([]);"),
            "constants-that-stay",
            "call `store([])` inside a function",
        ),
        (
            "function first(xs: i64[][]): () => i64[] { return () => xs[0]!; }\nconst A = first([[1]]);",
            "constants-that-stay",
            "hands it out to be changed",
        ),
        (
            &format!("{up}const A = up(3);"),
            "constants-that-stay",
            "holds a generator",
        ),
        (
            "const A = [1, 2].values();",
            "constants-that-stay",
            "holds a walk",
        ),
        (
            &format!("{tally}const A: unknown = new Tally();"),
            "constants-that-stay",
            "an object of the class `Tally` as an `unknown`",
        ),
        (
            &format!(
                "{tally}function two(): {{ a: Tally; b: unknown }} {{ const t = new Tally(); return {{ a: t, b: t }}; }}\nconst A = two();"
            ),
            "constants-that-stay",
            "an object of the class `Tally` as an `unknown`",
        ),
    ]);
    let one = "function one(k: i64): string | Tally { return k > 0 ? new Tally() : \"no\"; }";
    assert_eq!(told(&format!("{tally}{one}\nconst A = one(1);")), [""; 0]);
    let read = "function finder(rows: i64[]): (n: i64) => boolean {\n  const all = new Set(rows);\n  return (n) => all.has(n);\n}\nconst A = finder([1, 2]);";
    assert_eq!(told(read), [""; 0]);
}

#[test]
fn a_method_that_only_reads_runs_on_a_constant() {
    let point = "class Point {
  constructor(public x: i64) {}
  get twice(): i64 { return this.x * 2; }
  plus(o: Point): Point { return new Point(this.x + o.x); }
  move(by: i64): void { this.x += by; }
}
const HOME = new Point(1);
";
    let within = |body: &str| told(&format!("{point}function go(): i64 {{ {body} }}"));
    assert_eq!(
        within("return HOME.plus(HOME).twice + HOME.twice;"),
        [""; 0]
    );
    let all = within("HOME.move(1); return HOME.x;");
    assert!(
        matches!(&all[..], [one] if one.contains(" readonly-no-change: ") && one.contains("at 5:")),
        "{all:?}"
    );
}

#[test]
fn a_module_holds_the_value_and_not_the_way_to_it() {
    let run = "export function run(k: i64): i64 { return PRIMES[k] ?? 0; }";
    let made = "function primes(n: i64): i64[] {
  const out: i64[] = [];
  for (let i = 2; i < n; i++) if (out.every((p) => i % p !== 0)) out.push(i);
  return out;
}
const PRIMES = primes(30);
";
    let written = "const PRIMES = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29];\n";
    assert_eq!(
        size(&format!("{made}{run}")),
        size(&format!("{written}{run}"))
    );
}

#[test]
fn an_error_names_the_file_of_the_call_and_the_file_of_the_stop() {
    let files: HashMap<&str, &str> = HashMap::from([
        (
            "main.ts",
            "import { share } from \"./share.ts\";\nconst EACH = share(12, 0);\nexport function run(): i64 { return EACH; }\n",
        ),
        (
            "share.ts",
            "export function share(of: i64, parts: i64): i64 {\n  return idiv(of, parts);\n}\n",
        ),
    ]);
    let read = |path: &str| files.get(path).map(|s| (*s).to_owned());
    let Err(e) = tsw::compile_files("main.ts", &read) else {
        panic!("compiles");
    };
    assert_eq!(e.rule, Some("constants-that-finish"));
    assert_eq!((e.file.as_deref(), e.line, e.col), (Some("main.ts"), 2, 7));
    assert!(e.msg.contains("division by zero"), "{}", e.msg);
    assert!(e.msg.contains("share.ts"), "{}", e.msg);
}
