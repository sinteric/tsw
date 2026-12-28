use tsw_host::{Answer, Args, Cx, Engine, Error, GuestFn, Host, Kept, Program, Ret, Run, Stop};

const SRC: &str = r#"
type Next = () => i64;
type Named = { name: string; next: Next };
declare function later(f: Next): void;
declare function laterRow(row: Named): void;
declare function laterAll(fs: Next[]): void;
declare function laterSome(f: Next | null): void;
declare function runNow(f: Next): i64;
declare function askFor(make: () => Next): i64;
declare function ask(n: i64): Promise<i64>;
declare class Shop { onSold(f: Next): void; }
declare function shop(): Shop;
function counter(from: i64): Next {
  let n = from;
  return () => { n += 1; return n; }; // itself
}
class Box {
  constructor(readonly next: Next) {}
}
export function plain(n: i64): i64 {
  const next = counter(n);
  next();
  const got = next();
  later(() => got * 10);
  return runNow(() => got) + next();
}
export async function across(n: i64): Promise<string> {
  const next = counter(n);
  const said: string[] = [];
  const all = new Map<string, Next>();
  const note = (k: i64): void => { said.push(`${k}/${next()}`); };
  for (let i = 0; i < 3; i++) {
    all.set(`f${i}`, () => { i += 10; return i; });
    const base = next();
    later(() => base);
    note(await ask(i));
  }
  let sum = 0;
  for (const f of all.values()) sum += f() + f();
  return `${said.join(" ")} ${next()} ${sum}`;
}
export async function summed(n: i64): Promise<i64> {
  let sum: i64 = 0;
  const add = async (k: i64): Promise<i64> => {
    sum += k;
    sum += await ask(k);
    return sum;
  };
  const jobs = [add, add];
  for (const job of jobs) await job(n);
  const [a, b] = await Promise.all([add(1), add(2)]);
  return sum * 1000 + a + b;
}
export function many(n: i64): i64 {
  let last: i64 = 0;
  for (let i = 0; i < n; i++) {
    const next = counter(i);
    next();
    last = next();
  }
  return last;
}
export function alone(): void {
  const next = counter(0);
  later(next); // alone
}
export function used(): void {
  const next = counter(0);
  later(() => next() + 1); // used
}
export function deep(): void {
  const next = counter(0);
  const twice = () => next() * 2;
  const row = { name: "a", next: twice };
  const box = new Box(row.next);
  later(() => box.next()); // deep
}
export function inMap(): void {
  const all = new Map([["a", counter(0)]]);
  later(() => all.get("a")?.() ?? 0); // inMap
}
export function inRow(): void {
  laterRow({ name: "a", next: counter(0) }); // inRow
}
export function inList(): void {
  const fs = [() => 1, counter(0)];
  laterAll(fs); // inList
}
export function maybe(): void {
  const f = counter(0);
  laterSome(null);
  laterSome(f); // maybe
}
export function atOnce(): i64 {
  const f = counter(0);
  return runNow(f); // atOnce
}
export function toMethod(): void {
  const f = counter(0);
  shop().onSold(f); // toMethod
}
export function made(): i64 {
  return askFor(() => counter(0));
}
export function given(): Next {
  return counter(0);
}
export function givenRow(): Named {
  return { name: "a", next: counter(0) };
}
export async function givenLater(): Promise<Next> {
  await ask(1);
  return counter(0);
}
export async function afterWait(): Promise<void> {
  const next = counter(0);
  await ask(1);
  later(() => next()); // afterWait
  await ask(2);
}
"#;

const MEMORY: usize = 4 << 20;

type Data = Vec<Kept<(), i64>>;

struct Shop;

fn keep(cx: &mut Cx<'_, Data>, f: &GuestFn<(), i64>) -> Result<(), Error> {
    let k = cx.keep(f)?;
    cx.data_mut().push(k);
    Ok(())
}

