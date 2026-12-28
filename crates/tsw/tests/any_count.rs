fn error(line: &str) -> tsw::CompileError {
    let src = format!(
        "type Any = (...xs: number[]) => number;\nfunction half(x: number): number {{\n  return x / 2;\n}}\nexport function f(n: number, xs: number[]): number {{\n  {line}\n  return n;\n}}\n"
    );
    tsw::compile(&src).err().expect(line)
}

#[test]
fn a_place_that_may_give_nothing_refuses_what_needs_a_value() {
    for (line, want) in [
        (
            "const g: Any = (x) => x;",
            "its parameter 1 may get none: give it a default, `x = ...`",
        ),
        ("const g: Any = half;", "`half` needs 1"),
        (
            "const h = (x: number) => x;\n  const g: Any = h;",
            "`h` needs 1",
        ),
        ("const g: Any = Math.sqrt;", "`(x = 0) => Math.sqrt(x)`"),
        (
            "const g: (s: string, ...xs: number[]) => number = (s, x) => x;",
            "with only 1 value(s)",
        ),
        (
            "const g: Any[] = [([a]: number[]) => 1];",
            "write a default for this part",
        ),
    ] {
        let said = error(line).to_string();
        assert!(said.contains(want), "{line}: {said}");
    }
}

#[test]
fn a_rest_in_a_function_type_keeps_its_type() {
    for (line, want) in [
        (
            "const g: Any = (s: string = \"a\") => 1;",
            "this parameter is f64, written as string",
        ),
        (
            "const g: Any = (...s: string[]) => 1;",
            "gets values of type f64",
        ),
        (
            "const g: (s: string, n: number) => number = (...all) => 1;",
            "have several types",
        ),
        (
            "const g: (...xs: number) => number = () => 1;",
            "is not a list",
        ),
        ("const g = Math.max;", "write the type of this place"),
        ("const g: Any = Math.max;\n  xs.map(g);", "`(x) => g(x)`"),
        ("xs.map((...all) => all.length);", "name each parameter"),
        (
            "const g: (x: number) => number = (x, y = 1) => x + y;",
            "pass every argument",
        ),
        ("const g: Any = half as Any;", ""),
    ] {
        let said = error(line).to_string();
        assert!(said.contains(want), "{line}: {said}");
    }
}

#[test]
fn the_host_neither_gives_nor_takes_one() {
    for src in [
        "declare function give(f: (...xs: number[]) => number): void;\nexport function f(): void {\n  give(Math.max);\n}\n",
        "export function f(g: (...xs: string[]) => string): string {\n  return g(\"a\");\n}\n",
        "type Row = { id: i64; show: (...xs: string[]) => string };\nexport function f(): Row {\n  return { id: 1, show: (...xs) => xs.join() };\n}\n",
    ] {
        let said = tsw::compile(src).err().expect(src).to_string();
        assert!(said.contains("take a list, `xs: T[]`"), "{src}: {said}");
    }
}
