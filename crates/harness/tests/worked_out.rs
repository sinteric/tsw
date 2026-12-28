use std::fmt::Write as _;

use harness::{
    Checker, Export, Mode, Outcome, Program, Runner, Scalar, Value, exports, generated_text,
};

const ARGS: [(i64, f64, &str); 2] = [(3, 1.5, "a,b"), (0, -2.25, "")];

#[derive(Default, Debug)]
struct Seen {
    same: usize,
    stopped: usize,
    asked: usize,
    long: usize,
}

fn args_for(ex: &Export, (int, float, text): (i64, f64, &str)) -> Vec<Value> {
    let of = |p: &Scalar| match p {
        Scalar::I64 => Value::I64(int),
        Scalar::F64 => Value::F64(float.to_bits()),
        Scalar::Bool => Value::Bool(int > 0),
        Scalar::Str => Value::Str(text.to_owned()),
        Scalar::Void => Value::Void,
    };
    ex.params.iter().map(of).collect()
}

fn with_constant(src: &str, ex: &Export, args: &[Value]) -> String {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let (name, args) = (&ex.name, args.join(", "));
    format!(
        "{src}\nconst WORKED_OUT = {name}({args});\nexport function worked_out() {{ return WORKED_OUT; }}\n"
    )
}

fn load(runner: &Runner, src: &str) -> Result<(Program, Vec<Export>), tsw::CompileError> {
    let out = tsw::compile_with(src, &harness::options())?;
    let program = runner.load_with(&out.wasm, &out.interface);
    Ok((program.expect("loads"), exports(&out.interface)))
}

fn run(program: &mut Program, ex: &Export, args: &[Value]) -> Option<Outcome> {
    program.call(ex, args, Mode::Ready).ok()
}

fn constant_told(e: &tsw::CompileError, want: &Outcome, seen: &mut Seen) -> bool {
    match (e.rule, want) {
        (Some("constants-without-host"), _) => seen.asked += 1,
        (Some("constants-that-finish"), _) if e.msg.contains("this takes too long") => {
            seen.long += 1;
        }
        (Some("constants-that-finish"), Outcome::Trap(_)) if e.msg.contains("this stops") => {
            seen.stopped += 1;
        }
        (Some("constants-that-finish"), Outcome::Thrown(_)) if e.msg.contains("this throws") => {
            seen.stopped += 1;
        }
        _ => return false,
    }
    true
}

fn compare(runner: &Runner, src: &str, seen: &mut Seen) -> Result<(), String> {
    let (mut program, all) = load(runner, src).map_err(|e| e.to_string())?;
    let plain = |ex: &&Export| !ex.is_async && ex.ret != Scalar::Void;
    for ex in all.iter().filter(plain) {
        for given in ARGS {
            let args = args_for(ex, given);
            let Some(want) = run(&mut program, ex, &args) else {
                continue;
            };
            let src = with_constant(src, ex, &args);
            let got = match load(runner, &src) {
                Err(e) if constant_told(&e, &want, seen) => continue,
                Err(e) => return Err(format!("{src}\nruns to {want}, and as a constant: {e}")),
                Ok((mut program, all)) => {
                    let ex = all.iter().find(|ex| ex.name == "worked_out");
                    run(&mut program, ex.expect("it is exported"), &[])
                }
            };
            if got.as_ref() != Some(&want) {
                return Err(format!("{src}\nruns to {want}, and as a constant: {got:?}"));
            }
            seen.same += 1;
        }
    }
    Ok(())
}

fn through_a_call(src: &str) -> (String, usize) {
    let mut out = String::new();
    let mut routed = 0;
    let mut lines = src.lines();
    let mut within = false;
    while let Some(line) = lines.next() {
        let own = line.strip_prefix("export ").unwrap_or(line);
        let constant = own.starts_with("const ") && !within;
        within = line != "}" && (within || !constant && line.ends_with('{'));
        let listed = own.contains("LISTED") || own.contains("=>") || own.contains(" = \"");
        let at = line.find(" = ").filter(|_| constant && !listed);
        let Some(at) = at else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let mut text = line.to_owned();
        while !text.ends_with(';') {
            text.push('\n');
            text.push_str(lines.next().expect("the constant ends"));
        }
        let value = text[at + 3..].trim_end_matches(';');
        let _ = writeln!(out, "{} = workedOut(() => ({value}));", &text[..at]);
        routed += 1;
    }
    out.push_str("function workedOut<T>(f: () => T): T {\n  return f();\n}\n");
    (out, routed)
}

fn seeds(all: u64) -> std::ops::Range<u64> {
    let var = |name: &str, or: u64| {
        let set = std::env::var(name).ok();
        set.and_then(|v| v.parse().ok()).unwrap_or(or)
    };
    let from = var("TSW_WORKED_FROM", 0);
    from..from + var("TSW_WORKED_CASES", all)
}

#[test]
fn a_constant_has_the_value_that_the_running_call_gives() {
    let runner = Runner::new().expect("wasmtime starts");
    let mut seen = Seen::default();
    for seed in seeds(32) {
        let r = compare(&runner, &generated_text(seed), &mut seen);
        r.unwrap_or_else(|m| panic!("seed {seed}: {m}"));
    }
    eprintln!("{seen:?}");
    assert!(seen.same > seen.asked, "{seen:?}");
}

#[test]
fn constants_of_every_type_come_back_from_a_call() {
    let mut c = Checker::new()
        .expect("node and wasmtime start")
        .skipping_slow();
    let mut constants = 0;
    for seed in seeds(120) {
        let (src, routed) = through_a_call(&generated_text(seed));
        if routed > 0 {
            c.check(&src).unwrap_or_else(|m| panic!("seed {seed}: {m}"));
        }
        constants += routed;
    }
    eprintln!("{constants} constants");
    assert!(constants > 100, "{constants} constants test little");
}
