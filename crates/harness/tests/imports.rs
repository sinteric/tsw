use harness::{Checker, folders};

type Files = &'static [(&'static str, &'static str)];

const PROGRAMS: &[(&str, Files)] = &[
    (
        "function from another file",
        &[
            (
                "main.ts",
                "import { double } from \"./math.ts\";\n\nexport function f(n: i64): i64 {\n  return double(n) + 1;\n}\n",
            ),
            (
                "math.ts",
                "export function double(n: i64): i64 {\n  return n * 2;\n}\n",
            ),
        ],
    ),
    (
        "types, classes and constants",
        &[
            (
                "main.ts",
                "import { type Row, Counter, LIMIT, makeRow } from \"./model.ts\";\n\nexport function f(n: i64): i64 {\n  const c = new Counter();\n  const r: Row = makeRow(n);\n  c.add(r.id);\n  c.add(LIMIT);\n  return c.n;\n}\n",
            ),
            (
                "model.ts",
                "export type Row = { id: i64; name: string };\n\nexport const LIMIT: i64 = 7;\n\nexport class Counter {\n  n: i64 = 0;\n  add(k: i64): void {\n    this.n = this.n + k;\n  }\n}\n\nexport function makeRow(id: i64): Row {\n  return { id, name: `row ${id}` };\n}\n",
            ),
        ],
    ),
    (
        "a chain across folders",
        &[
            (
                "app/main.ts",
                "import { label } from \"./text/label.ts\";\n\nexport function f(n: i64): string {\n  return label(n);\n}\n",
            ),
            (
                "app/text/label.ts",
                "import { clamp } from \"../../util/num.ts\";\nimport { PREFIX } from \"../../util/text.ts\";\n\nexport function label(n: i64): string {\n  return `${PREFIX}${clamp(n)}`;\n}\n",
            ),
            (
                "util/num.ts",
                "import { HI } from \"./text.ts\";\n\nexport function clamp(n: i64): i64 {\n  return n > HI ? HI : n;\n}\n",
            ),
            (
                "util/text.ts",
                "export const HI: i64 = 10;\nexport const PREFIX = \"n=\";\n",
            ),
        ],
    ),
    (
        "constants across files in order",
        &[
            (
                "main.ts",
                "import { RANGE } from \"./b.ts\";\nimport type { Range } from \"./a.ts\";\n\nexport function f(n: i64): i64 {\n  const r: Readonly<Range> = RANGE;\n  return n < r.lo ? RANGE.lo : n > RANGE.hi ? RANGE.hi : n;\n}\n",
            ),
            (
                "b.ts",
                "import { BASE, type Range } from \"./a.ts\";\n\nexport const RANGE: Range = { lo: -BASE, hi: BASE * 2 };\n",
            ),
            (
                "a.ts",
                "export type Range = { lo: i64; hi: i64 };\nexport const BASE: i64 = 5;\n",
            ),
        ],
    ),
    (
        "generic function and host function from a library",
        &[
            (
                "main.ts",
                "import { pick, getNum } from \"./lib.ts\";\n\nexport function f(n: i64): i64 {\n  return pick(n > 2, getNum(n), 0);\n}\n",
            ),
            (
                "lib.ts",
                "export declare function getNum(k: i64): i64;\n\nexport function pick<T>(c: boolean, a: T, b: T): T {\n  return c ? a : b;\n}\n",
            ),
        ],
    ),
    (
        "one file imported by two",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nimport { b } from \"./b.ts\";\n\nexport function f(n: i64): i64 {\n  return a(n) + b(n);\n}\n",
            ),
            (
                "a.ts",
                "import { one } from \"./one.ts\";\n\nexport function a(n: i64): i64 {\n  return n + one();\n}\n",
            ),
            (
                "b.ts",
                "import { one } from \"./one.ts\";\n\nexport function b(n: i64): i64 {\n  return n * one();\n}\n",
            ),
            ("one.ts", "export function one(): i64 {\n  return 1;\n}\n"),
        ],
    ),
    (
        "decimal literals in a library",
        &[
            (
                "main.ts",
                "import { scale } from \"./f.ts\";\n\nexport function f(x: number): number {\n  return scale(x) + 0.5;\n}\n",
            ),
            (
                "f.ts",
                "export const RATE: number = 2;\n\nexport function scale(x: number): number {\n  return x * RATE + 1;\n}\n",
            ),
        ],
    ),
];

