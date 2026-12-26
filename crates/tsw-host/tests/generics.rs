use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
type Row = { id: i64; name: string; due: i64 };
type Note = { text: string | null };
declare function later(f: (by: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

function pick<T, K extends keyof T>(x: T, k: K): T[K] {
  return x[k];
}

function changed<T extends { id: i64 }>(x: T, patch: Partial<T>): T {
  return { ...x, ...patch };
}

class Repo<T extends { id: i64 }, K extends keyof T = keyof T> {
  all: T[] = [];
  key: K;

  constructor(key: K) {
    this.key = key;
  }

  add(x: T): void {
    this.all.push({ ...x, id: x.id + this.all.length });
  }

  shown(show: (v: T[K]) => string): string {
    return this.all.map((x) => show(x[this.key])).join();
  }
}

function listed<T, K extends keyof T>(xs: readonly T[], k: K, show: (v: T[K]) => string): string {
  return xs.map((x) => show(pick(x, k))).join();
}

export function read(row: Row): string {
  const note: Note = { text: null };
  const repo = new Repo<Row, "name">("name");
  repo.add(row);
  const names = repo.shown((v) => v.toUpperCase());
  return `${pick(row, "id") + 1} ${pick(row, "name").length} ${pick(note, "text") ?? "none"} ${names}`;
}

export function patched(row: Row, name: string): Row {
  return changed(row, { name, due: 7 });
}

export function arm(row: Row): void {
  const all = [row, changed(row, { name: "b" })];
  const again = changed(row, { name: "c" });
  later((by) => `${listed(all, "name", (v) => v.repeat(by))} ${pick(again, "name")} ${again.id}`);
}

async function each<T extends { id: i64 }>(xs: T[], done: (x: T, got: i64) => void): Promise<i64> {
  let sum = 0;
  for (const x of xs) {
    const got = await ask(x.id);
    done(x, got);
    sum += got;
  }
  return sum;
}

export async function across(row: Row): Promise<string> {
  const lines: string[] = [];
  const sum = await each([row, changed(row, { id: 9 })], (x, got) => {
    lines.push(`${x.name}${x.id}:${got}`);
  });
  return `${lines.join()} ${sum}`;
}

function taken<T extends string | i64>(all: (string | i64)[], at: i64, or: T): T {
  const x = all[at] ?? or;
  return x as T;
}

export function cast(at: i64): string {
  return taken<string>(["a", 2], at, "none");
}

export function spin(n: i64): i64 {
  let row = { id: 0, name: "a", due: 1 };
  for (let i = 0; i < n; i++) {
    row = changed(row, { id: pick(row, "id") + 1 });
  }
  return row.id;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    id: i64,
    name: String,
    due: i64,
}

type Later = Vec<Kept<(i64,), String>>;

fn row() -> Row {
    Row {
        id: 3,
        name: "ab".to_owned(),
        due: 1,
    }
}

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
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_record_of_the_host_goes_through_generics_and_back() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("read", (row(),)).expect("runs");
        assert_eq!(got, "4 2 none AB", "{e:?}");
        let got: Row = p.call("patched", (row(), "new".to_owned())).expect("runs");
        let want = Row {
            name: "new".to_owned(),
            due: 7,
            ..row()
        };
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn a_kept_function_and_an_await_keep_what_generics_made() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (row(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for (by, want) in [(1_i64, "ab,b c 3"), (2, "abab,bb c 3"), (1, "ab,b c 3")] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (by,)).expect("runs"), want, "{e:?}");
        }
        let mut run = p
            .call_async::<_, String>("across", (row(),))
            .expect("starts");
        let mut answers = [10_i64, 20].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("two questions");
                    run = p.complete(task, next).expect("resumes");
                }
            }
        };
        assert_eq!(got, "ab3:10,ab9:20 30", "{e:?}");
    }
}

#[test]
fn a_cast_to_a_type_parameter_tests_the_type_that_it_stands_for() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (at, want) in [(0_i64, "a"), (5, "none")] {
            let got: String = p.call("cast", (at,)).expect("runs");
            assert_eq!(got, want, "{e:?}");
        }
        let Err(Error::Trap(trap)) = p.call::<_, String>("cast", (1_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
    }
}

#[test]
fn a_loop_of_spreads_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got: i64 = p.call("spin", (20_000_i64,)).expect("runs");
            assert_eq!(got, 20_000, "{e:?}");
        }
    }
}
