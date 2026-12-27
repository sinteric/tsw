use tsw::TrapKind;
use tsw_host::{
    Answer, Args, Async, Cx, Engine, Error, GuestFn, Host, HostFn, Kept, Program, Res, Resource,
    Ret, Run, Stop, Thrown, Ticket,
};

const SOURCE: &str = r#"
declare function load(n: i64): Promise<i64>;
async function twice(n: i64): Promise<i64> {
  const y = await load(n);
  console.log(`got ${n}`);
  return y * 2;
}
export async function both(a: i64): Promise<i64> {
  const [x, y] = await Promise.all([twice(a), load(a + 1)]);
  console.log("both");
  return x + y;
}
export async function each(a: i64): Promise<i64> {
  const xs = [a, a + 1, a + 2];
  const ys = await Promise.all(xs.map((x) => twice(x)));
  return ys.reduce((s, y) => s + y, 0);
}
export async function nested(a: i64): Promise<i64> {
  const [x, y] = await Promise.all([each(a), both(a + 10)]);
  return x * 1000 + y;
}
"#;

#[derive(Default)]
struct Data {
    asked: Vec<(i64, Ticket)>,
    said: Vec<String>,
    now: bool,
}

fn program(e: Engine, now: bool) -> Program<Data> {
    let mut h: Host<Data> = Host::new(e);
    h.namespace("console")
        .func("log", |cx: &mut Cx<'_, Data>, text: String| {
            cx.data_mut().said.push(text);
            Ok(())
        })
        .params(&["text"]);
    h.func_async("load", |cx: &mut Cx<'_, Data>, n: i64| {
        if cx.data().now {
            return match answer(n) {
                Ok(v) => Ok(Answer::Now(v)),
                Err(t) => Err(Thrown::new(t).into()),
            };
        }
        let ticket = cx.defer();
        cx.data_mut().asked.push((n, ticket));
        Ok(Answer::Later(ticket))
    })
    .params(&["n"]);
    let out = tsw::compile(SOURCE).unwrap_or_else(|err| panic!("{err}"));
    let data = Data {
        now,
        ..Data::default()
    };
    h.instantiate(&out, data)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn answer(n: i64) -> Result<i64, String> {
    if n < 0 {
        return Err(format!("no {n}"));
    }
    Ok(n * 10)
}

fn finished(
    p: &mut Program<Data>,
    (name, a): (&str, i64),
    pick: impl Fn(usize) -> usize,
) -> Result<i64, Error> {
    p.data_mut().said.clear();
    let mut run = p.call_async::<(i64,), i64>(name, (a,))?;
    loop {
        let task = match run {
            Run::Done(v) => return Ok(v),
            Run::Waiting(task) => task,
        };
        p.compact()?;
        assert_eq!(
            task.waits().len(),
            p.data().asked.len(),
            "one for each open answer"
        );
        let i = pick(task.waits().len());
        let (n, ticket) = p.data_mut().asked.remove(i);
        run = match answer(n) {
            Ok(v) => p.complete(ticket, task, v)?,
            Err(t) => p.refuse(ticket, task, Thrown::new(t))?,
        };
    }
}

#[test]
fn every_call_begins_and_the_answers_come_in_any_order() {
    for e in Engine::ALL {
        for (name, want) in [
            ("both", 60 + 40),
            ("each", 60 + 80 + 100),
            ("nested", 240_400),
        ] {
            let mut p = program(*e, true);
            let got = finished(&mut p, (name, 3), |_| 0);
            let got = got.unwrap_or_else(|err| panic!("{e:?} {name} now: {err}"));
            assert_eq!(got, want, "{e:?} {name} now");
            for way in 0..3 {
                let mut p = program(*e, false);
                let pick = |n: usize| [0, n - 1, n / 2][way];
                let got = finished(&mut p, (name, 3), pick);
                let got = got.unwrap_or_else(|err| panic!("{e:?} {name} {way}: {err}"));
                assert_eq!(got, want, "{e:?} {name} {way}");
            }
        }
    }
}

