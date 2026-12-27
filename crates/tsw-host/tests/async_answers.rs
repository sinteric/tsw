use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Record, Run, Task};

#[derive(Record, Clone, Debug, PartialEq)]
struct Pt {
    x: i64,
    name: String,
    tag: Option<i64>,
}

const SRC: &str = r#"
type Pt = { x: i64; name: string; tag: i64 | null };
declare function text(k: i64): Promise<string>;
declare function point(k: i64): Promise<Pt>;
declare function maybe(k: i64): Promise<string | null>;
declare function tick(k: i64): Promise<void>;
export async function run(k: i64): Promise<string> {
  const a = await text(k);
  const p = await point(k);
  const m = await maybe(k);
  await tick(k);
  const b = await text(k + 1);
  return `${a}|${p.x}|${p.name}|${p.tag ?? -1}|${m ?? "none"}|${b}`;
}
"#;

fn text(k: i64) -> String {
    format!("text-{k}-{}", "x".repeat(usize::try_from(k).unwrap_or(0)))
}

fn point(k: i64) -> Pt {
    Pt {
        x: k * 2,
        name: format!("p{k}"),
        tag: (k % 2 == 1).then_some(k),
    }
}

fn maybe(k: i64) -> Option<String> {
    (k % 2 == 0).then(|| format!("m{k}"))
}

fn want(k: i64) -> String {
    let p = point(k);
    format!(
        "{}|{}|{}|{}|{}|{}",
        text(k),
        p.x,
        p.name,
        p.tag.unwrap_or(-1),
        maybe(k).unwrap_or_else(|| "none".to_owned()),
        text(k + 1)
    )
}

fn host(e: Engine) -> Host<bool> {
    let mut h = Host::<bool>::new(e);
    h.func_async(
        "text",
        |cx: &mut Cx<'_, bool>, k: i64| -> Result<Answer<String>, Error> {
            Ok(if *cx.data() {
                Answer::Now(text(k))
            } else {
                Answer::Later(cx.defer())
            })
        },
    )
    .func_async(
        "point",
        |cx: &mut Cx<'_, bool>, k: i64| -> Result<Answer<Pt>, Error> {
            Ok(if *cx.data() {
                Answer::Now(point(k))
            } else {
                Answer::Later(cx.defer())
            })
        },
    )
    .func_async(
        "maybe",
        |cx: &mut Cx<'_, bool>, k: i64| -> Result<Answer<Option<String>>, Error> {
            Ok(if *cx.data() {
                Answer::Now(maybe(k))
            } else {
                Answer::Later(cx.defer())
            })
        },
    )
    .func_async(
        "tick",
        |cx: &mut Cx<'_, bool>, _: i64| -> Result<Answer<()>, Error> {
            Ok(if *cx.data() {
                Answer::Now(())
            } else {
                Answer::Later(cx.defer())
            })
        },
    );
    h
}

fn answer(p: &mut Program<bool>, task: Task<String>, k: i64, texts: &mut i64) -> Run<String> {
    let r = match task.waits()[0].import() {
        "text" => {
            *texts += 1;
            p.complete(task.waits()[0].ticket(), task, text(k + *texts - 1))
        }
        "point" => p.complete(task.waits()[0].ticket(), task, point(k)),
        "maybe" => p.complete(task.waits()[0].ticket(), task, maybe(k)),
        "tick" => p.complete(task.waits()[0].ticket(), task, ()),
        o => panic!("waits on {o}"),
    };
    r.expect("completes")
}

fn drive(p: &mut Program<bool>, k: i64) -> String {
    let mut run = p.call_async::<(i64,), String>("run", (k,)).expect("starts");
    let mut texts = 0;
    for _ in 0..10 {
        match run {
            Run::Done(v) => return v,
            Run::Waiting(task) => run = answer(p, task, k, &mut texts),
        }
    }
    panic!("more than 10 waits");
}

#[test]
fn async_answers_of_every_shape_arrive_now_and_later() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    for e in Engine::ALL {
        for now in [true, false] {
            let mut p = host(*e).instantiate(&out, now).expect("instantiates");
            for k in [0_i64, 1, 7, 40] {
                assert_eq!(drive(&mut p, k), want(k), "{e:?} now={now} k={k}");
            }
        }
    }
}

#[test]
fn an_answer_of_the_wrong_shape_is_refused() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, false).expect("instantiates");
        let Ok(Run::Waiting(task)) = p.call_async::<(i64,), String>("run", (3,)) else {
            panic!("{e:?}: does not wait");
        };
        let r = p.complete(task.waits()[0].ticket(), task, 5_i64);
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {:?}", r.err());
    }
}
