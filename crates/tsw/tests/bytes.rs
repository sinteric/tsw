const HEAD: &str =
    "function run(text: string, bytes: u8[], fixed: readonly u8[], whole: i64[]): void {
";

const TAIL: &str = "
}
export function go(): void {
  run(\"\", [], [], []);
}
";

fn compiled(line: &str) -> (String, Result<tsw::Output, tsw::CompileError>) {
    let src = format!("{HEAD}{line}{TAIL}");
    let out = tsw::compile(&src);
    (src, out)
}

fn fixed(line: &str, rule: &str) -> String {
    let (src, out) = compiled(line);
    let e = out.err().unwrap_or_else(|| panic!("{line} compiles"));
    assert_eq!(e.all().count(), 1, "{line} {e:?}");
    assert_eq!(e.rule, Some(rule), "{line} {e:?}");
    let new = e
        .fix
        .unwrap_or_else(|| panic!("{line} has no fix: {}", e.msg))
        .apply(&src)
        .expect("it fits");
    tsw::compile(&new).unwrap_or_else(|e| panic!("{new} {e:?}"));
    new[HEAD.len()..new.len() - TAIL.len()].to_owned()
}

fn said(line: &str) -> (&'static str, String) {
    let e = compiled(line)
        .1
        .err()
        .unwrap_or_else(|| panic!("{line} compiles"));
    assert_eq!(e.all().count(), 1, "{line} {e:?}");
    assert!(e.fix.is_none(), "{line} {e:?}");
    (e.rule.unwrap_or("-"), e.msg)
}

#[test]
fn the_names_of_javascript_become_ours() {
    for (line, want) in [
        (
            "const a = new TextEncoder().encode(text);",
            "const a = toUtf8(text);",
        ),
        (
            "const a = new TextDecoder().decode(bytes);",
            "const a = parseUtf8(bytes);",
        ),
        (
            "const a = new TextDecoder(\"utf-8\").decode(bytes);",
            "const a = parseUtf8(bytes);",
        ),
        (
            "const a = Uint8Array.fromBase64(text);",
            "const a = parseBase64(text);",
        ),
        ("const a = btoa(text);", "const a = toBase64(toUtf8(text));"),
        ("const a = atob(text);", "const a = parseBase64(text);"),
        ("const a = bytes.toBase64();", "const a = toBase64(bytes);"),
        (
            "const a = fixed.toBase64({ alphabet: \"base64url\" });",
            "const a = toBase64(fixed, { alphabet: \"base64url\" });",
        ),
        (
            "const a = new Uint8Array(4);",
            "const a = new Array<u8>(4).fill(0);",
        ),
        (
            "const a = new Float32Array();",
            "const a = new Array<f32>(0).fill(0);",
        ),
        ("const a: Uint8Array = bytes;", "const a: u8[] = bytes;"),
        ("const a: Int16Array = [1];", "const a: i16[] = [1];"),
    ] {
        assert_eq!(fixed(line, "bytes-are-lists"), want);
    }
}

#[test]
fn a_name_without_one_form_here_is_explained() {
    for (line, says) in [
        ("const a = new TextEncoder();", "`toUtf8(text)`"),
        (
            "const a = new TextDecoder(\"euc-kr\").decode(bytes);",
            "reads UTF-8",
        ),
        ("const a = Buffer.from(text);", "`toUtf8` and `parseUtf8`"),
        ("const a = new ArrayBuffer(8);", "bytes are a `u8[]`"),
        ("const a = new Uint8Array(bytes);", "use `u8[]`"),
        ("const a: ArrayBuffer = bytes;", "bytes are a `u8[]`"),
    ] {
        let (rule, msg) = said(line);
        assert_eq!(rule, "bytes-are-lists", "{line} {msg}");
        assert!(msg.contains(says), "{line} {msg}");
    }
}

#[test]
fn text_and_bytes_do_not_mix() {
    assert_eq!(
        fixed("const a = toBase64(text);", "type-mismatch"),
        "const a = toBase64(toUtf8(text));"
    );
    let (rule, msg) = said("const a = parseBase64(bytes);");
    assert_eq!(rule, "type-mismatch");
    assert!(msg.contains("`parseUtf8(bytes)`"), "{msg}");
    for line in [
        "const a = toBase64(whole);",
        "const a = parseUtf8(whole);",
        "const a = toUtf8(5);",
        "const a = toBase64(bytes, { alphabet: \"hex\" });",
        "const a: string = parseUtf8(bytes);",
        "const a: u8[] = parseBase64(text);",
        "const a = toUtf8();",
        "const a = toBase64(bytes, { padding: false });",
    ] {
        assert!(compiled(line).1.is_err(), "{line}");
    }
}

#[test]
fn a_program_may_use_the_names_itself() {
    let src = "function btoa(n: i64): i64 {
  return n + 1;
}
class Buffer {
  size: i64 = 0;
}
export function run(): i64 {
  const b = new Buffer();
  return btoa(1) + b.size;
}
";
    tsw::compile(src).expect("its own names win");
    let src = "function toBase64(n: i64): i64 {
  return n;
}
";
    let e = tsw::compile(src).err().expect("ours is taken");
    assert_eq!(e.rule, Some("one-definition"));
    assert!(e.msg.contains("a function of the language"), "{}", e.msg);
}

#[test]
fn a_module_holds_only_the_parts_it_uses() {
    let size = |src: &str| {
        let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e:?}"));
        tsw::strip_sites(&out.wasm).len()
    };
    let none = size("export function run(b: u8[]): i64 { return b.length; }");
    let text = size("export function run(b: u8[]): string { return parseUtf8(b) ?? \"\"; }");
    let base = size("export function run(b: u8[]): string { return toBase64(b); }");
    let both = size(
        "export function run(b: u8[]): string { return toBase64(b) + (parseUtf8(b) ?? \"\"); }",
    );
    assert!(none < text && text < both, "{none} {text} {both}");
    assert!(base < both, "{base} {both}");
    assert!(base - none < 2500, "{none} {base}");
}
