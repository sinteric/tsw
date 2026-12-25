use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

const RUNS: usize = 11;
const SIZES: [usize; 3] = [100, 1_000, 5_000];

fn fastest(src: &str) -> f64 {
    (0..RUNS)
        .map(|_| {
            let t = Instant::now();
            tsw::compile(src).expect("the program compiles");
            t.elapsed().as_secs_f64() * 1000.0
        })
        .fold(f64::INFINITY, f64::min)
}

fn files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = vec![];
    for dir in ["samples", "tests/corpus", "crates/bench/apps"] {
        for e in std::fs::read_dir(root.join(dir)).expect("the directory exists") {
            let p = e.expect("readable entry").path();
            let name = format!(
                "{dir}/{}",
                p.file_name().expect("a file name").to_string_lossy()
            );
            out.push((name, std::fs::read_to_string(&p).expect("readable source")));
        }
    }
    out.sort();
    out
}

fn long(functions: usize) -> String {
    let mut s =
        String::from("type Row = { id: i64; name: string; tags: string[]; price: number };\n\n");
    for i in 0..functions {
        let _ = write!(
            s,
            "function step{i}(rows: Row[], from: i64): string {{
  let out = \"\";
  let count = 0;
  for (const r of rows) {{
    if (r.id > from && r.tags.length > 0) {{
      out += `${{r.name}}: ${{r.price.toFixed(2)}} `;
      count += 1;
    }}
  }}
  const kept = rows.filter((r) => r.name.startsWith(\"a\")).map((r) => r.id + {i});
  return `${{out}}${{count}}${{kept.length}}`;
}}

"
        );
    }
    s.push_str("export function all(id: i64): string {\n  const rows: Row[] = [{ id, name: \"a\", tags: [\"b\"], price: 1.5 }];\n  let out = \"\";\n");
    for i in 0..functions {
        let _ = writeln!(s, "  out += step{i}(rows, id);");
    }
    s.push_str("  return out;\n}\n");
    s
}

fn row(name: &str, src: &str) -> f64 {
    let ms = fastest(src);
    let lines = src.lines().count();
    println!(
        "{name:<40}{lines:>8}{ms:>10.2}{:>12.0}",
        lines as f64 / ms * 1000.0
    );
    ms
}

fn main() {
    println!("== compile time, fastest of {RUNS}");
    println!("{:<40}{:>8}{:>10}{:>12}", "", "lines", "ms", "lines/s");
    let total: f64 = files().iter().map(|(n, s)| row(n, s)).sum();
    println!("{:<40}{:>8}{total:>10.2}", "all of these", "");
    for n in SIZES {
        row(&format!("{n} functions"), &long(n));
    }
}