#[derive(tsw_host::Record)]
struct Named {
    name: String,
    next: GuestFn<(), i64>,
}

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(), i64>| -> Result<(), Error> { keep(cx, &f) },
    );
    h.func(
        "laterRow",
        |cx: &mut Cx<'_, Data>, row: Named| -> Result<(), Error> {
            assert_eq!(row.name, "a", "the row crosses whole");
            keep(cx, &row.next)
        },
    );
    h.func(
        "laterAll",
        |cx: &mut Cx<'_, Data>, fs: Vec<GuestFn<(), i64>>| -> Result<(), Error> {
            fs.iter().try_for_each(|f| keep(cx, f))
        },
    );
    h.func(
        "laterSome",
        |cx: &mut Cx<'_, Data>, f: Option<GuestFn<(), i64>>| -> Result<(), Error> {
            f.iter().try_for_each(|f| keep(cx, f))
        },
    );
    h.func(
        "runNow",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(), i64>| -> Result<i64, Error> { cx.call(&f, ()) },
    );
    h.func(
        "askFor",
        |cx: &mut Cx<'_, Data>, make: GuestFn<(), GuestFn<(), i64>>| -> Result<i64, Error> {
            let f = cx.call(&make, ())?;
            cx.call(&f, ())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Data>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.func(
        "shop",
        |cx: &mut Cx<'_, Data>| -> Result<tsw_host::Res<Shop>, Error> { cx.new_res(Shop) },
    );
    h.resource::<Shop>().method(
        "onSold",
        |cx: &mut Cx<'_, Data>, _: tsw_host::Res<Shop>, f: GuestFn<(), i64>| -> Result<(), Error> {
            keep(cx, &f)
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

impl tsw_host::Resource for Shop {
    fn name() -> String {
        "Shop".to_owned()
    }
}

fn finish<A: Args, R: Ret>(p: &mut Program<Data>, name: &str, args: A) -> Result<R, Error> {
    let mut run = p.call_async::<A, R>(name, args)?;
    let mut asked = 0_i64;
    loop {
        match run {
            Run::Done(got) => return Ok(got),
            Run::Waiting(task) => {
                asked += 1;
                p.compact().expect("compacts");
                run = p.complete(task.waits()[0].ticket(), task, asked * 100)?;
            }
        }
    }
}

fn line_of(name: &str) -> usize {
    let at = SRC.lines().position(|l| l.ends_with(&format!("// {name}")));
    at.expect("a marked line") + 1
}

fn stops_there<R>(got: Result<R, Error>, name: &str, e: Engine) {
    let Err(Error::Trap(t)) = got else {
        panic!("{e:?} {name}: no stop");
    };
    assert_eq!(
        t.stop,
        Stop::Guest(tsw::TrapKind::Changes),
        "{e:?} {name}: {t:?}"
    );
    let site = t.site.expect("a place");
    assert_eq!(site.line, line_of(name), "{e:?} {name}");
}

#[test]
fn what_such_a_function_gave_goes_to_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<(i64,), i64>("plain", (5,)).expect("runs"), 15);
        p.compact().expect("compacts");
        let kept = std::mem::take(p.data_mut());
        for _ in 0..2 {
            assert_eq!(p.run(&kept[0], ()).expect("runs"), 70, "{e:?}");
        }
    }
}

#[test]
fn variables_live_on_across_awaits_and_compactions() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = finish(&mut p, "across", (5_i64,)).expect("runs");
        assert_eq!(got, "100/7 200/9 300/11 12 96", "{e:?}");
        let kept = std::mem::take(p.data_mut());
        let runs = kept.iter().map(|k| p.run(k, ()).expect("runs"));
        assert_eq!(runs.collect::<Vec<_>>(), [6, 8, 10], "{e:?}");
        let got: i64 = finish(&mut p, "summed", (7_i64,)).expect("runs");
        assert_eq!(got, 718_332, "{e:?}");
    }
}

#[test]
fn a_loop_that_makes_such_functions_keeps_little_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("many", (20_000,)).expect("runs");
        assert_eq!(got, 20_001, "{e:?}");
    }
}

#[test]
fn one_that_goes_to_the_host_stops_the_program_at_that_line() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for name in [
            "alone", "used", "deep", "inMap", "inRow", "inList", "maybe", "toMethod",
        ] {
            stops_there(p.call::<(), ()>(name, ()), name, *e);
            p.data_mut().clear();
        }
        stops_there(p.call::<(), i64>("atOnce", ()), "atOnce", *e);
        stops_there(finish::<_, ()>(&mut p, "afterWait", ()), "afterWait", *e);
        p.data_mut().clear();
        assert_eq!(p.call::<(i64,), i64>("plain", (5,)).expect("runs"), 15);
    }
}

#[test]
fn one_that_a_function_gives_the_host_stops_with_its_own_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        stops_there(p.call::<(), i64>("made", ()), "itself", *e);
        stops_there(p.call::<(), GuestFn<(), i64>>("given", ()), "itself", *e);
        stops_there(p.call::<(), Named>("givenRow", ()), "itself", *e);
        let got: Result<GuestFn<(), i64>, _> = finish(&mut p, "givenLater", ());
        stops_there(got, "itself", *e);
    }
}
