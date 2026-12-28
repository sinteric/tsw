use std::collections::BTreeMap;

use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
declare function later(f: (id: i64) => string): void;
declare function ask(): Promise<i64>;

interface Row { readonly id: i64; readonly name: string }
interface Names { find: (id: i64) => string; seen: ReadonlySet<Row> }

function rows(n: i64): Row[] {
  return Array.from({ length: n }, (_, id) => ({ id, name: `row ${id * id}` }));
}
function names(all: Row[]): Names {
  const by = new Map(all.map((r) => [r.id, r] as const));
  return { find: (id) => by.get(id)?.name ?? "none", seen: new Set(all) };
}
function finder(all: Row[]): (id: i64) => string {
  const { find } = names(all);
  return (id) => `<${find(id)}>`;
}

const ROWS = rows(5);
const NAMES = names(ROWS);
const FIND = finder(ROWS);
const COUNTS = new Map(ROWS.map((r) => [r.name, r.id] as const));
const SHARE = (parts: i64): i64 => idiv(ROWS.length, parts);
const EACH = SHARE(2);

export function all(): readonly Row[] {
  return ROWS;
}

export function counts(): ReadonlyMap<string, i64> {
  return COUNTS;
}

export function find(id: i64): string {
  return `${FIND(id)} ${NAMES.seen.has(ROWS[1]!)} ${NAMES.seen.has(rows(2)[1]!)} ${EACH}`;
}

export function arm(): void {
  later(FIND);
  later((id) => `${NAMES.find(id)} ${NAMES.seen.has(ROWS[2]!)} ${COUNTS.get("row 9") ?? 0}`);
}

export async function across(): Promise<string> {
  let out = "";
  for (const [name, id] of COUNTS) {
    const n = await ask();
    out += `${name}:${FIND(id + n)};`;
  }
  return out;
}

export function stops(n: i64): i64 {
  return SHARE(n);
}

export function spin(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += FIND(i % 5).length + NAMES.seen.size + ROWS.length;
  }
  return sum;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    id: i64,
    name: String,
}

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(4 << 20);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(i64,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>| -> Result<Answer<i64>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn row(id: i64) -> Row {
    Row {
        id,
        name: format!("row {}", id * id),
    }
}

#[test]
fn the_values_cross_to_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let want: Vec<Row> = (0..5).map(row).collect();
        for _ in 0..2 {
            let got: Vec<Row> = p.call("all", ()).expect("runs");
            assert_eq!(got, want, "{e:?}");
            p.compact().expect("compacts");
        }
        let got: BTreeMap<String, i64> = p.call("counts", ()).expect("runs");
        let want: BTreeMap<String, i64> = want.into_iter().map(|r| (r.name, r.id)).collect();
        assert_eq!(got, want, "{e:?}");
        let got: String = p.call("find", (3_i64,)).expect("runs");
        assert_eq!(got, "<row 9> true false 2", "{e:?}");
    }
}

#[test]
fn the_host_keeps_a_function_that_a_constant_holds() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", ()).expect("runs");
        let made = p.data_mut().remove(1);
        let own = p.data_mut().remove(0);
        for (id, name) in [(4, "row 16"), (0, "row 0"), (7, "none")] {
            p.compact().expect("compacts");
            let got = p.run(&own, (id,)).expect("runs");
            assert_eq!(got, format!("<{name}>"), "{e:?}");
            let got = p.run(&made, (id,)).expect("runs");
            assert_eq!(got, format!("{name} true 3"), "{e:?}");
        }
        drop(own);
        p.compact().expect("compacts");
        let got: String = p.call("find", (1_i64,)).expect("runs");
        assert_eq!(got, "<row 1> true false 2", "{e:?}");
    }
}

#[test]
fn a_walk_goes_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p.call_async::<_, String>("across", ()).expect("starts");
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let ticket = task.waits()[0].ticket();
                    run = p.complete(ticket, task, 1_i64).expect("resumes");
                }
            }
        };
        let want = "row 0:<row 1>;row 1:<row 4>;row 4:<row 9>;row 9:<row 16>;row 16:<none>;";
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_stop_names_its_line_and_a_loop_of_calls_fits_the_limit() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<_, i64>("stops", (5_i64,)).expect("runs"), 1);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (0_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
        let got: i64 = p.call("spin", (20_000_i64,)).expect("fits the limit");
        assert_eq!(got, 344_000, "{e:?}");
    }
}
