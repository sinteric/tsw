fn error(line: &str) -> tsw::CompileError {
    let src = format!(
        "declare function load(n: i64): Promise<i64>;\nexport async function f(n: number, s: string, xs: number[]): Promise<string> {{\n  {line}\n  return s;\n}}\n"
    );
    tsw::compile(&src).err().expect(line)
}

#[test]
fn a_name_from_a_browser_or_node_says_what_to_write() {
    for (line, want) in [
        ("setTimeout(() => {}, 100);", "ask it for a function"),
        ("const a = await fetch(s);", "only through its host"),
        ("const a = crypto.randomUUID();", "ask a host function"),
        ("const a = structuredClone(xs);", "a spread makes the copy"),
        (
            "const a = new Intl.NumberFormat(s).format(n);",
            "`Intl.NumberFormat` is not a class: it writes by the language",
        ),
        (
            "const a = Intl.DateTimeFormat(s);",
            "unknown `Intl`: it writes",
        ),
        ("const a = new WeakMap<i64[], string>();", "use a `Map`"),
        ("const a = new URL(s);", "encodeURIComponent"),
        ("const a = process.env.HOME;", "ask the host"),
        ("const a = eval(s);", "no text becomes code"),
        ("const a: Function = () => {};", "`(x: string) => void`"),
        (
            "const a: ReturnType<typeof load> = load(1);",
            "give that type a name",
        ),
        ("const a: ArrayLike<number> = xs;", "`readonly T[]`"),
        ("window = s;", "unknown `window`: a program sees only"),
        ("xs.map(structuredClone);", "a spread makes the copy"),
    ] {
        let said = error(line).to_string();
        assert!(said.contains(want), "{line}: {said}");
    }
}

#[test]
fn a_name_of_the_program_is_its_own() {
    let src = "function fetch(n: i64): i64 {\n  return n;\n}\nclass URL {\n  n = 1;\n}\nexport function f(): i64 {\n  return fetch(new URL().n);\n}\n";
    tsw::compile(src).expect("compiles");
    let said = error("const a = lod(1);").to_string();
    assert!(said.contains("unknown function `lod` ["), "{said}");
}

#[test]
fn a_form_that_is_left_out_says_what_to_write() {
    for (line, want, fix) in [
        ("const a = 3n;", "exact up to 64 bits", Some("3")),
        ("const a = 0xffn;", "write `0xff`", Some("0xff")),
        ("const a = void 0;", "nothing is `null`", Some("null")),
        ("const a = void load(1);", "a statement of its own", None),
        ("const a = String.raw`x`;", "no name stands before", None),
        ("const a = (n, s);", "each one as a statement", None),
        ("const a = class {};", "at the top of the file", None),
        ("type T = string;", "at the top of the file", None),
        ("class A {}", "at the top of the file", None),
        ("debugger;", "`console.log`", None),
    ] {
        let e = error(line);
        assert!(e.to_string().contains(want), "{line}: {e}");
        assert_eq!(e.fix.as_ref().map(|f| f.text.as_str()), fix, "{line}");
    }
}
