fn same_wasm(untyped: &str, typed: &str) {
    let a = tsw::compile(untyped).expect("the program without types compiles");
    let b = tsw::compile(typed).expect("the program with types compiles");
    assert!(
        tsw::strip_sites(&a.wasm) == tsw::strip_sites(&b.wasm),
        "the program without types compiled to {} bytes, the one with types to {}",
        a.wasm.len(),
        b.wasm.len()
    );
}

#[test]
fn reduce_start_retry_keeps_no_generic_instance() {
    let untyped = "function id<T>(x: T): T {
  return x;
}

export function run(xs: f64[]): f64 {
  const s = xs.reduce((a, x) => id(a) + x, 0);
  return s;
}
";
    same_wasm(untyped, &untyped.replace(", 0);", ", 0.0);"));
}

#[test]
fn reduce_start_retry_keeps_no_kept_function() {
    let untyped = "declare function later(f: () => i64): void;

export function run(xs: f64[]): f64 {
  const s = xs.reduce((a, x) => {
    later(() => 1);
    return a + x;
  }, 0);
  return s;
}
";
    same_wasm(untyped, &untyped.replace("}, 0);", "}, 0.0);"));
}

#[test]
fn conditional_type_check_keeps_no_kept_function() {
    let untyped = "declare function label(f: () => i64): string;

export function run(c: boolean, alt: string | null): i64 {
  const r = c ? label(() => 1) : alt;
  if (r === null) {
    return 0;
  }
  return r.length;
}
";
    same_wasm(
        untyped,
        &untyped.replace("const r = c", "const r: string | null = c"),
    );
}