#[test]
fn programs_in_files_match_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, files) in PROGRAMS {
        if let Err(m) = c.check_files(files) {
            panic!("{name}: {m}");
        }
    }
}

#[test]
fn programs_in_folders_match_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for p in folders() {
        let files: Vec<(&str, &str)> = p
            .files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        match c.check_files(&files) {
            Ok(r) => assert!(r.calls > r.traps * 2, "{}: most calls stop", p.name),
            Err(m) => panic!("{}: {m}", p.name),
        }
    }
}

fn reject(files: &[(&str, &str)]) -> tsw::CompileError {
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, s)| (*s).to_owned())
    };
    match tsw::compile_files(files[0].0, &read) {
        Ok(_) => panic!("compiled"),
        Err(e) => e,
    }
}

const ERRORS: &[(&str, Files, &str)] = &[
    (
        "cycle",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
            ),
            (
                "a.ts",
                "import { b } from \"./b.ts\";\nexport function a(): i64 {\n  return b();\n}\n",
            ),
            (
                "b.ts",
                "import { a } from \"./a.ts\";\nexport function b(): i64 {\n  return 1;\n}\n",
            ),
        ],
        "b.ts:1:19: imports go in a circle: a.ts -> b.ts -> a.ts. Move what both files need into a file that neither imports [no-import-cycles]",
    ),
    (
        "missing file",
        &[(
            "main.ts",
            "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
        )],
        "main.ts:1:19: no file `a.ts` [import-from-files]",
    ),
    (
        "package import",
        &[(
            "main.ts",
            "import { a } from \"lodash\";\nexport function f(): i64 {\n  return 1;\n}\n",
        )],
        "main.ts:1:19: `lodash` is not a file of this program: import from a path that starts with `./` or `../` [import-from-files]",
    ),
    (
        "outside the folder",
        &[(
            "main.ts",
            "import { a } from \"../a.ts\";\nexport function f(): i64 {\n  return 1;\n}\n",
        )],
        "main.ts:1:19: `../a.ts` leaves the program's folder: import only files of this program [import-from-files]",
    ),
    (
        "default import",
        &[
            (
                "main.ts",
                "import a from \"./a.ts\";\nexport function f(): i64 {\n  return 1;\n}\n",
            ),
            ("a.ts", ""),
        ],
        "main.ts:1:8: a file has no default export here: import its names, as in `import { f } from \"./f.ts\"`, or all of them, `import * as f from \"./f.ts\"` [named-imports]",
    ),
    (
        "side effect import",
        &[
            (
                "main.ts",
                "import \"./a.ts\";\nexport function f(): i64 {\n  return 1;\n}\n",
            ),
            ("a.ts", ""),
        ],
        "main.ts:1:1: a file is imported for its names, as in `import { f } from \"./f.ts\"`: files have no effects to run [named-imports]",
    ),
    (
        "dynamic import",
        &[(
            "main.ts",
            "export async function f(): Promise<i64> {\n  await import(\"./a.ts\");\n  return 1;\n}\n",
        )],
        "main.ts:2:9: files are imported at the top, as in `import { f } from \"./f.ts\"`, not by `import()` [named-imports]",
    ),
    (
        "export list",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
            ),
            (
                "a.ts",
                "function a(): i64 {\n  return 1;\n}\nexport { a };\n",
            ),
        ],
        "a.ts:4:1: write `export` on the declaration itself, as in `export function f() {}`: export lists and `export default` are not supported [export-on-declarations]",
    ),
    (
        "not exported",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
            ),
            ("a.ts", "function a(): i64 {\n  return 1;\n}\n"),
        ],
        "a.ts:1:10: `a` is imported by main.ts but not exported: write `export` before it [known-export]",
    ),
    (
        "no such name",
        &[
            (
                "main.ts",
                "import { z } from \"./a.ts\";\nexport function f(): i64 {\n  return z();\n}\n",
            ),
            ("a.ts", "export function a(): i64 {\n  return 1;\n}\n"),
        ],
        "main.ts:1:10: a.ts has no `z` [known-export]",
    ),
    (
        "used without import",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a() + b();\n}\n",
            ),
            (
                "a.ts",
                "export function a(): i64 {\n  return 1;\n}\nexport function b(): i64 {\n  return 2;\n}\n",
            ),
        ],
        "main.ts:3:16: `b` is declared in a.ts: import it with `import { b } from \"./a.ts\"` [import-what-you-use]",
    ),
    (
        "variable in a library",
        &[
            (
                "main.ts",
                "import { total } from \"./state.ts\";\nexport function f(): i64 {\n  return total;\n}\n",
            ),
            ("state.ts", "export let total: i64 = 0;\n"),
        ],
        "state.ts:1:8: a variable outside functions does not survive the call: pass the value in and return the new one, or make it a `const` [no-module-variables]",
    ),
    (
        "compile error inside a library",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
            ),
            (
                "a.ts",
                "export function a(): i64 {\n  let x: i64 = 1;\n  return x / 2;\n}\n",
            ),
        ],
        "",
    ),
    (
        "a file as a value",
        &[
            (
                "main.ts",
                "import * as m from \"./a.ts\";\nexport function f(): i64 {\n  const x = m;\n  return 1;\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:13: `m` stands for a file, not for a value: name what you use from it, as in `m.f` [file-is-no-value]",
    ),
    (
        "a name that a file lacks",
        &[
            (
                "main.ts",
                "import * as m from \"./a.ts\";\nexport function f(): i64 {\n  return m.z(1);\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:12: a.ts has no `z` [known-export]",
    ),
    (
        "a name of a file under a local one",
        &[
            (
                "main.ts",
                "import * as m from \"./a.ts\";\nexport function f(a: string): i64 {\n  return m.a(a);\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:14: expected i64, got string [type-mismatch]",
    ),
    (
        "a type of a file under a local one",
        &[
            (
                "main.ts",
                "import * as m from \"./a.ts\";\nexport function f(Row: i64): i64 {\n  const r: m.Row = { id: Row, x: 1 };\n  return r.id;\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:31: m.Row has no field `x` [known-field]",
    ),
    (
        "a type import used as a value",
        &[
            (
                "main.ts",
                "import type * as m from \"./a.ts\";\nexport function f(): i64 {\n  return m.a(1);\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:10: `m` is imported for its type only: import it without `type` [import-what-you-use]",
    ),
    (
        "exported again twice",
        &[
            (
                "main.ts",
                "export { a } from \"./a.ts\";\nexport { a } from \"./a.ts\";\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:2:10: `a` is exported twice: keep one of the two, or give this one another name, `a as other` [one-export-per-name]",
    ),
    (
        "a value exported again as a type",
        &[
            ("main.ts", "export type { Row, a } from \"./a.ts\";\n"),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:1:20: `a` is a value, not only a type: export it again without `type` [export-on-declarations]",
    ),
    (
        "the types of a file exported again",
        &[
            ("main.ts", "export type * from \"./a.ts\";\n"),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:1:1: `export *` gives the types and the values of a file: write it without `type` [export-on-declarations]",
    ),
    (
        "a file exported as one name",
        &[
            ("main.ts", "export * as m from \"./a.ts\";\n"),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:1:13: a file is not exported as one name: write `export * from`, or let each file that needs it write `import * as` [export-on-declarations]",
    ),
    (
        "a generic function exported again",
        &[
            ("main.ts", "export * from \"./a.ts\";\n"),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:1:15: `same` is generic, and what the main file exports the host calls with fixed types: export a function that calls `same<...>` with the types it needs [no-generic-export]",
    ),
    (
        "exported again but not imported",
        &[
            (
                "main.ts",
                "export { a } from \"./a.ts\";\nexport function f(): i64 {\n  return a(1);\n}\n",
            ),
            (
                "a.ts",
                "export function a(n: i64): i64 {\n  return n;\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport type Row = { id: i64 };\n",
            ),
        ],
        "main.ts:3:10: `a` is declared in a.ts: import it with `import { a } from \"./a.ts\"` [import-what-you-use]",
    ),
];

#[test]
fn import_errors_name_the_file_and_rule() {
    for (name, files, want) in ERRORS {
        let e = reject(files);
        let got = e.to_string();
        if want.is_empty() {
            assert_eq!(e.file.as_deref(), Some("a.ts"), "{name}: {got}");
            assert_eq!(e.line, 3, "{name}: {got}");
            continue;
        }
        assert_eq!(&got, want, "{name}");
    }
}

#[test]
fn fixes_point_into_the_right_file() {
    let files: &[(&str, &str)] = &[
        (
            "main.ts",
            "import { a } from \"./a\";\nexport function f(): i64 {\n  return a();\n}\n",
        ),
        ("a.ts", "export function a(): i64 {\n  return 1;\n}\n"),
    ];
    let e = reject(files);
    let f = e.fix.expect("a fix");
    assert_eq!(e.file.as_deref(), Some("main.ts"));
    assert_eq!(
        f.apply(files[0].1).expect("the fix applies").lines().next(),
        Some("import { a } from \"./a.ts\";")
    );
    let files: &[(&str, &str)] = &[
        (
            "main.ts",
            "import { a } from \"./lib/a.ts\";\nexport function f(): i64 {\n  return a();\n}\n",
        ),
        ("lib/a.ts", "function a(): i64 {\n  return 1;\n}\n"),
    ];
    let e = reject(files);
    let f = e.fix.expect("a fix");
    assert_eq!(e.file.as_deref(), Some("lib/a.ts"));
    assert!(
        f.apply(files[1].1)
            .expect("the fix applies")
            .starts_with("export function a")
    );
    let files: &[(&str, &str)] = &[(
        "app/main.ts",
        "export function f(): i64 {\n  return b();\n}\n",
    )];
    let e = reject(files);
    assert!(e.fix.is_none(), "b is not a name of any file: {e}");
    let mut c = Checker::new().expect("node and wasmtime start");
    let fixed = [
        (
            "main.ts",
            "import { help } from \"./lib.ts\";\n\nexport function f(n: i64): i64 {\n  return help(n);\n}\n",
        ),
        (
            "lib.ts",
            "export function help(n: i64): i64 {\n  return n - 1;\n}\n",
        ),
    ];
    c.check_files(&fixed).unwrap_or_else(|m| panic!("{m}"));
}

#[test]
fn only_the_main_file_exports_to_the_host() {
    let files: &[(&str, &str)] = &[
        (
            "main.ts",
            "import { inner } from \"./lib.ts\";\nexport function outer(): i64 {\n  return inner();\n}\n",
        ),
        ("lib.ts", "export function inner(): i64 {\n  return 3;\n}\n"),
    ];
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, s)| (*s).to_owned())
    };
    let out = tsw::compile_files("main.ts", &read).expect("compiles");
    let names: Vec<&str> = out
        .interface
        .exports
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["outer"]);
    let paths: Vec<&str> = out.modules.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, ["lib.ts", "main.ts"]);
}

#[test]
fn a_program_split_into_files_compiles_to_the_same_wasm() {
    let mut alone = 0;
    for seed in 0..64u64 {
        let src = harness::generated_text(seed);
        let split = |parts: usize| {
            let files = harness::split(&src, parts);
            let out = tsw::compile_files("main.ts", &reader(&files))
                .unwrap_or_else(|e| panic!("seed {seed}, {parts} parts: {e}"));
            tsw::strip_sites(&out.wasm)
        };
        let two = split(1);
        for parts in 2..5 {
            assert!(split(parts) == two, "seed {seed}, {parts} parts");
        }
        let exports = src.find("\nexport ").unwrap_or(0);
        let mut rest = src[exports + 1..].lines();
        if rest.all(|l| l.starts_with([' ', '}']) || l.is_empty() || l.starts_with("export ")) {
            alone += 1;
            let one = tsw::compile(&src).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            assert!(tsw::strip_sites(&one.wasm) == two, "seed {seed}, one file");
        }
    }
    assert!(alone > 30, "only {alone} programs end with their exports");
}

fn reader(files: &[(String, String)]) -> impl Fn(&str) -> Option<String> {
    |p| files.iter().find(|(n, _)| n == p).map(|(_, s)| s.clone())
}

fn files(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(p, s): &(&str, &str)| ((*p).to_owned(), (*s).to_owned());
    all.iter().map(own).collect()
}

const ROWS: &[(&str, &str)] = &[
    (
        "a.ts",
        "export type Row = { a: i64 };\nexport function row(): Row {\n  return { a: 1 };\n}\nexport function same<T>(x: T): T {\n  return x;\n}\nexport declare class Item {\n  size(): i64;\n}\nexport declare function save(n: i64): void;\ndeclare function hold<T>(x: T): T;\nexport function keep(): boolean {\n  return hold<boolean>(true);\n}\n",
    ),
    (
        "b.ts",
        "export type Row = { b: i64 };\nexport function row(): Row {\n  return { b: 1 };\n}\nfunction hidden(): i64 {\n  return 1;\n}\n",
    ),
];

const NAMES: &[(&str, &str, &str)] = &[
    (
        "two files give one name",
        "export * from \"./a.ts\";\nexport * from \"./b.ts\";\n",
        "main.ts:2:15: `Row` comes from a.ts and from b.ts, and a file gives one thing by a name: say which one with `export { Row } from \"./a.ts\"` [one-export-per-name]",
    ),
    (
        "an own function and one exported again",
        "export { row as f } from \"./a.ts\";\nexport function f(): void {}\n",
        "main.ts:1:10: `f` is exported twice: keep one of the two, or give this one another name, `row as other` [one-export-per-name]",
    ),
    (
        "a default import by name",
        "import { default as x } from \"./a.ts\";\n",
        "main.ts:1:10: a file has no default export here: import its names, as in `import { f } from \"./f.ts\"`, or all of them, `import * as f from \"./f.ts\"` [named-imports]",
    ),
    (
        "a word of the language as a name",
        "export { row as if } from \"./a.ts\";\n",
        "main.ts:1:17: `if` is a word of the language: export it under another name [named-imports]",
    ),
    (
        "a string as a name",
        "export { row as \"a b\" } from \"./a.ts\";\n",
        "main.ts:1:17: write a plain name here, not a string [named-imports]",
    ),
    (
        "two types of one name at the host",
        "import type { Row } from \"./a.ts\";\nimport { row, type Row as Other } from \"./b.ts\";\nexport function f(x: Row): Other {\n  return { b: x.a };\n}\n",
        "b.ts:1:13: the host knows a type by its name, and this `Row` and the one in a.ts both reach it: give one of them another name [one-host-name]",
    ),
    (
        "a host function declared in two ways",
        "import { save as keep } from \"./a.ts\";\ndeclare function save(n: string): void;\nexport function f(): void {\n  save(\"a\");\n  keep(1);\n}\n",
        "main.ts:2:18: the host's `save` is declared in a.ts with other types, and the host has one function by that name: declare it once, export it there and import it here [one-host-name]",
    ),
    (
        "a host function that waits in one file only",
        "import { save as keep } from \"./a.ts\";\ndeclare function save(n: i64): Promise<void>;\nexport async function f(): Promise<void> {\n  await save(1);\n  keep(1);\n}\n",
        "main.ts:2:18: the host's `save` is declared in a.ts with other types, and the host has one function by that name: declare it once, export it there and import it here [one-host-name]",
    ),
    (
        "a generic host function declared in two ways",
        "import { keep } from \"./a.ts\";\ndeclare function hold<T>(x: T): i64;\nexport function f(): i64 {\n  return hold<boolean>(true) + (keep() ? 1 : 0);\n}\n",
        "main.ts:2:18: in `hold<boolean>` called at 4:10: the host's `hold` is declared in a.ts with other types, and the host has one function by that name: declare it once, export it there and import it here [one-host-name]",
    ),
    (
        "a host class declared in two files",
        "import { row } from \"./a.ts\";\ndeclare class Item {\n  size(): i64;\n}\nexport function f(x: Item): i64 {\n  return x.size() + row().a;\n}\n",
        "main.ts:2:15: the host's class `Item` is declared in a.ts too, and the host has one class by that name: export it there and import it here, `import { Item } from \"./a.ts\"` [one-host-name]",
    ),
    (
        "a type under another name and through a file",
        "import type { Row as Mine } from \"./a.ts\";\nimport * as b from \"./b.ts\";\nexport function f(): void {\n  const x: Mine = b.row();\n}\n",
        "main.ts:4:19: expected Mine, got b.Row (it has no field `a`) [type-mismatch]",
    ),
    (
        "a type beside the file's own one",
        "import { row, same } from \"./a.ts\";\ntype Row = { c: i64 };\nexport function f(): void {\n  const x: Row[] = same([row()]);\n}\n",
        "main.ts:4:20: expected Row[], got Row (in a.ts)[] (it has no field `c`) [type-mismatch]",
    ),
    (
        "two types of one name that are not imported",
        "import { row } from \"./a.ts\";\nimport { row as other } from \"./b.ts\";\nexport function f(): void {\n  let x = row();\n  x = other();\n}\n",
        "main.ts:5:7: expected Row (in a.ts), got Row (in b.ts) (it has no field `a`) [type-mismatch]",
    ),
    (
        "the first name of one imported under another",
        "import { row as made } from \"./b.ts\";\nexport function f(): i64 {\n  return made().b + hidden() + row();\n}\n",
        "main.ts:3:21: `hidden` is declared in b.ts: import it with `import { hidden } from \"./b.ts\"` [import-what-you-use]",
    ),
];

#[test]
fn a_name_belongs_to_its_file() {
    for (name, main, want) in NAMES {
        let mut all = vec![("main.ts", *main)];
        all.extend(ROWS);
        assert_eq!(reject(&all).to_string(), *want, "{name}");
    }
}

#[test]
fn a_fix_writes_a_name_as_its_file_does() {
    let main = "import { type Size as Wide } from \"./a.ts\";\nimport * as a from \"./a.ts\";\nexport function f(x: Wide): i64 {\n  switch (x) {\n    case \"s\":\n      return 1;\n  }\n}\nexport function g(): void {\n  const n: a.Size = \"s\";\n  const m: Wide = new a.Box;\n}\n";
    let e = reject(&[
        ("main.ts", main),
        (
            "a.ts",
            "export type Size = \"s\" | \"m\";\nexport class Box {}\n",
        ),
    ]);
    for e in e.all() {
        let text = format!("{e} {:?}", e.fix);
        assert!(text.is_ascii(), "{text}");
    }
}

#[test]
fn the_host_sees_the_names_that_the_main_file_gives() {
    let all = files(&[
        (
            "main.ts",
            "export { load as first, load as second } from \"./a.ts\";\nexport * from \"./b.ts\";\nexport function load(n: i64): i64 {\n  return n;\n}\n",
        ),
        (
            "a.ts",
            "type Row = { a: i64 };\ndeclare function save(n: i64): void;\nexport function load(n: i64): i64 {\n  const r: Row = { a: n };\n  save(r.a);\n  return n + 1;\n}\n",
        ),
        (
            "b.ts",
            "export type Row = { b: i64; size: Size };\ntype Size = \"s\" | \"m\";\ndeclare function save(n: i64): void;\nexport function third(r: Row): Size {\n  save(r.b);\n  return r.size;\n}\n",
        ),
    ]);
    let out = tsw::compile_files("main.ts", &reader(&all)).expect("compiles");
    let names =
        |items: &[tsw::Item]| -> Vec<String> { items.iter().map(|i| i.name.clone()).collect() };
    assert_eq!(
        names(&out.interface.exports),
        ["first", "load", "second", "third"]
    );
    assert_eq!(names(&out.interface.imports), ["save"]);
    let types: Vec<&str> = out
        .interface
        .types
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(types, ["Size", "Row"]);
}

#[test]
fn a_world_names_what_a_file_gives_under_another_name() {
    let world = tsw::World::parse(
        "world app {\n  import note: func(n: s64);\n  record doc { n: s64 }\n  export start: func(n: s64) -> s64;\n}\n",
    )
    .expect("the world reads");
    let with = |main: &str, a: &str| {
        let all = files(&[("main.ts", main), ("a.ts", a)]);
        match tsw::compile_files_for("main.ts", &reader(&all), &world) {
            Ok(_) => "ok".to_owned(),
            Err(e) => e.to_string(),
        }
    };
    let go = "export function go(n: i64): i64 {\n  note(n);\n  return n;\n}\n";
    assert_eq!(with("export { go as start } from \"./a.ts\";\n", go), "ok");
    assert_eq!(
        with("export { go } from \"./a.ts\";\n", go),
        "a.ts:1:17: the host does not call `go`: its world has no export by that name, so the main file does not export it again [export-matches-world]"
    );
    let own = "export { go as start } from \"./a.ts\";\n";
    for (taken, at) in [
        ("function note(n: i64): void {}\n", "1:10"),
        ("const note: i64 = 1;\n", "1:7"),
    ] {
        assert_eq!(
            with(own, &format!("{taken}{go}")),
            format!(
                "a.ts:{at}: the host's world already declares `note`: give this another name [host-from-world]"
            )
        );
    }
}

#[test]
fn a_place_in_a_message_counts_from_its_own_file() {
    let rows = "export function sum<T>(a: T): string {\n  return show<T>(a);\n}\nexport function show<T>(a: T): string {\n  return `${a}`;\n}\n";
    let main = "import { sum } from \"./a.ts\";\n\nexport function f(xs: i64[]): string {\n  return sum(xs);\n}\n";
    let e = reject(&[("main.ts", main), ("a.ts", rows)]);
    let all: Vec<String> = e.all().map(ToString::to_string).collect();
    let want =
        "a.ts:5:13: in `show<i64[]>` called at 2:10, from `sum<i64[]>` called at main.ts:4:10: ";
    assert!(all.iter().any(|e| e.starts_with(want)), "{all:?}");
    let world = tsw::World::parse(
        "world app {\n  import note: func(n: s64);\n  export f: func(xs: list<s64>) -> string;\n}\n",
    )
    .expect("the world reads");
    let rows = rows.replace("export ", "");
    let one = format!("{}{}", rows, main.split_once("\n\n").expect("two parts").1);
    let e = tsw::compile_for(&one, &world).err().expect("refused");
    let want = "5:13: in `show<i64[]>` called at 2:10, from `sum<i64[]>` called at 8:10: ";
    assert!(e.to_string().starts_with(want), "{e}");
}

#[test]
fn a_line_in_a_message_names_the_file_it_is_in() {
    let has = "export function has(p: RegExp, s: string): boolean {\n  return p.test(s);\n}\n";
    let main = "import { has } from \"./b.ts\";\n\n\nexport function f(s: string): boolean {\n  return has(/a/g, s);\n}\n";
    let e = reject(&[("main.ts", main), ("b.ts", has)]).to_string();
    let want = "main.ts:5:14: this pattern has the flag `g` and goes where line 2 of b.ts calls";
    assert!(e.starts_with(want), "{e}");
    let go = "declare function later(f: () => void): void;\n\nexport function go(): i64 {\n  let n = 1;\n  later(() => {\n    console.log(`${n}`);\n  });\n  n = 2;\n  return n;\n}\n";
    let main = "import { go } from \"./a.ts\";\nexport function f(): i64 {\n  return go();\n}\n";
    let e = reject(&[("main.ts", main), ("a.ts", go)]).to_string();
    assert!(e.starts_with("a.ts:6:20: `n` changes"), "{e}");
    assert!(
        e.contains("(the function leaves its call on line 5)"),
        "{e}"
    );
}
