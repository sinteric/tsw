use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run};

const SRC: &str = r#"
type Row = { id: i64; tags: string[] };
type Listener = (n: i64) => void;
type Item = string | Row | null;
declare function later(f: () => i64): void;
declare function echoRow(row: Row): Row;
declare function echoFn(f: Listener): Listener;
declare function keepFn(f: Listener): void;
declare function keptFn(): Listener;
declare function ask(n: i64): Promise<i64>;
class Node {
  next: Node | null = null;
  constructor(readonly id: i64) {}
}
const FIRST: Row = { id: 1, tags: [] };
const SECOND: Row = { id: 1, tags: [] };
const NAMES: ReadonlyMap<Row, string> = new Map([[FIRST, "first"], [SECOND, "second"]]);
const LIST: readonly Row[] = [SECOND, FIRST, SECOND];
function heard(n: i64): void {}
function other(n: i64): void {}
const CALLS: ReadonlyMap<Listener, i64> = new Map([[heard, 1], [other, 2]]);
function rowsOf(n: i64): Row[] {
  return Array.from({ length: n }, (_, i) => ({ id: i % 3, tags: ["t"] }));
}
export async function across(n: i64): Promise<string> {
  const rows = rowsOf(n);
  const all = new Set(rows);
  const byRow = new Map(rows.map((r, i) => [r, i] as const));
  const nodes = [new Node(1), new Node(1)];
  nodes[0]!.next = nodes[1]!;
  const seen = new Set([nodes[1]!]);
  const own = (k: i64): void => {};
  const wide = (k: i64 | string): void => {};
  const fns = new Map<Listener, string>([[own, "own"], [heard, "heard"], [wide, "wide"]]);
  const items = new Set<Item>(["a", rows[0]!, null]);
  const said: string[] = [];
  for (let i = 0; i < 3; i++) {
    await ask(i);
    const right = rows.every((r, k) => all.has(r) && byRow.get(r) === k && rows.indexOf(r) === k);
    const next = nodes[0]!.next;
    const there = seen.has(next) && next === nodes[1];
    const kinds = `${items.has(rows[0]!)}/${items.has(rows[1]!)}/${items.has(null)}/${items.has("a")}`;
    const names = `${fns.get(own) ?? "-"}/${fns.get(heard) ?? "-"}/${fns.get(other) ?? "-"}/${fns.get(wide) ?? "-"}`;
    all.delete(rows[i]!);
    all.add(rows[i]!);
    all.add({ id: 0, tags: [] });
    said.push(`${right} ${there} ${kinds} ${names} ${all.size - n}`);
  }
  return said.join("; ");
}
export async function walked(n: i64): Promise<i64> {
  const rows = rowsOf(n);
  const all = new Set(rows);
  let met: i64 = 0;
  for (const r of all) {
    await ask(met);
    if (r === rows[met] && all.has(r)) met += 1;
    if (met % 2 === 0) all.delete(r);
  }
  return met * 100 + all.size;
}
export async function constants(): Promise<string> {
  const before = `${LIST[0] === SECOND} ${NAMES.get(FIRST) ?? "-"} ${NAMES.get(LIST[2]!) ?? "-"}`;
  await ask(1);
  const own: Row = { id: 1, tags: [] };
  return `${before} ${LIST[0] === LIST[2]} ${LIST[0] === LIST[1]} ${NAMES.has(own)} ${CALLS.get(other) ?? 0} ${LIST.indexOf(FIRST)}`;
}
export function keeps(n: i64): void {
  const rows = rowsOf(n);
  const all = new Set(rows);
  const last = rows[n - 1]!;
  const twin = { ...last };
  const listen = (k: i64): void => {};
  const heardBy = new Set<Listener>([listen, heard]);
  later(() => {
    let found: i64 = 0;
    for (const r of rows) if (all.has(r)) found += 1;
    const wrong = all.has(twin) || last === twin || heardBy.has(other);
    const fine = rows.includes(last) && heardBy.has(listen) && heardBy.has(heard);
    return wrong || !fine ? -1 : found;
  });
}
export function crossed(): string {
  const row: Row = { id: 1, tags: [] };
  const rows = [row, echoRow(row)];
  return `${rows[0] === rows[1]} ${rows.lastIndexOf(row)} ${echoFn(heard) === heard}`;
}
export function gives(): void {
  keepFn(heard);
}
export function comesBack(): string {
  const f = keptFn();
  return `${f === heard} ${f === other}`;
}
export function many(n: i64): i64 {
  let sum: i64 = 0;
  for (let i = 0; i < n; i++) {
    const rows = rowsOf(12);
    const all = new Set(rows);
    const f = (k: i64): void => { sum += k; };
    const fns = new Set<Listener>([f, f]);
    for (const g of fns) g(1);
    if (all.has(rows[11]!)) sum += all.size;
    if (fns.has(f)) sum += fns.size;
  }
  return sum;
}
"#;

