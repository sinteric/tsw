use tsw::{TextAt, World, compile, compile_files, compile_files_for, compile_for};

const HOST: &str = r#"
type Tone = "plain" | "danger";
type Look = { title: string; tone: Tone; notes: string[] };
declare class Doc {
  rename(name: string, why: string): void;
  load(name: string): Promise<string>;
}
declare class Cell<T> {
  set(v: T, note: string): void;
}
declare namespace app {
  function button(label: string, tone: Tone): Doc;
}
declare function text(words: string | null): void;
declare function show(look: Partial<Look>): void;
declare function tabs(names: string[], first: string): void;
declare function cell<T>(v: T, note: string): Cell<T>;
declare function ask(who: string, say: string): Promise<boolean>;
declare function each(xs: string[], f: (x: string) => string): void;
"#;

fn shown(texts: &[TextAt], src: &str) -> Vec<String> {
    texts
        .iter()
        .map(|t| {
            let at = &src[t.start as usize..t.end as usize];
            let path: String = t.path.iter().map(|p| format!(".{p}")).collect();
            format!("{}({}{path}) {at} {:?}", t.call, t.param, t.parts)
        })
        .collect()
}

fn texts(body: &str) -> Vec<String> {
    let src = format!("{HOST}{body}");
    let out = compile(&src).unwrap_or_else(|e| panic!("{body}: {e}"));
    shown(&out.texts, &src)
}

#[track_caller]
fn finds(body: &str, want: &[&str]) {
    assert_eq!(texts(body), want, "{body}");
}

#[test]
fn a_text_is_found_with_its_call_and_its_parameter() {
    finds(
        r#"export function run(n: i64): void {
  text("Overdue");
  text(`${n} of ${n}`);
  const doc = app.button("Archive", "danger");
  doc.rename("a", `b`);
  app.button(("Open"), "plain").rename("c"!, "d" as string);
}"#,
        &[
            r#"text(words) "Overdue" ["Overdue"]"#,
            r#"text(words) `${n} of ${n}` ["", " of ", ""]"#,
            r#"app.button(label) "Archive" ["Archive"]"#,
            r#"app.button(tone) "danger" ["danger"]"#,
            r#"[method]Doc.rename(name) "a" ["a"]"#,
            r#"[method]Doc.rename(why) `b` ["b"]"#,
            r#"app.button(label) "Open" ["Open"]"#,
            r#"app.button(tone) "plain" ["plain"]"#,
            r#"[method]Doc.rename(name) "c" ["c"]"#,
            r#"[method]Doc.rename(why) "d" ["d"]"#,
        ],
    );
}

#[test]
fn a_part_of_an_argument_counts() {
    finds(
        r#"export function run(n: i64, s: string | null): void {
  text(n > 1 ? "many" : n > 0 ? "one" : null);
  text(s ?? "none");
  text("it is " + (s ?? `no ${n}`) + "!");
  tabs(["Open", ...(n > 1 ? ["More"] : []), s ?? ""], "Open");
  show({ title: "Late", tone: "danger", ...(n > 1 && { notes: ["a", `${n}`] }) });
}"#,
        &[
            r#"text(words) "many" ["many"]"#,
            r#"text(words) "one" ["one"]"#,
            r#"text(words) "none" ["none"]"#,
            r#"text(words) "it is " ["it is "]"#,
            r#"text(words) `no ${n}` ["no ", ""]"#,
            r#"text(words) "!" ["!"]"#,
            r#"tabs(names) "Open" ["Open"]"#,
            r#"tabs(names) "More" ["More"]"#,
            r#"tabs(first) "Open" ["Open"]"#,
            r#"show(look.title) "Late" ["Late"]"#,
            r#"show(look.tone) "danger" ["danger"]"#,
            r#"show(look.notes) "a" ["a"]"#,
        ],
    );
}

#[test]
fn texts_in_calls_that_wait_and_in_functions_are_found() {
    finds(
        r#"export async function run(doc: Doc): Promise<boolean> {
  const name = await doc.load("name");
  each([name], (x) => { text("inside"); return "given"; });
  const [a, b] = await Promise.all([ask("Kim", "Pay?"), ask(name, "Go?")]);
  return a && b;
}"#,
        &[
            r#"[method]Doc.load(name) "name" ["name"]"#,
            r#"text(words) "inside" ["inside"]"#,
            r#"ask(who) "Kim" ["Kim"]"#,
            r#"ask(say) "Pay?" ["Pay?"]"#,
            r#"ask(say) "Go?" ["Go?"]"#,
        ],
    );
}

#[test]
fn a_generic_call_is_found_once() {
    let got = texts(
        r#"function note<T>(v: T): void {
  cell(v, "first").set(v, "then");
}
export function run(): void {
  note(1);
  note("a");
  console.log("line", 2, `${1}`);
}"#,
    );
    let ends: Vec<&str> = got
        .iter()
        .map(|t| t.split_once(' ').expect("a call and a text").1)
        .collect();
    assert_eq!(
        ends,
        [
            r#""first" ["first"]"#,
            r#""then" ["then"]"#,
            r#""line" ["line"]"#
        ],
        "{got:?}"
    );
    assert!(got[0].starts_with("cell<"), "{got:?}");
    assert!(got[1].starts_with("[method]Cell<"), "{got:?}");
    assert!(got[2].starts_with("console.log(text)"), "{got:?}");
}

#[test]
fn a_text_that_goes_another_way_is_not_found() {
    finds(
        r#"const LATE = "Late";
function own(s: string): string { return s; }
export function run(n: i64): void {
  const s = "Overdue";
  text(s);
  text(LATE);
  text(own("own"));
  text(`${n}`);
  text("");
  text(n === 1 ? null : s.replace("a", "b"));
  const f = text;
  f("by value");
}"#,
        &[],
    );
}

#[test]
fn each_file_has_its_own() {
    let main = r#"import { late } from "./parts.ts";
declare function text(words: string): void;
export function run(): void { late(); text("main"); }"#;
    let parts = r#"declare function say(words: string): void;
export function late(): void { say("late"); say("가나"); }"#;
    let read = |p: &str| match p {
        "main.ts" => Some(main.to_owned()),
        "parts.ts" => Some(parts.to_owned()),
        _ => None,
    };
    let out = compile_files("main.ts", &read).unwrap_or_else(|e| panic!("{e}"));
    let of = |path: &str| {
        let m = out.modules.iter().find(|m| m.path == path);
        m.unwrap_or_else(|| panic!("no {path}")).texts.clone()
    };
    assert_eq!(
        shown(&of("parts.ts"), parts),
        [
            r#"say(words) "late" ["late"]"#,
            r#"say(words) "가나" ["가나"]"#
        ],
        "the imported file"
    );
    let own = [r#"text(words) "main" ["main"]"#];
    assert_eq!(shown(&of("main.ts"), main), own, "the main file");
    assert_eq!(
        shown(&out.texts, main),
        own,
        "the main file's by themselves"
    );
}

#[test]
fn a_program_for_a_world_counts_from_its_own_text() {
    let w = World::from_declarations(
        "declare function text(words: string): void;\nexport declare function run(): void;",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let src = r#"export function run(): void { text("a"); }"#;
    let want = [r#"text(words) "a" ["a"]"#];
    let out = compile_for(src, &w).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shown(&out.texts, src), want, "in one text");
    assert_eq!(shown(&out.modules[0].texts, src), want, "and its file");
    let read = |p: &str| (p == "main.ts").then(|| src.to_owned());
    let out = compile_files_for("main.ts", &read, &w).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shown(&out.texts, src), want, "in files");
}
