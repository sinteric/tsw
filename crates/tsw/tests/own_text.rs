fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{} {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

const CLASSES: &str = "class M { n = 1; toString(): string { return `m${this.n}`; } }
class Plain { n = 1; }
class Based { toString(base: i64): string { return `${base}`; } }
class Counted { toString(): i64 { return 1; } }
class Hidden { private toString(): string { return \"h\"; } }
class Late { async toString(): Promise<string> { return \"l\"; } }
interface Named { toString(): string; id: i64; }
type Loose = { id: i64 };
";

fn within(body: &str) -> String {
    format!("{CLASSES}export function f(m: M, named: Named, maybe: M | null): void {{ {body} }}")
}

#[test]
fn an_object_with_its_own_text_is_written_as_it() {
    for body in [
        "const t: string = `${m}`;",
        "const t: string = String(m);",
        "const t: string = `${named}`;",
        "const t: string = `${maybe ?? \"none\"}`;",
        "const t: string = [m].map(String).join();",
        "const t: string = [m].join() + [named].join() + [new Error(\"a\")].join();",
        "const u: unknown = m; const t = `${u}`;",
        "const x: M | string = m; const t = `${x}`;",
    ] {
        let src = within(body).replace("f(m", "g(m").replace("export ", "");
        assert_eq!(errors(&src), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn an_object_without_one_is_refused() {
    let takes = "takes values or gives another type";
    for (body, rule, says) in [
        (
            "`${new Plain()}`",
            "template-scalars",
            "not Plain: write a field of it",
        ),
        ("`${new Based()}`", "template-scalars", takes),
        ("`${new Counted()}`", "template-scalars", takes),
        ("`${new Late()}`", "template-scalars", takes),
        (
            "`${new Hidden()}`",
            "private-stays-inside",
            "`toString` is private",
        ),
        ("`${maybe}`", "template-not-null", "may be null"),
        ("\"a\" + m", "string-plus-string", "joins two strings only"),
        ("[new Based()].join()", "template-scalars", takes),
        ("[new Plain()].join()", "join-strings", "say with `map`"),
        ("[m, maybe].join()", "join-strings", "say with `map`"),
    ] {
        let src = within(&format!("const t = {body};"));
        let src = src.replace("export ", "");
        let all = errors(&src);
        let found = all.iter().any(|e| e.starts_with(rule) && e.contains(says));
        assert!(found, "{body}: {all:?}");
    }
}

#[test]
fn the_console_is_given_the_text() {
    let src = "class M { toString(): string { return \"m\"; } }
export function f(): void { console.log(new M()); }";
    let Err(e) = tsw::compile(src) else {
        panic!("the console took an object");
    };
    let fix = e.fix.as_ref().expect("the text is one step away");
    let fixed = fix.apply(src).expect("the fix fits");
    assert!(fixed.contains("console.log(String(new M()))"), "{fixed}");
    assert_eq!(errors(&fixed), Vec::<String>::new(), "{fixed}");
}