const MEMORY: usize = 4 << 20;

#[derive(Default)]
struct Data {
    runs: Vec<Kept<(), i64>>,
    heard: Option<Kept<(i64,), ()>>,
}

#[derive(Clone, tsw_host::Record)]
struct Row {
    id: i64,
    tags: Vec<String>,
}

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(), i64>| -> Result<(), Error> {
            let kept = cx.keep(&f)?;
            cx.data_mut().runs.push(kept);
            Ok(())
        },
    );
    h.func(
        "echoRow",
        |_: &mut Cx<'_, Data>, row: Row| -> Result<Row, Error> { Ok(row) },
    );
    h.func(
        "echoFn",
        |_: &mut Cx<'_, Data>, f: GuestFn<(i64,), ()>| -> Result<GuestFn<(i64,), ()>, Error> {
            Ok(f)
        },
    );
    h.func(
        "keepFn",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), ()>| -> Result<(), Error> {
            let kept = cx.keep(&f)?;
            cx.data_mut().heard = Some(kept);
            Ok(())
        },
    );
    h.func(
        "keptFn",
        |cx: &mut Cx<'_, Data>| -> Result<Kept<(i64,), ()>, Error> {
            Ok(cx.data().heard.clone().expect("a function was kept"))
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Data>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, Data::default()).expect("instantiates")
}

fn finish<R: tsw_host::Ret>(p: &mut Program<Data>, name: &str, args: impl tsw_host::Args) -> R {
    let mut run = p.call_async(name, args).expect("starts");
    loop {
        match run {
            Run::Done(got) => return got,
            Run::Waiting(task) => {
                p.compact().expect("compacts");
                let ticket = task.waits()[0].ticket();
                run = p.complete(ticket, task, 1_i64).expect("goes on");
            }
        }
    }
}

#[test]
fn a_set_finds_the_same_ones_after_they_moved() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        for n in [3_i64, 8, 9, 200] {
            let got: String = finish(&mut p, "across", (n,));
            let one = |k: i64| format!("true true true/false/true/true own/heard/-/wide {}", k + 1);
            let want = [one(0), one(1), one(2)].join("; ");
            assert_eq!(got, want, "{e:?} {n}");
        }
    }
}

#[test]
fn a_walk_over_objects_goes_on_after_they_moved() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        assert_eq!(finish::<i64>(&mut p, "walked", (6_i64,)), 603, "{e:?} few");
        assert_eq!(
            finish::<i64>(&mut p, "walked", (40_i64,)),
            4020,
            "{e:?} many"
        );
    }
}

#[test]
fn a_constant_is_one_object_everywhere() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        let want = "true first second true false false 2 1";
        for _ in 0..2 {
            assert_eq!(finish::<String>(&mut p, "constants", ()), want, "{e:?}");
        }
    }
}

#[test]
fn a_kept_function_finds_what_it_holds() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        for n in [2_i64, 30] {
            p.call::<_, ()>("keeps", (n,)).expect("hands it over");
        }
        for round in 0..3 {
            for (i, want) in [2_i64, 30].into_iter().enumerate() {
                let f = p.data().runs[i].clone();
                let got = p.run(&f, ()).expect("runs");
                assert_eq!(got, want, "{e:?} round {round}");
            }
            p.compact().expect("compacts");
        }
    }
}

#[test]
fn an_object_that_comes_back_from_the_host_is_another_one() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        let got: String = p.call("crossed", ()).expect("runs");
        assert_eq!(got, "false 0 true", "{e:?}");
        p.call::<_, ()>("gives", ()).expect("hands it over");
        p.compact().expect("compacts");
        let got: String = p.call("comesBack", ()).expect("runs");
        assert_eq!(got, "true false", "{e:?}");
    }
}

#[test]
fn sets_of_objects_that_are_let_go_leave_no_memory_behind() {
    for e in [Engine::Wasmi, Engine::Wasmtime] {
        let mut p = program(e);
        for _ in 0..300 {
            let got: i64 = p.call("many", (50_i64,)).expect("runs");
            assert_eq!(got, 50 * 14, "{e:?}");
        }
    }
}