const MORE: &str = r#"
declare class Item { load(n: i64): Promise<string>; name(): string; }
declare function item(name: string): Item;
declare function load(n: i64): Promise<i64>;
declare function save(n: i64): Promise<void>;
declare function loader(): (n: i64) => Promise<i64>;
declare function later(f: (n: i64) => Promise<string>): void;

async function step(n: i64): Promise<i64> {
  try {
    const x = await load(n);
    console.log(`got ${n}`);
    return x;
  } finally {
    console.log(`end ${n}`);
  }
}
export async function some(a: i64, b: i64, c: i64): Promise<string> {
  try {
    const [x, , y] = await Promise.all([step(a), save(b), step(c)]);
    return `${x} ${y}`;
  } catch (e) {
    return e instanceof Error ? e.message : "?";
  }
}
export async function thrown(a: i64, b: i64): Promise<i64> {
  const [x, y] = await Promise.all([step(a), step(b)]);
  return x + y;
}
async function divided(n: i64): Promise<i64> {
  const x = await load(n);
  return idiv(100, x);
}
export async function stops(a: i64, b: i64): Promise<i64> {
  const [x, y] = await Promise.all([divided(a), step(b)]);
  return x + y;
}
async function long(n: i64): Promise<i64> {
  let sum = await load(1);
  for (let i = 0; i < n; i++) {
    sum += i;
  }
  return sum;
}
export async function budgets(n: i64): Promise<i64> {
  const [a, b] = await Promise.all([long(n), long(n)]);
  return a + b;
}
export async function begins(n: i64): Promise<i64> {
  const xs = Array.from({ length: n }, (_, i) => i);
  const ys = await Promise.all(xs.map((i) => load(i)));
  return ys.length;
}
export async function items(): Promise<string> {
  const names = ["a", "b", "c"];
  const xs = await Promise.all(names.map((n, i) => item(n).load(i)));
  const it = item("d");
  const [x, y] = await Promise.all([it.load(4), it.load(5)]);
  return `${xs.join(" ")} ${x} ${y} ${it.name()}`;
}
export async function values(): Promise<i64> {
  const get = loader();
  const add = async (n: i64): Promise<i64> => (await get(n)) + (await load(1));
  const [x, y] = await Promise.all([get(5), add(6)]);
  const zs = await Promise.all([1, 2].map(get));
  return x + y + zs.reduce((s, z) => s + z, 0);
}
export function keeps(k: i64): void {
  const all = [k, k + 1];
  later(async (n) => {
    const xs = await Promise.all(all.map(async (x) => `${await step(x)}:${n}`));
    return xs.join(" ");
  });
}
export async function many(n: i64): Promise<i64> {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const [a, b] = await Promise.all([load(i % 10), load(1)]);
    sum += a + b;
  }
  return sum;
}
export async function plain(a: i64): Promise<i64> {
  const x = await load(a);
  return x + (await load(a + 1));
}
export function sum(a: i64, b: i64): i64 {
  return a + b;
}
"#;

struct Item(String);

impl Resource for Item {
    fn name() -> String {
        "Item".to_owned()
    }
}

type Later = Kept<(i64,), Async<String>>;

#[derive(Default)]
struct Calls {
    asked: Vec<(i64, Ticket)>,
    said: Vec<String>,
    kept: Vec<Later>,
    now: bool,
}

fn asks<R>(cx: &mut Cx<'_, Calls>, n: i64, now: R) -> Answer<R> {
    if cx.data().now {
        return Answer::Now(now);
    }
    let ticket = cx.defer();
    cx.data_mut().asked.push((n, ticket));
    Answer::Later(ticket)
}

