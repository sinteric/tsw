use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Enum, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
type Row = { id: i64; size: i64; name: string; due: i64 | null };
type Side = "id" | "size";
declare function later(f: (side: Side) => string): void;
declare function ask(side: Side): Promise<Side>;

const PIXELS: Row = { id: 1, size: 20, name: "px", due: null };

class Ratio {
  over: i64 = 0;
  plain: i64 = 3;
  get value(): i64 {
    return idiv(12, this.over);
  }
}

export function read(row: Row, key: keyof Row): string {
  return `${row[key] ?? "none"} ${PIXELS[key] ?? "none"}`;
}

export function moved(row: Row, side: Side, by: i64): Row {
  const own = { ...row };
  own[side] += by;
  own["name"] += "!";
  return own;
}

export function arm(row: Row): void {
  const own = { ...row };
  later((side) => {
    const twice = { ...own };
    twice[side] *= 2;
    return `${own[side]} ${twice.id} ${twice.size}`;
  });
}

export async function across(row: Row): Promise<string> {
  const own = { ...row };
  let side: Side = "id";
  let out = "";
  for (let i = 0; i < 3; i++) {
    side = await ask(side);
    own[side] += 100;
    out += `${side} ${own[side]}; `;
  }
  return `${out}${own.id} ${own.size}`;
}

export function stops(over: i64, name: "value" | "plain"): i64 {
  const r = new Ratio();
  r.over = over;
  return r[name];
}

export function spin(n: i64): i64 {
  const p = { a: 0, b: 0, text: "" };
  for (let i = 0; i < n; i++) {
    p[i % 2 === 0 ? "a" : "b"] += 1;
    p["text"] = `${p[i % 3 === 0 ? "text" : "a"]}`;
  }
  return p.a * 10 + p.b;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    id: i64,
    size: i64,
    name: String,
    due: Option<i64>,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq)]
enum Side {
    Id,
    Size,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq)]
enum Key {
    Id,
    Size,
    Name,
    Due,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq)]
enum Part {
    Value,
    Plain,
}

type Later = Vec<Kept<(Side,), String>>;

fn row() -> Row {
    Row {
        id: 3,
        size: 5,
        name: "r".to_owned(),
        due: None,
    }
}

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(4 << 20);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(Side,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: Side| -> Result<Answer<Side>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_key_from_the_host_reads_and_sets_the_field_it_names() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (key, want) in [
            (Key::Id, "3 1"),
            (Key::Size, "5 20"),
            (Key::Name, "r px"),
            (Key::Due, "none none"),
        ] {
            let got: String = p.call("read", (row(), key)).expect("runs");
            assert_eq!(got, want, "{e:?} {key:?}");
        }
        let got: Row = p.call("moved", (row(), Side::Size, 4_i64)).expect("runs");
        let want = Row {
            size: 9,
            name: "r!".to_owned(),
            ..row()
        };
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_kept_function_and_an_await_keep_the_object_that_a_key_reads() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (row(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for (side, want) in [
            (Side::Id, "3 6 5"),
            (Side::Size, "5 3 10"),
            (Side::Id, "3 6 5"),
        ] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (side,)).expect("runs"), want, "{e:?}");
        }
        let mut run = p
            .call_async::<_, String>("across", (row(),))
            .expect("starts");
        let mut answers = [Side::Size, Side::Id, Side::Size].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("three questions");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "size 105; id 103; size 205; 103 205", "{e:?}");
    }
}

#[test]
fn only_the_getter_that_the_key_names_runs() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let four: i64 = p.call("stops", (3_i64, Part::Value)).expect("runs");
        assert_eq!(four, 4, "{e:?}");
        let plain: i64 = p.call("stops", (0_i64, Part::Plain)).expect("runs");
        assert_eq!(plain, 3, "{e:?}");
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (0_i64, Part::Value)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
    }
}

#[test]
fn a_loop_that_sets_by_key_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got: i64 = p.call("spin", (20_000_i64,)).expect("runs");
            assert_eq!(got, 110_000, "{e:?}");
        }
    }
}
