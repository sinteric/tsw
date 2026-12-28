use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"declare function later(f: (n: i64) => string): void;
declare function ask(): Promise<i64>;

type Row = { id: i64; tags: string[] };

const ROWS: Row[] = [
  { id: 1, tags: ["a", "b"] },
  { id: 2, tags: [] },
  { id: 3, tags: ["c"] },
];

function tagged(rows: Row[]): Row[] {
  const out: Row[] = [];
  for (const r of rows) if (r.tags.length > 0) out.push(r);
  return out;
}

function byId(rows: Row[]): Map<i64, Row> {
  const out = new Map<i64, Row>();
  for (const r of rows) out.set(r.id, r);
  return out;
}

function shown(rows: Row[]): string {
  return rows.map((r: Row) => `${r.id}${r.tags.join("")}`).join(",");
}

export function arm(): void {
  const some = tagged(ROWS);
  const map = byId(ROWS);
  later((n) => `${shown(some)} ${map.get(n)?.tags.length ?? -1} ${shown(ROWS)}`);
}

async function each(rows: Row[]): Promise<string> {
  let text = "";
  for (const r of rows) text += `${(await ask()) * r.id}${r.tags.join("")};`;
  return text;
}

export async function across(): Promise<string> {
  const map = byId(ROWS);
  map.set(9, { id: 9, tags: ["z"] });
  return (await each(ROWS)) + (await each([...map.values()]));
}

function part(rows: Row[], by: i64): i64 {
  return idiv(rows.length, by);
}

export function stops(by: i64): i64 {
  return part(ROWS, by);
}

export function spin(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const some = tagged(ROWS);
    some.pop();
    sum += some.length + shown(some).length;
  }
  return sum;
}
"#;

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

#[test]
fn a_kept_function_holds_what_was_read_from_a_constant() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", ()).expect("runs");
        let kept = p.data_mut().remove(0);
        for (n, tags) in [(1, 2), (2, 0), (7, -1)] {
            p.compact().expect("compacts");
            let got = p.run(&kept, (n,)).expect("runs");
            assert_eq!(got, format!("1ab,3c {tags} 1ab,2,3c"), "{e:?}");
        }
    }
}

#[test]
fn an_async_function_reads_a_constant_across_its_waits() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p.call_async::<_, String>("across", ()).expect("starts");
        let mut n = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    n += 1;
                    let ticket = task.waits()[0].ticket();
                    run = p.complete(ticket, task, n).expect("resumes");
                }
            }
        };
        assert_eq!(got, "1ab;4;9c;4ab;10;18c;63z;", "{e:?}");
    }
}

#[test]
fn a_stop_names_its_line_and_a_loop_of_calls_fits_the_limit() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (0_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(tsw::TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
        let got: i64 = p.call("spin", (20_000_i64,)).expect("fits the limit");
        assert_eq!(got, 80_000, "{e:?}");
    }
}