fn more(e: Engine, now: bool) -> Program<Calls> {
    let mut h: Host<Calls> = Host::new(e);
    h.max_memory(4 << 20);
    h.namespace("console")
        .func("log", |cx: &mut Cx<'_, Calls>, text: String| {
            cx.data_mut().said.push(text);
            Ok::<_, Error>(())
        });
    h.func("item", |cx: &mut Cx<'_, Calls>, name: String| {
        cx.new_res(Item(name))
    });
    let mut item = h.resource::<Item>();
    item.method(
        "name",
        |cx: &mut Cx<'_, Calls>, it: Res<Item>| -> Result<String, Error> {
            Ok(cx.res(it)?.0.clone())
        },
    );
    item.method_async(
        "load",
        |cx: &mut Cx<'_, Calls>, it: Res<Item>, n: i64| -> Result<Answer<String>, Error> {
            let name = cx.res(it)?.0.clone();
            Ok(asks(cx, n, format!("{name}{n}")))
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, Calls>, n: i64| -> Result<Answer<i64>, Error> {
            if n < 0 && cx.data().now {
                return Err(Thrown::new(format!("no {n}")).into());
            }
            Ok(asks(cx, n, n * 10))
        },
    );
    h.func_async("save", |cx: &mut Cx<'_, Calls>, n: i64| {
        Ok::<_, Error>(asks(cx, n, ()))
    });
    h.func("loader", |_: &mut Cx<'_, Calls>| {
        Ok::<_, Error>(HostFn::<(i64,), Async<i64>>::new_async(
            |cx: &mut Cx<'_, Calls>, n: i64| Ok::<_, Error>(asks(cx, n, n * 100)),
        ))
    });
    h.func(
        "later",
        |cx: &mut Cx<'_, Calls>, f: GuestFn<(i64,), Async<String>>| -> Result<(), Error> {
            let kept = cx.keep(&f)?;
            cx.data_mut().kept.push(kept);
            Ok(())
        },
    );
    let out = tsw::compile_with(
        MORE,
        &tsw::Options {
            call_stack: true,
            ..tsw::Options::default()
        },
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let data = Calls {
        now,
        ..Calls::default()
    };
    h.instantiate(&out, data)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn answered<R: Ret>(p: &mut Program<Calls>, mut run: Run<R>, order: &[i64]) -> Result<R, Error> {
    for n in order {
        let Run::Waiting(task) = run else {
            panic!("ended before {n} was answered");
        };
        let all = &mut p.data_mut().asked;
        let at = all.iter().position(|(k, _)| k == n);
        let (n, ticket) = all.remove(at.unwrap_or_else(|| panic!("nobody asked for {n}")));
        let import = task.waits().iter().find(|w| w.ticket() == ticket);
        let import = import.expect("the task waits for it").import().to_owned();
        run = match import.as_str() {
            _ if n < 0 => p.refuse(ticket, task, Thrown::new(format!("no {n}")))?,
            "save" => p.complete(ticket, task, ())?,
            "[method]Item.load" => p.complete(ticket, task, format!("it{n}"))?,
            _ => p.complete(ticket, task, n * 10)?,
        };
        if let Run::Waiting(task) = &run {
            assert_eq!(
                task.waits().len(),
                p.data().asked.len(),
                "one for each open answer"
            );
        }
        p.compact()?;
    }
    match run {
        Run::Done(v) => Ok(v),
        Run::Waiting(task) => panic!("still waits for {:?}", task.waits()),
    }
}

fn whole<A: Args, R: Ret>(
    p: &mut Program<Calls>,
    name: &str,
    args: A,
    order: &[i64],
) -> Result<R, Error> {
    let run = p.call_async::<A, R>(name, args)?;
    answered(p, run, order)
}

#[test]
fn the_first_error_comes_when_every_call_has_ended() {
    for e in Engine::ALL {
        for (order, said) in [([-1, 2, -3], "end -1,got 2"), ([-3, 2, -1], "end -3")] {
            let mut p = more(*e, false);
            let got: String = whole(&mut p, "some", (-1i64, 2i64, -3i64), &order)
                .unwrap_or_else(|err| panic!("{e:?}: {err}"));
            assert_eq!(got, format!("no {}", order[0]), "{e:?}");
            let lines = std::mem::take(&mut p.data_mut().said).join(",");
            assert!(lines.starts_with(&said[..6]), "{e:?}: {lines}");
            assert_eq!(lines.matches("end").count(), 2, "{e:?}: {lines}");
        }
        let mut p = more(*e, false);
        let got: String = whole(&mut p, "some", (1i64, 2i64, 3i64), &[3, 1, 2]).expect("runs");
        assert_eq!(got, "10 30", "{e:?}");
        assert_eq!(p.data().said, ["got 3", "end 3", "got 1", "end 1"], "{e:?}");
        let mut p = more(*e, true);
        let got: String = whole(&mut p, "some", (1i64, 2i64, -3i64), &[]).expect("runs");
        assert_eq!(got, "no -3", "{e:?}");
        assert_eq!(p.data().said, ["got 1", "end 1", "end -3"], "{e:?}");
    }
}

#[test]
fn an_error_that_nothing_catches_reaches_the_host_once() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let got = whole::<_, i64>(&mut p, "thrown", (-1i64, 2i64), &[-1, 2]);
        let Err(Error::Thrown(t)) = got else {
            panic!("{e:?}: {got:?}");
        };
        assert_eq!(t.message, "no -1", "{e:?}");
        let got = whole::<_, i64>(&mut p, "thrown", (1i64, 2i64), &[2, 1]);
        assert_eq!(got.expect("runs again"), 30, "{e:?}");
    }
}

