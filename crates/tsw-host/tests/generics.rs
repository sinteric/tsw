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

class Shelf<S> {
  own: S;
  seen: i64 = 0;

  constructor(own: S) {
    this.own = own;
  }

  turned<T>(f: (own: S) => T): Shelf<T> {
    return new Shelf(f(this.own));
  }

  async asked<T>(x: T, n: i64): Promise<T> {
    const got = await ask(n);
    this.seen += got;
    return x;
  }

  at<T>(xs: T[], i: i64): T {
    this.seen += 1;
    return xs[i]!;
  }
}

export function hold(row: Row): void {
  const shelf = new Shelf(row).turned((r) => r.name).turned((s) => [s, s]);
  const line = <T,>(x: T, by: i64): string => `${`${x}`.repeat(by)}${row.due}`;
  later((by) => `${shelf.own.join()} ${line(row.name, by)} ${line(row.id, by)}`);
}

export async function waits(row: Row): Promise<string> {
  const shelf = new Shelf(row);
  let sum = 0;
  const kept = async <T,>(x: T, left: i64): Promise<T[]> => {
    const got = await shelf.asked(x, left);
    sum += left;
    return left > 1 ? [got, got] : [got];
  };
  const names = await kept(row.name, 2);
  const rows = await kept(row, 1);
  return `${names.join()} ${rows[0]?.id ?? 0} ${sum} ${shelf.seen}`;
}

export function past(i: i64): i64 {
  const at = <T,>(xs: T[]): T => new Shelf(0).at(xs, i);
  return at([1, 2]) + at(["a", "b"]).length;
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
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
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

#[test]
fn generic_methods_and_local_generics_live_past_their_call() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("hold", (row(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for (by, want) in [(1_i64, "ab,ab ab1 31"), (2, "ab,ab abab1 331")] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (by,)).expect("runs"), want, "{e:?}");
        }
        let mut run = p
            .call_async::<_, String>("waits", (row(),))
            .expect("starts");
        let mut answers = [10_i64, 20].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("two questions");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "ab,ab 3 3 30", "{e:?}");
    }
}

#[test]
fn a_stop_in_a_generic_method_names_its_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<_, i64>("past", (1_i64,)).expect("runs"),
            3,
            "{e:?}"
        );
        let Err(Error::Trap(trap)) = p.call::<_, i64>("past", (2_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
        let line = trap.site.expect("a place").line;
        let text = SRC.lines().nth(line - 1).unwrap_or_default();
        assert_eq!(text.trim(), "return xs[i]!;", "{e:?}");
    }
}
