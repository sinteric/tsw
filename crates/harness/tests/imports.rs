use harness::Checker;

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
        "main.ts:1:8: import each name by itself, as in `import { f } from \"./f.ts\"`: default and `* as` imports are not supported [named-imports]",
    ),
    (
        "renamed import",
        &[
            (
                "main.ts",
                "import { a as b } from \"./a.ts\";\nexport function f(): i64 {\n  return b();\n}\n",
            ),
            ("a.ts", "export function a(): i64 {\n  return 1;\n}\n"),
        ],
        "main.ts:1:10: `a` keeps its name in every file: import it as `a` [named-imports]",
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
        "a.ts:4:1: write `export` on the declaration itself, as in `export function f() {}`: export lists, `export default` and re-exports are not supported [export-on-declarations]",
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
        "same name in two files",
        &[
            (
                "main.ts",
                "import { a } from \"./a.ts\";\nfunction help(): i64 {\n  return 2;\n}\nexport function f(): i64 {\n  return a() + help();\n}\n",
            ),
            (
                "a.ts",
                "function help(): i64 {\n  return 1;\n}\nexport function a(): i64 {\n  return help();\n}\n",
            ),
        ],
        "main.ts:2:10: `help` is declared in a.ts too: every top-level name in a program is different, so give one of them another name [one-name-per-program]",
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
    for seed in 0..40u64 {
        let bytes: Vec<u8> = (0..4096u64)
            .map(|i| {
                (seed
                    .wrapping_mul(31)
                    .wrapping_add(i)
                    .wrapping_mul(2_654_435_761)
                    >> 7) as u8
            })
            .collect();
        let src = harness::generate(&bytes);
        let one = tsw::compile(&src).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        for parts in 1..4 {
            let files = harness::split(&src, parts);
            let read = |p: &str| files.iter().find(|(n, _)| n == p).map(|(_, s)| s.clone());
            let many = tsw::compile_files("main.ts", &read)
                .unwrap_or_else(|e| panic!("seed {seed}, {parts} parts: {e}"));
            assert!(
                tsw::strip_sites(&one.wasm) == tsw::strip_sites(&many.wasm),
                "seed {seed}, {parts} parts"
            );
        }
    }
}
