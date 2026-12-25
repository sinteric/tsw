use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn folder(files: &[(&str, &str)]) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("tsw-cli-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp folder");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("file written");
    }
    dir
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tsw"))
        .args(args)
        .output()
        .expect("tsw runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn json(args: &[&str]) -> (i32, Value) {
    let (code, out, err) = run(args);
    let v = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out} {err}"));
    (code, v)
}

fn path(dir: &Path, name: &str) -> String {
    dir.join(name).to_string_lossy().into_owned()
}

const GOOD: &str = "export function run(n: i64): i64 {
  return n * 2;
}
";

#[test]
fn check_reports_success_as_json() {
    let d = folder(&[("main.ts", GOOD)]);
    let (code, v) = json(&["check", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["ok"], true, "{v}");
    assert!(v["wasm_bytes"].as_u64().unwrap_or(0) > 0, "{v}");
}

#[test]
fn an_error_has_code_place_fix_and_docs() {
    let d = folder(&[(
        "main.ts",
        "function rate(): decimal {\n  const r: decimal = decimal(\"1\");\n  return r.add(0.1);\n}\nexport function show(): string {\n  return rate().toString();\n}\n",
    )]);
    let (code, v) = json(&["check", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    let e = &v["errors"][0];
    assert_eq!(e["code"], "decimal-literal", "{v}");
    assert_eq!(e["file"], "main.ts", "{v}");
    assert_eq!(
        (e["line"].as_u64(), e["col"].as_u64()),
        (Some(3), Some(16)),
        "{v}"
    );
    assert_eq!(e["fix"]["text"], "decimal(\"0.1\")", "{v}");
    assert!(
        e["docs"]
            .as_str()
            .is_some_and(|u| u.ends_with("docs/rules.md#decimal-literal")),
        "{v}"
    );
    let (_, _, human) = run(&["check", &path(&d, "main.ts")]);
    assert!(human.starts_with("main.ts:3:16: "), "{human}");
    assert!(human.contains("[decimal-literal]"), "{human}");
}

#[test]
fn fix_applies_every_fix_and_writes_the_file() {
    let src = "function rate(): decimal {\n  const r: decimal = decimal(\"1\");\n  return r.add(0.1).add(2.5);\n}\nexport function show(): string {\n  return rate().toString();\n}\n";
    let d = folder(&[("main.ts", src)]);
    let p = path(&d, "main.ts");
    let (code, v) = json(&["fix", &p, "--dry-run", "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["fixed"].as_array().map(Vec::len), Some(2), "{v}");
    assert_eq!(v["written"], false, "{v}");
    assert_eq!(std::fs::read_to_string(&p).ok().as_deref(), Some(src));
    let (code, v) = json(&["fix", &p, "--json"]);
    assert_eq!(code, 0, "{v}");
    let fixed = std::fs::read_to_string(&p).expect("readable");
    assert!(
        fixed.contains("r.add(decimal(\"0.1\")).add(decimal(\"2.5\"))"),
        "{fixed}"
    );
    let (code, v) = json(&["check", &p, "--json"]);
    assert_eq!(code, 0, "{v}");
}

#[test]
fn fix_stops_at_an_error_with_no_fix() {
    let d = folder(&[(
        "main.ts",
        "export function half(n: i64): i64 {\n  return n / 2;\n}\n",
    )]);
    let (code, v) = json(&["fix", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["fixed"].as_array().map(Vec::len), Some(0), "{v}");
    assert_eq!(v["errors"][0]["code"], "int-division", "{v}");
}

#[test]
fn errors_name_the_file_in_a_program_of_several_files() {
    let d = folder(&[
        (
            "main.ts",
            "import { half } from \"./half.ts\";\nexport function run(n: i64): i64 {\n  return half(n);\n}\n",
        ),
        (
            "half.ts",
            "export function half(n: i64): i64 {\n  return n / 2;\n}\n",
        ),
    ]);
    let (code, v) = json(&["check", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["errors"][0]["file"], "half.ts", "{v}");
    assert_eq!(v["errors"][0]["line"], 2, "{v}");
}

const TWO_FILES: [(&str, &str); 2] = [
    (
        "main.ts",
        "import { half } from \"./half.ts\";\nexport function run(n: i64): i64 {\n  const k: string = n;\n  return half(missing) / 2;\n}\n",
    ),
    (
        "half.ts",
        "export function half(n: i64): i64 {\n  return n / 2;\n}\n",
    ),
];

#[test]
fn every_error_of_a_program_is_reported() {
    let d = folder(&TWO_FILES);
    let (code, v) = json(&["check", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    let places: Vec<String> = v["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let word = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
            format!(
                "{}:{}:{} {}",
                word("file"),
                e["line"],
                e["col"],
                word("code")
            )
        })
        .collect();
    assert_eq!(
        places,
        [
            "half.ts:2:10 int-division",
            "main.ts:3:21 type-mismatch",
            "main.ts:4:15 known-name",
        ]
    );
    let (_, _, text) = run(&["check", &path(&d, "main.ts")]);
    assert!(
        text.contains("half.ts:2:10") && text.contains("main.ts:4:15"),
        "{text}"
    );
}

#[test]
fn an_error_without_a_fix_does_not_hide_the_fix_of_a_later_one() {
    let d = folder(&[(
        "main.ts",
        "export function run(n: i64): i64 {\n  const a: string = n;\n  const d = decimal(\"1\").add(0.1);\n  return n;\n}\n",
    )]);
    let (code, v) = json(&["fix", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["fixed"][0]["code"], "decimal-literal", "{v}");
    assert_eq!(v["errors"][0]["code"], "type-mismatch", "{v}");
    assert_eq!(v["errors"].as_array().map(Vec::len), Some(1), "{v}");
}

#[test]
fn build_writes_a_module_whose_sites_read_back() {
    let d = folder(&[("main.ts", GOOD)]);
    let out = path(&d, "main.wasm");
    let (code, v) = json(&["build", &path(&d, "main.ts"), "-o", &out, "--json"]);
    assert_eq!(code, 0, "{v}");
    let n = v["sites"].as_u64().unwrap_or(0);
    assert!(n > 0, "{v}");
    let first = tsw::site_number(0, tsw::TrapKind::Overflow).to_string();
    let (code, v) = json(&["site", &out, &first, "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["sites"][0]["kind"], "overflow", "{v}");
    assert_eq!((v["sites"][0]["line"].as_u64()), Some(2), "{v}");
    let (_, text, _) = run(&["site", &out]);
    assert_eq!(text.lines().count() as u64, n, "{text}");
    let stripped = path(&d, "bare.wasm");
    let (code, _) = json(&[
        "build",
        &path(&d, "main.ts"),
        "-o",
        &stripped,
        "--strip-sites",
        "--json",
    ]);
    assert_eq!(code, 0, "stripped build");
    let (_, v) = json(&["site", &stripped, "--json"]);
    assert_eq!(v["sites"].as_array().map(Vec::len), Some(0), "{v}");
    let bytes = std::fs::read(&stripped).expect("read the stripped module");
    assert!(
        tsw::read_interface(&bytes).is_some(),
        "the stripped module keeps its interface"
    );
}

const WORLD: &str = "world app {
  import loadNum: func(k: s64) -> s64;
  export run: func(k: s64) -> s64;
}
";

#[test]
fn a_world_rejects_host_functions_it_does_not_give() {
    let d = folder(&[
        ("app.wit", WORLD),
        (
            "main.ts",
            "declare function getNum(k: i64): i64;\nexport function run(k: i64): i64 {\n  return getNum(k);\n}\n",
        ),
    ]);
    let (code, v) = json(&[
        "check",
        &path(&d, "main.ts"),
        "--world",
        &path(&d, "app.wit"),
        "--json",
    ]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["errors"][0]["code"], "host-from-world", "{v}");
    let (code, dts, _) = run(&["dts", &path(&d, "app.wit")]);
    assert_eq!(code, 0, "{dts}");
    assert!(dts.contains("loadNum"), "{dts}");
}

#[test]
fn bad_use_exits_with_two() {
    let (code, _, err) = run(&["frobnicate"]);
    assert_eq!(code, 2, "{err}");
    for cmd in ["check", "fix"] {
        let (code, v) = json(&[cmd, "/nonexistent/folder/main.ts", "--json"]);
        assert_eq!(code, 2, "{v}");
        assert_eq!(v["ok"], false, "{v}");
        assert!(
            v["failure"]
                .as_str()
                .is_some_and(|f| f.starts_with("/nonexistent/folder/main.ts: ")),
            "{v}"
        );
    }
    let d = folder(&[]);
    let (code, _, err) = run(&["build", &path(&d, "none.ts"), "-o", &path(&d, "o.wasm")]);
    assert_eq!(code, 2, "{err}");
    assert!(!d.join("o.wasm").exists());
}

#[test]
fn a_missing_import_is_a_compile_error() {
    let d = folder(&[(
        "main.ts",
        "import { f } from \"./gone.ts\";\nexport function run(): i64 {\n  return f();\n}\n",
    )]);
    let (code, v) = json(&["check", &path(&d, "main.ts"), "--json"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["errors"][0]["code"], "import-from-files", "{v}");
}

#[test]
fn every_json_command_prints_one_object() {
    let d = folder(&[
        (
            "app.wit",
            "world app { import num: func() -> s64; export run: func(); }",
        ),
        (
            "main.ts",
            "export function d(a: i64, b: i64): i64 {\n  return idiv(a, b);\n}\n",
        ),
    ]);
    let (code, v) = json(&["dts", &path(&d, "app.wit"), "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        v["declarations"], "declare function num(): i64;\nexport declare function run(): void;\n",
        "{v}"
    );
    let wasm = path(&d, "main.wasm");
    let (code, v) = json(&["build", &path(&d, "main.ts"), "-o", &wasm, "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["out"], wasm.as_str(), "{v}");
    let (code, v) = json(&["site", &wasm, "--json"]);
    assert_eq!(code, 0, "{v}");
    let bytes = std::fs::read(&wasm).expect("read the module");
    let kind = tsw::trap_sites(&bytes)[0].kind;
    assert_eq!(v["sites"][0]["site"], tsw::site_number(0, kind), "{v}");
    let (code, v) = json(&["site", &path(&d, "none.wasm"), "--json"]);
    assert_eq!(code, 2, "{v}");
    assert_eq!(v["ok"], false, "{v}");
    assert!(v["failure"].is_string(), "{v}");
}

#[test]
fn a_world_too_deep_is_an_error() {
    let n = 200_000;
    let wit = format!(
        "world app {{ export f: func(a: {}s64{}); }}",
        "list<".repeat(n),
        ">".repeat(n)
    );
    let d = folder(&[("deep.wit", &wit)]);
    let (code, out, err) = run(&["dts", &path(&d, "deep.wit")]);
    assert_eq!(code, 2, "{out} {err}");
    assert!(err.contains("more than 64 deep"), "{err}");
}
