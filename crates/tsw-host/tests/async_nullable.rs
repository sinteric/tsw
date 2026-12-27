use std::str::FromStr;

use tsw_host::{
    Answer, Async, Cx, Decimal, Engine, Enum, Error, Field, GuestFn, Host, Kept, Program, Res,
    Resource, Run, Task, Val, Wit,
};

const SRC: &str = r#"
type Mode = "read" | "edit";
declare class File {
  size(): i64;
}
declare class Win {
  choose(k: i64): Promise<File | null>;
}
declare function open(): Win;
declare function num(k: i64): Promise<i64 | null>;
declare function rate(k: i64): Promise<f64 | null>;
declare function yes(k: i64): Promise<boolean | null>;
declare function mode(k: i64): Promise<Mode | null>;
declare function amount(k: i64): Promise<decimal | null>;
declare function pick(k: i64): Promise<File | null>;
declare function guess(k: i64): Promise<i64 | null>;
declare function keep(f: (k: i64) => Promise<i64 | null>): void;
async function twice(k: i64): Promise<i64 | null> {
  const v = await num(k);
  if (v === null) {
    return null;
  }
  return v * 2;
}
export async function all(k: i64): Promise<string> {
  const a = await num(k);
  const b = await rate(k);
  const c = await yes(k);
  const d = await mode(k);
  const e = await amount(k);
  const f = await pick(k);
  const g = await open().choose(k);
  const t = await twice(k);
  const fs = f === null ? -1 : f.size();
  const gs = g === null ? -1 : g.size();
  const cs = c === null ? "none" : c ? "yes" : "no";
  const ds: string = d === null ? "none" : d;
  const es = e === null ? "none" : e.toString();
  return `${a ?? -1}|${b ?? -1.5}|${cs}|${ds}|${es}|${fs}|${gs}|${t ?? -1}`;
}
export async function findNum(k: i64): Promise<i64 | null> {
  return await twice(k);
}
export async function findRate(k: i64): Promise<f64 | null> {
  return await rate(k);
}
export async function findYes(k: i64): Promise<boolean | null> {
  return await yes(k);
}
export async function findMode(k: i64): Promise<Mode | null> {
  return await mode(k);
}
export async function findFile(k: i64): Promise<File | null> {
  return await pick(k);
}
export async function findGuess(k: i64): Promise<i64 | null> {
  const v = await guess(k);
  if (v === null) {
    return null;
  }
  return v + 1;
}
export function arm(base: i64): void {
  keep(async (k: i64): Promise<i64 | null> => {
    const v = await num(k);
    if (v === null) {
      return null;
    }
    return v + base;
  });
}
"#;

#[derive(Enum, Debug, Clone, Copy, PartialEq)]
enum Mode {
    Read,
    Edit,
}

struct File {
    size: i64,
}

impl Resource for File {
    fn name() -> String {
        "File".into()
    }
}

struct Win;

impl Resource for Win {
    fn name() -> String {
        "Win".into()
    }
}

#[derive(Default)]
struct St {
    now: bool,
    kept: Vec<Kept<(i64,), Async<Option<i64>>>>,
}

fn num(k: i64) -> Option<i64> {
    (k % 2 == 0).then_some(k + 1)
}

fn rate(k: i64) -> Option<f64> {
    (k % 3 != 0).then_some(k as f64 + 0.5)
}

fn yes(k: i64) -> Option<bool> {
    (k % 4 != 1).then_some(k % 2 == 0)
}

fn mode(k: i64) -> Option<Mode> {
    match k % 3 {
        0 => None,
        1 => Some(Mode::Read),
        _ => Some(Mode::Edit),
    }
}

fn amount(k: i64) -> Option<Decimal> {
    (k % 2 == 1).then(|| Decimal::from_str(&format!("{k}.25")).expect("decimal"))
}

fn has_file(k: i64) -> bool {
    k % 3 != 2
}

fn want(k: i64) -> String {
    let f = |x: Option<i64>| x.unwrap_or(-1).to_string();
    let b = rate(k).map_or("-1.5".to_owned(), |r| r.to_string());
    let c = yes(k).map_or("none", |y| if y { "yes" } else { "no" });
    let d = match mode(k) {
        None => "none",
        Some(Mode::Read) => "read",
        Some(Mode::Edit) => "edit",
    };
    let e = amount(k).map_or("none".to_owned(), |d| d.to_string());
    let fs = if has_file(k) { k * 10 } else { -1 };
    let gs = if has_file(k + 1) { (k + 1) * 10 } else { -1 };
    let t = num(k).map(|v| v * 2);
    format!("{}|{b}|{c}|{d}|{e}|{fs}|{gs}|{}", f(num(k)), f(t))
}

