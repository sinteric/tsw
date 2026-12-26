use harness::{Checker, Source, root, tsc};

const DIFFERS: &str = "differs";
const PARTS: usize = 4;

fn functions(area: &str) -> Vec<String> {
    let path = root().join(format!("tests/test262/{area}.ts"));
    let text = std::fs::read_to_string(&path).expect("readable source");
    text.split("\n\nexport ")
        .map(|one| format!("export {}\n", one.trim_start_matches("export ")))
        .collect()
}

fn areas() -> Vec<String> {
    let dir = std::fs::read_dir(root().join("tests/test262")).expect("the folder exists");
    let mut names: Vec<_> = dir
        .filter_map(|e| Some(e.ok()?.path().file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    names
}

fn different(checker: &mut Checker, all: &[String]) -> Vec<String> {
    let each = all.iter().filter_map(|src| checker.check(src).err());
    each.map(|m| m.what).collect()
}

fn compared(part: usize) {
    let mut checker = Checker::new().expect("node and wasmtime start");
    let mut wrong = vec![];
    for area in areas().iter().skip(part).step_by(PARTS) {
        let all = functions(area);
        if area == DIFFERS {
            let left = different(&mut checker, &all).len();
            assert_eq!(left, all.len(), "a function in {DIFFERS}.ts matches Node");
            continue;
        }
        match checker.check(&all.concat()) {
            Ok(r) => assert!(r.calls >= all.len(), "{area}: only {} calls", r.calls),
            Err(m) => {
                wrong.push(format!("{area}: {}", m.what));
                wrong.extend(different(&mut checker, &all));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn first_part_matches_node() {
    compared(0);
}

#[test]
fn second_part_matches_node() {
    compared(1);
}

#[test]
fn third_part_matches_node() {
    compared(2);
}

#[test]
fn fourth_part_matches_node() {
    compared(3);
}

#[test]
fn typescript_accepts_them() {
    let programs: Vec<_> = areas()
        .iter()
        .map(|a| Source::single(a, functions(a).concat()))
        .collect();
    let errors = tsc(&programs).expect("tsc runs");
    let shown: Vec<_> = errors
        .iter()
        .map(|e| format!("{}: {e}", programs[e.program].name))
        .collect();
    assert!(shown.is_empty(), "{}", shown.join("\n"));
}