#[test]
fn a_stop_in_one_call_ends_them_all() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let got = whole::<_, i64>(&mut p, "stops", (0i64, 2i64), &[0]);
        let Err(Error::Trap(t)) = got else {
            panic!("{e:?}: {got:?}");
        };
        assert_eq!(t.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        let line = t.site.as_ref().expect("a place").line;
        let text = MORE.lines().nth(line - 1).expect("a line");
        assert!(text.contains("idiv(100, x)"), "{e:?}: {text}");
        p.data_mut().asked.clear();
        assert_eq!(p.call::<_, i64>("sum", (1i64, 2i64)).expect("runs"), 3);
        let got = whole::<_, i64>(&mut p, "stops", (1i64, 2i64), &[2, 1]);
        assert_eq!(got.expect("runs again"), 30, "{e:?}");
    }
}

#[test]
fn a_ticket_that_the_task_does_not_wait_for_is_refused() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let one = p
            .call_async::<_, i64>("thrown", (1i64, 2i64))
            .expect("runs");
        let two = p
            .call_async::<_, i64>("thrown", (3i64, 4i64))
            .expect("runs");
        let (Run::Waiting(one), Run::Waiting(two)) = (one, two) else {
            panic!("{e:?}: both wait");
        };
        let ticket = two.waits()[0].ticket();
        let got = p.complete(ticket, one, 5i64).map(Run::done);
        assert!(matches!(got, Err(Error::Type(_))), "{e:?}: {got:?}");
        p.data_mut().asked.drain(..2);
        let got = answered(&mut p, Run::Waiting(two), &[4, 3]);
        assert_eq!(got.expect("runs"), 70, "{e:?}");
    }
}

