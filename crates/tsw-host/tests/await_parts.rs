use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Record, Run, Stop, Thrown};

const SRC: &str = r#"
declare function ask(word: string): Promise<i64>;
declare function row(name: string): Promise<Row>;

type Row = { name: string; n: i64; tags: string[] };

function big(word: string, n: i64): string {
  return `${word}${n}`.repeat(3);
}

export async function parts(name: string): Promise<string> {
  const base: Row = { name, n: 1, tags: ["old", name] };
  const list = [big("a", 1), `${await ask("one")}`, big("b", 2), `${await ask("two")}`];
  const made: Row = { ...base, n: await grown(base), tags: [...base.tags, big("c", await ask("three"))] };
  const all = [...list, ...(await row(name)).tags, big("d", base.tags.length), `${await ask("four")}`];
  const text = `${big("e", 1)} ${await ask("five")} ${made.name.toUpperCase()} ${(await row("last")).name}`;
  return `${all.join()} ${made.name} ${made.n} ${made.tags.join()} ${text}`;
}

async function grown(row: Row): Promise<i64> {
  row.tags = ["new"];
  row.name = big("changed", 1);
  return (await ask("grown")) + (await ask("again"));
}

export async function tried(name: string): Promise<string> {
  const kept = big("k", 1);
  let sum = 1;
  try {
    sum += (await ask("first")) * 10 + (name === "" ? 0 : await ask(name));
  } catch (e) {
    return `${kept} ${sum} ${e instanceof Error ? e.message : ""} ${await ask("after")}`;
  }
  return `${kept} ${sum}`;
}

export async function stopped(n: i64): Promise<i64> {
  const xs = [n];
  xs[1 + n] = (await ask("value")) + n;
  return xs.length;
}

export async function spent(n: i64): Promise<i64> {
  let turns = 0;
  while ((await ask("more")) > 0 && turns < n) {
    turns += 1;
  }
  return turns;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Row {
    name: String,
    n: i64,
    tags: Vec<String>,
}

type Asked = Vec<String>;

fn program(e: Engine) -> Program<Asked> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Asked>::new(e);
    h.max_memory(4 << 20);
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Asked>, word: String| -> Result<Answer<i64>, Error> {
            cx.data_mut().push(word);
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.func_async(
        "row",
        |cx: &mut Cx<'_, Asked>, name: String| -> Result<Answer<Row>, Error> {
            cx.data_mut().push(format!("row {name}"));
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn answered(p: &mut Program<Asked>, mut run: Run<String>) -> String {
    loop {
        match run {
            Run::Done(text) => return text,
            Run::Waiting(task) => {
                p.compact().expect("compacts");
                let word = p.data().last().expect("something was asked").clone();
                run = match word.strip_prefix("row ") {
                    Some(name) => {
                        let row = Row {
                            name: format!("<{name}>"),
                            n: 0,
                            tags: vec![name.to_owned(), "row".to_owned()],
                        };
                        p.complete(task.waits()[0].ticket(), task, row)
                            .expect("goes on")
                    }
                    None => p
                        .complete(task.waits()[0].ticket(), task, word.len() as i64)
                        .expect("goes on"),
                };
            }
        }
    }
}

#[test]
fn what_was_worked_out_before_a_wait_is_there_after_a_compaction() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..200 {
            let run = p.call_async("parts", ("x".to_owned(),)).expect("starts");
            assert_eq!(
                answered(&mut p, run),
                "a1a1a1,3,b2b2b2,3,x,row,d1d1d1,4 x 10 new,c5c5c5 e1e1e1 4 X <last>",
                "{e:?}"
            );
            p.data_mut().clear();
        }
    }
}

#[test]
fn a_host_that_refuses_in_the_middle_leaves_the_rest_undone() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let run = p.call_async("tried", (String::new(),)).expect("starts");
        assert_eq!(answered(&mut p, run), "k1k1k1 51", "{e:?}");
        let run = p.call_async("tried", ("no".to_owned(),)).expect("starts");
        let Run::Waiting(task) = run else {
            panic!("it waits");
        };
        let Run::Waiting(task) = p
            .complete(task.waits()[0].ticket(), task, 5_i64)
            .expect("goes on")
        else {
            panic!("it waits again");
        };
        p.compact().expect("compacts");
        let run = p
            .refuse(task.waits()[0].ticket(), task, Thrown::new("closed"))
            .expect("goes on");
        assert_eq!(answered(&mut p, run), "k1k1k1 1 closed 5", "{e:?}");
    }
}

#[test]
fn a_stop_after_a_wait_names_its_own_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let run: Run<i64> = p.call_async("stopped", (0_i64,)).expect("starts");
        let Run::Waiting(task) = run else {
            panic!("it waits");
        };
        let Err(Error::Trap(trap)) = p.complete::<i64, i64>(task.waits()[0].ticket(), task, 7)
        else {
            panic!("an index past the end stops the program");
        };
        let site = trap.site.expect("it has a place");
        assert_eq!(
            &SRC[site.start..site.end],
            "xs[1 + n] = (await ask(\"value\")) + n",
            "{e:?}"
        );
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Stop), "{e:?}");
    }
}

#[test]
fn a_loop_whose_test_waits_gets_the_budget_anew_after_each_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.set_budget(Some(2));
        let mut run: Run<i64> = p.call_async("spent", (5_i64,)).expect("starts");
        let mut asked = 0;
        let turns = loop {
            match run {
                Run::Done(n) => break n,
                Run::Waiting(task) => {
                    asked += 1;
                    run = p
                        .complete(task.waits()[0].ticket(), task, 1_i64)
                        .expect("goes on");
                }
            }
        };
        assert_eq!((turns, asked), (5, 6), "{e:?}");
    }
}