fn file(cx: &mut Cx<'_, St>, k: i64) -> Result<Option<Res<File>>, Error> {
    if has_file(k) {
        Ok(Some(cx.new_res(File { size: k * 10 })?))
    } else {
        Ok(None)
    }
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    macro_rules! answer {
        ($name:literal, $t:ty, $f:expr) => {
            h.func_async(
                $name,
                |cx: &mut Cx<'_, St>, k: i64| -> Result<Answer<$t>, Error> {
                    Ok(if cx.data().now {
                        Answer::Now($f(cx, k)?)
                    } else {
                        Answer::Later(cx.defer())
                    })
                },
            );
        };
    }
    answer!("num", Option<i64>, |_: &mut Cx<'_, St>, k| Ok::<_, Error>(
        num(k)
    ));
    answer!("rate", Option<f64>, |_: &mut Cx<'_, St>, k| Ok::<_, Error>(
        rate(k)
    ));
    answer!("yes", Option<bool>, |_: &mut Cx<'_, St>, k| Ok::<_, Error>(
        yes(k)
    ));
    answer!(
        "mode",
        Option<Mode>,
        |_: &mut Cx<'_, St>, k| Ok::<_, Error>(mode(k))
    );
    answer!("amount", Option<Decimal>, |_: &mut Cx<'_, St>, k| Ok::<
        _,
        Error,
    >(
        amount(k)
    ));
    answer!("pick", Option<Res<File>>, file);
    h.func("open", |cx: &mut Cx<'_, St>| -> Result<Res<Win>, Error> {
        cx.new_res(Win)
    });
    h.func_async(
        "[method]Win.choose",
        |cx: &mut Cx<'_, St>, _: Res<Win>, k: i64| -> Result<Answer<Option<Res<File>>>, Error> {
            Ok(if cx.data().now {
                Answer::Now(file(cx, k + 1)?)
            } else {
                Answer::Later(cx.defer())
            })
        },
    );
    h.func(
        "[method]File.size",
        |cx: &mut Cx<'_, St>, f: Res<File>| -> Result<i64, Error> { Ok(cx.res(f)?.size) },
    );
    h.func_dyn_async(
        "guess",
        vec![Field::new("k", Wit::S64)],
        Some(Wit::Option(Box::new(Wit::S64))),
        |cx: &mut Cx<'_, St>, args: Vec<Val>| -> Result<Answer<Option<Val>>, Error> {
            let [Val::S64(k)] = args[..] else {
                return Err(Error::host("guess takes one i64"));
            };
            Ok(if cx.data().now {
                Answer::Now(Some(guessed(k)))
            } else {
                Answer::Later(cx.defer())
            })
        },
    );
    h.func(
        "keep",
        |cx: &mut Cx<'_, St>, f: GuestFn<(i64,), Async<Option<i64>>>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h
}

fn guessed(k: i64) -> Val {
    Val::Option((k % 2 == 0).then(|| Box::new(Val::S64(k * 3))))
}

fn answer<R: tsw_host::Ret>(p: &mut Program<St>, task: Task<R>, k: i64) -> Run<R> {
    let r = match task.waits()[0].import() {
        "num" => p.complete(task.waits()[0].ticket(), task, num(k)),
        "rate" => p.complete(task.waits()[0].ticket(), task, rate(k)),
        "yes" => p.complete(task.waits()[0].ticket(), task, yes(k)),
        "mode" => p.complete(task.waits()[0].ticket(), task, mode(k)),
        "amount" => p.complete(task.waits()[0].ticket(), task, amount(k)),
        "pick" => {
            let f = if has_file(k) {
                Some(p.new_res(File { size: k * 10 }).expect("file"))
            } else {
                None
            };
            p.complete(task.waits()[0].ticket(), task, f)
        }
        "[method]Win.choose" => {
            let f = if has_file(k + 1) {
                Some(p.new_res(File { size: (k + 1) * 10 }).expect("file"))
            } else {
                None
            };
            p.complete(task.waits()[0].ticket(), task, f)
        }
        "guess" => p.complete(task.waits()[0].ticket(), task, Some(guessed(k))),
        o => panic!("waits on {o}"),
    };
    r.expect("completes")
}

fn finish<R: tsw_host::Ret>(p: &mut Program<St>, mut run: Run<R>, k: i64) -> R {
    for _ in 0..20 {
        match run {
            Run::Done(v) => return v,
            Run::Waiting(task) => {
                p.compact().expect("compact while waiting");
                run = answer(p, task, k);
            }
        }
    }
    panic!("more than 20 waits");
}

fn each(f: impl Fn(Engine, &mut Program<St>)) {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    for e in Engine::ALL {
        for now in [true, false] {
            let st = St {
                now,
                ..St::default()
            };
            let mut p = host(*e).instantiate(&out, st).expect("instantiates");
            f(*e, &mut p);
        }
    }
}

const KS: [i64; 6] = [0, 1, 2, 3, 4, 5];