#[test]
fn tasks_that_wait_side_by_side_keep_apart() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let one = p
            .call_async::<_, i64>("thrown", (1i64, 2i64))
            .expect("runs");
        let plain = p.call_async::<_, i64>("plain", (20i64,)).expect("runs");
        let two = p
            .call_async::<_, i64>("thrown", (3i64, 4i64))
            .expect("runs");
        assert_eq!(p.call::<_, i64>("sum", (1i64, 2i64)).expect("runs"), 3);
        let mut runs = [Some(one), Some(plain), Some(two)];
        for (i, n) in [(2, 4), (0, 1), (1, 20), (2, 3), (1, 21), (0, 2)] {
            let Some(Run::Waiting(task)) = runs[i].take() else {
                panic!("{e:?}: {i} waits");
            };
            let at = p.data().asked.iter().position(|(k, _)| *k == n);
            let (_, ticket) = p.data_mut().asked.remove(at.expect("asked"));
            runs[i] = Some(p.complete(ticket, task, n * 10).expect("goes on"));
            p.compact().expect("compacts");
        }
        let got = runs.map(|r| r.and_then(Run::done));
        assert_eq!(got, [Some(30), Some(410), Some(70)], "{e:?}");
    }
}

#[test]
fn the_budget_covers_what_an_answer_sets_going() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        p.set_budget(Some(60));
        let got = whole::<_, i64>(&mut p, "budgets", (50i64,), &[1, 1]);
        assert_eq!(got.expect("50 rounds each"), 2 * (10 + 1225), "{e:?}");
        let got = whole::<_, i64>(&mut p, "budgets", (70i64,), &[1]);
        let Err(Error::Trap(t)) = got else {
            panic!("{e:?}: {got:?}");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
        let mut p = more(*e, true);
        p.set_budget(Some(60));
        let got = whole::<_, i64>(&mut p, "budgets", (50i64,), &[]);
        assert!(got.is_err(), "{e:?}: both in one stretch: {got:?}");
        p.set_budget(Some(100));
        let got = whole::<_, i64>(&mut p, "begins", (30i64,), &[]);
        assert_eq!(got.expect("runs"), 30, "{e:?}");
        assert_eq!(p.budget_left().expect("reads"), Some(10), "{e:?}");
    }
}

#[test]
fn resources_and_function_values_begin_calls() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let got = whole::<_, String>(&mut p, "items", (), &[2, 0, 1, 5, 4]);
        assert_eq!(got.expect("runs"), "it0 it1 it2 it4 it5 d", "{e:?}");
        let mut p = more(*e, true);
        let got = whole::<_, String>(&mut p, "items", (), &[]);
        assert_eq!(got.expect("runs"), "a0 b1 c2 d4 d5 d", "{e:?}");
        let got = whole::<_, i64>(&mut p, "values", (), &[]);
        assert_eq!(got.expect("runs"), 500 + 610 + 300, "{e:?}");
        let mut p = more(*e, false);
        let got = whole::<_, i64>(&mut p, "values", (), &[6, 1, 5, 2, 1]);
        assert_eq!(got.expect("runs"), 50 + 70 + 30, "{e:?}");
    }
}

#[test]
fn a_kept_function_begins_calls_of_its_own() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        p.call::<_, ()>("keeps", (3i64,)).expect("runs");
        p.compact().expect("compacts");
        let kept = p.data_mut().kept.pop().expect("kept");
        for n in 0..3i64 {
            let run = p.start(&kept, (n,)).expect("starts");
            let got = answered(&mut p, run, &[4, 3]).expect("runs");
            assert_eq!(got, format!("30:{n} 40:{n}"), "{e:?}");
        }
    }
}

#[test]
fn groups_leave_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = more(*e, false);
        let mut run = p.call_async::<_, i64>("many", (3000i64,)).expect("runs");
        let mut turn = 0;
        while let Run::Waiting(task) = run {
            let at = turn % task.waits().len();
            turn += 1;
            let (n, ticket) = p.data_mut().asked.remove(at);
            run = p.complete(ticket, task, n).expect("goes on");
            if turn % 64 == 0 {
                p.compact().expect("compacts");
            }
        }
        assert_eq!(run.done(), Some(3000 / 10 * 45 + 3000), "{e:?}");
        let dropped = p.call_async::<_, i64>("many", (5i64,)).expect("runs");
        drop(dropped);
        p.compact().expect("compacts");
        assert_eq!(p.held().to_owned(), 0, "{e:?}");
    }
}
