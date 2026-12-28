fn size(body: &str) -> usize {
    let src = format!(
        "export function run(n: i64, more: string): string {{\n  let out = more;\n{body}\n  return out;\n}}\n"
    );
    tsw::compile(&src).expect("compiles").wasm.len()
}

#[test]
fn only_a_text_that_a_loop_adds_to_takes_code_to_grow() {
    let once = size("  if (n > 3) out += more;");
    let set = size("  if (n > 3) out = more + more;");
    let grown = size("  while (n > 3) out += more;");
    assert!(once <= set + 8, "{once} next to {set}");
    assert!(grown > once + 100, "{grown} next to {once}");
    assert!(grown < once + 400, "{grown} next to {once}");
}