#[test]
fn async_host_answers_of_nullable_numbers_and_handles_arrive_now_and_later() {
    each(|e, p| {
        for k in KS {
            let run = p.call_async::<(i64,), String>("all", (k,)).expect("starts");
            assert_eq!(finish(p, run, k), want(k), "{e:?} k={k}");
        }
    });
}

#[test]
fn async_exports_give_nullable_numbers_booleans_unions_and_handles() {
    each(|e, p| {
        for k in KS {
            let run = p
                .call_async::<(i64,), Option<i64>>("findNum", (k,))
                .expect("num");
            assert_eq!(finish(p, run, k), num(k).map(|v| v * 2), "{e:?} k={k}");
            let run = p
                .call_async::<(i64,), Option<f64>>("findRate", (k,))
                .expect("rate");
            assert_eq!(finish(p, run, k), rate(k), "{e:?} k={k}");
            let run = p
                .call_async::<(i64,), Option<bool>>("findYes", (k,))
                .expect("yes");
            assert_eq!(finish(p, run, k), yes(k), "{e:?} k={k}");
            let run = p
                .call_async::<(i64,), Option<Mode>>("findMode", (k,))
                .expect("mode");
            assert_eq!(finish(p, run, k), mode(k), "{e:?} k={k}");
            let run = p
                .call_async::<(i64,), Option<Res<File>>>("findFile", (k,))
                .expect("file");
            let got = finish(p, run, k).map(|f| p.res(f).expect("live file").size);
            assert_eq!(got, has_file(k).then_some(k * 10), "{e:?} k={k}");
        }
    });
}

#[test]
fn a_nullable_async_result_crosses_as_a_val() {
    each(|e, p| {
        for k in KS {
            let run = p
                .call_async::<Vec<Val>, Option<Val>>("findGuess", vec![Val::S64(k)])
                .expect("starts");
            let want = (k % 2 == 0).then(|| Box::new(Val::S64(k * 3 + 1)));
            assert_eq!(finish(p, run, k), Some(Val::Option(want)), "{e:?} k={k}");
        }
    });
}

#[test]
fn a_kept_async_function_gives_a_nullable_number() {
    each(|e, p| {
        p.call::<(i64,), ()>("arm", (100,)).expect("arm");
        let kept = p.data_mut().kept.clone();
        for k in KS {
            let run = p.start(&kept[0], (k,)).expect("starts");
            assert_eq!(finish(p, run, k), num(k).map(|v| v + 100), "{e:?} k={k}");
        }
    });
}

#[test]
fn an_answer_that_does_not_fit_the_nullable_result_is_refused() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, St::default())
            .expect("instantiates");
        let Ok(Run::Waiting(task)) = p.call_async::<(i64,), Option<i64>>("findNum", (2,)) else {
            panic!("{e:?}: does not wait");
        };
        let r = p.complete(task.waits()[0].ticket(), task, 5_i64);
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {:?}", r.err());
        let Ok(Run::Waiting(task)) =
            p.call_async::<Vec<Val>, Option<Val>>("findGuess", vec![Val::S64(2)])
        else {
            panic!("{e:?}: does not wait");
        };
        let r = p.complete(
            task.waits()[0].ticket(),
            task,
            Some(Val::Option(Some(Box::new(Val::Bool(true))))),
        );
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {:?}", r.err());
    }
}

#[test]
fn a_world_with_nullable_async_results_compiles_its_programs() {
    let with_export = |e: Engine| {
        let mut h = host(e);
        h.export_async::<(i64,), Option<i64>>("size");
        h
    };
    let w = with_export(Engine::Wasmi).world().expect("world");
    let decls = w.declarations();
    for line in [
        "declare function num(a: i64): Promise<i64 | null>;",
        "declare function yes(a: i64): Promise<boolean | null>;",
        "declare function pick(a: i64): Promise<File | null>;",
        "  choose(b: i64): Promise<File | null>;",
        "export declare function size(a: i64): Promise<i64 | null>;",
    ] {
        assert!(decls.contains(line), "{line} not in\n{decls}");
    }
    let app = r#"
export async function size(k: i64): Promise<i64 | null> {
  const f = await open().choose(k);
  if (f === null) {
    return null;
  }
  return f.size();
}
"#;
    let out = tsw::compile_for(app, &w).unwrap_or_else(|err| panic!("{err:?}"));
    for e in Engine::ALL {
        let mut p = with_export(*e)
            .instantiate(&out, St::default())
            .expect("instantiates");
        for k in KS {
            let run = p
                .call_async::<(i64,), Option<i64>>("size", (k,))
                .expect("starts");
            assert_eq!(
                finish(&mut p, run, k),
                has_file(k + 1).then_some((k + 1) * 10),
                "{e:?} k={k}"
            );
        }
    }
}
