use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run};

#[derive(Record, Debug, PartialEq, Clone)]
struct At {
    x: f64,
    y: Option<f64>,
}

#[derive(Record, Debug, PartialEq, Clone)]
struct Todo {
    title: String,
    due: Option<String>,
    count: Option<i64>,
    at: Option<At>,
    tags: Option<Vec<String>>,
}

const SRC: &str = r#"
type At = { x: f64; y?: f64 };
type Todo = { title: string; due?: string; count?: i64; at?: At; tags?: string[] };
declare function save(t: Todo): void;
declare function find(n: i64): Todo | null;
declare function load(n: i64): Promise<Todo>;
declare function later(f: (t: Todo) => string): void;
export function add(title: string, count?: i64): i64 {
  const t: Todo = { title };
  save(t);
  if (count != null) {
    t.count = count;
  }
  save({ ...t, due: "mon", at: { x: 1 } });
  return t.count ?? -1;
}
export function due(n: i64): string {
  const t = find(n);
  return `${t?.title ?? "none"} ${t?.due?.length ?? -1} ${t?.at?.y ?? 0.5} ${t?.tags?.[0] ?? "no tag"}`;
}
export function maybe(n: i64): i64 | null {
  return find(n)?.count ?? null;
}
export function same(t: Todo): Todo {
  t.count ??= 7;
  return t;
}
export function empty(t: Todo): Todo {
  const { due = "later", ...rest } = t;
  return { ...rest, due };
}
export async function loaded(n: i64): Promise<string> {
  const t = await load(n);
  const u = await load(n + 1);
  return `${t.due ?? "-"} ${u.due ?? "-"} ${u.at?.x ?? -1}`;
}
export function keep(word?: string): void {
  later((t) => `${t.title} ${t.due ?? word ?? "never"}`);
}
"#;

fn todo(n: i64) -> Todo {
    Todo {
        title: format!("t{n}"),
        due: (n > 1).then(|| "friday".to_owned()),
        count: (n > 2).then_some(n),
        at: (n > 1).then(|| At {
            x: 2.0,
            y: (n > 2).then_some(0.25),
        }),
        tags: (n > 2).then(|| vec!["a".to_owned()]),
    }
}

struct State {
    saved: Vec<Todo>,
    kept: Vec<Kept<(Todo,), String>>,
}

fn program(e: Engine) -> Program<State> {
    let mut h = Host::<State>::new(e);
    h.func(
        "save",
        |cx: &mut Cx<'_, State>, t: Todo| -> Result<(), Error> {
            cx.data_mut().saved.push(t);
            Ok(())
        },
    );
    h.func(
        "find",
        |_: &mut Cx<'_, State>, n: i64| -> Result<Option<Todo>, Error> {
            Ok((n > 0).then(|| todo(n)))
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, State>, n: i64| -> Result<Answer<Todo>, Error> {
            Ok(if n > 1 {
                Answer::Now(todo(n))
            } else {
                Answer::Later(cx.defer())
            })
        },
    );
    h.func(
        "later",
        |cx: &mut Cx<'_, State>, f: GuestFn<(Todo,), String>| -> Result<(), Error> {
            let f = cx.keep(&f)?;
            cx.data_mut().kept.push(f);
            Ok(())
        },
    );
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let state = State {
        saved: vec![],
        kept: vec![],
    };
    h.instantiate(&out, state).expect("instantiate")
}

#[test]
fn what_a_program_leaves_out_reaches_the_host_as_none() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let add = |p: &mut Program<State>, count: Option<i64>| {
            let args = ("buy".to_owned(), count);
            p.call::<(String, Option<i64>), i64>("add", args)
                .expect("add")
        };
        assert_eq!(add(&mut p, None), -1, "{e:?}");
        assert_eq!(add(&mut p, Some(4)), 4, "{e:?}");
        let bare = Todo {
            title: "buy".to_owned(),
            due: None,
            count: None,
            at: None,
            tags: None,
        };
        let dated = |count| Todo {
            due: Some("mon".to_owned()),
            count,
            at: Some(At { x: 1.0, y: None }),
            ..bare.clone()
        };
        assert_eq!(
            p.data().saved,
            [bare.clone(), dated(None), bare.clone(), dated(Some(4))],
            "{e:?}"
        );
    }
}

#[test]
fn what_the_host_leaves_out_is_missing_in_the_program() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let due = [0, 1, 2, 3].map(|n| p.call::<(i64,), String>("due", (n,)).expect("due"));
        assert_eq!(
            due,
            [
                "none -1 0.5 no tag",
                "t1 -1 0.5 no tag",
                "t2 6 0.5 no tag",
                "t3 6 0.25 a"
            ],
            "{e:?}"
        );
        let maybe = [0, 2, 3].map(|n| p.call::<(i64,), Option<i64>>("maybe", (n,)).expect("maybe"));
        assert_eq!(maybe, [None, None, Some(3)], "{e:?}");
        for n in 1..4 {
            let t = todo(n);
            let same = p.call::<(Todo,), Todo>("same", (t.clone(),)).expect("same");
            let count = t.count.or(Some(7));
            assert_eq!(same, Todo { count, ..t.clone() }, "{e:?}");
            let full = p.call::<(Todo,), Todo>("empty", (t.clone(),));
            let due = t.due.clone().or(Some("later".to_owned()));
            assert_eq!(full.expect("empty"), Todo { due, ..t }, "{e:?}");
        }
    }
}

#[test]
fn a_missing_value_waits_and_is_kept() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let run = p
            .call_async::<(i64,), String>("loaded", (1,))
            .expect("loaded");
        let Run::Waiting(task) = run else {
            panic!("{e:?}: the first load waits");
        };
        let Run::Done(v) = p
            .complete(task.waits()[0].ticket(), task, todo(1))
            .expect("complete")
        else {
            panic!("{e:?}: the second load is answered at once");
        };
        assert_eq!(v, "- friday 2", "{e:?}");
        for word in [None, Some("soon".to_owned())] {
            p.call::<(Option<String>,), ()>("keep", (word,))
                .expect("keep");
        }
        let kept = std::mem::take(&mut p.data_mut().kept);
        let said: Vec<String> = kept
            .iter()
            .map(|f| p.run(f, (todo(1),)).expect("run"))
            .collect();
        assert_eq!(said, ["t1 never", "t1 soon"], "{e:?}");
    }
}
