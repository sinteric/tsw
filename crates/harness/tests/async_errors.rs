const HEAD: &str = "declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function use(n: i64): i64;
";

fn reject(body: &str) -> (tsw::CompileError, String) {
    let src = format!("{HEAD}{body}");
    match tsw::compile(&src) {
        Ok(_) => panic!("compiled:\n{src}"),
        Err(e) => (e, src),
    }
}

fn fixed(body: &str) -> String {
    let (e, src) = reject(body);
    let f = e.fix.unwrap_or_else(|| panic!("no fix for: {}", e.msg));
    let out = f.apply(&src).expect("the fix applies");
    if let Err(e) = tsw::compile(&out) {
        panic!("the fix does not compile: {e}\n{out}");
    }
    out
}

#[test]
fn a_sync_function_cannot_wait() {
    for body in [
        "export function f(k: i64): i64 {\n  loadNum(k);\n  return 0;\n}\n",
        "export function f(k: i64): i64 {\n  const v = loadNum(k);\n  return 0;\n}\n",
        "export function f(k: i64): i64 {\n  loadNum(k).then();\n  return 0;\n}\n",
        "export function f(k: i64): void {\n  later(() => {\n    loadNum(k);\n    return 1;\n  });\n}\n",
    ] {
        let (e, _) = reject(body);
        assert_eq!(e.rule, Some("await-in-async"), "{body}");
        assert!(
            e.msg.starts_with(
                "`loadNum` is async, and only an async function can wait for it: make this function `async`"
            ),
            "{}",
            e.msg
        );
        assert!(e.fix.is_none());
    }
}

#[test]
fn a_promise_passed_along_is_awaited_in_parentheses() {
    let body = "export async function f(k: i64): Promise<i64> {\n  const v = use(loadNum(k));\n  return v;\n}\n";
    let (e, _) = reject(body);
    assert_eq!(e.rule, Some("no-stored-promise"));
    assert_eq!(
        e.msg,
        "`loadNum` is async, and a promise is not stored or passed: wait for it with `await loadNum(...)`"
    );
    assert!(fixed(body).contains("use((await loadNum(k)))"));
}

#[test]
fn await_is_inserted_where_it_may_stand() {
    let out = fixed(
        "export async function f(k: i64): Promise<i64> {\n  let v = 0;\n  v = loadNum(k);\n  return v;\n}\n",
    );
    assert!(out.contains("v = await loadNum(k);"));
    let out = fixed("export async function f(k: i64): Promise<i64> {\n  return loadNum(k);\n}\n");
    assert!(out.contains("return await loadNum(k);"));
    let out =
        fixed("export function f(k: i64): void {\n  laterAsync(async () => loadNum(k));\n}\n");
    assert!(out.contains("async () => await loadNum(k)"));
}

#[test]
fn a_field_is_set_after_a_wait_and_not_changed_across_one() {
    let field = |change: &str| {
        format!(
            "class Box {{\n  n: i64 = 0;\n}}\n\nexport async function f(k: i64): Promise<i64> {{\n  const b = new Box();\n  const xs = [k];\n  {change}\n  return b.n;\n}}\n"
        )
    };
    assert!(fixed(&field("b.n = loadNum(k);")).contains("b.n = await loadNum(k);"));
    for change in [
        "b.n += await loadNum(k);",
        "b.n *= 2 + (await loadNum(k));",
        "xs[0] -= await loadNum(k);",
        "xs[await loadNum(k)] += k > 0 ? 1 : await loadNum(k);",
    ] {
        let (e, _) = reject(&field(change));
        assert_eq!(e.rule, Some("wait-before-change"), "{change}");
    }
}

#[test]
fn the_promise_result_is_fixed() {
    let out = fixed(
        "function g(): Promise<i64> {\n  return 1;\n}\n\nexport async function f(): Promise<i64> {\n  const v = await g();\n  return v;\n}\n",
    );
    assert!(out.contains("async function g(): Promise<i64>"));
    let out = fixed(
        "type Row = { a: i64 };\n\nexport async function f(k: i64): Row[] {\n  const v = await loadNum(k);\n  return [{ a: v }];\n}\n",
    );
    assert!(out.contains("Promise<Row[]>"));
}

#[test]
fn a_method_has_no_inserted_async() {
    let (e, _) = reject(
        "class C {\n  g(): Promise<i64> {\n    return 1;\n  }\n}\n\nexport function f(): i64 {\n  return 0;\n}\n",
    );
    assert_eq!(e.rule, Some("async-returns-promise"));
    assert!(e.fix.is_none());
}
