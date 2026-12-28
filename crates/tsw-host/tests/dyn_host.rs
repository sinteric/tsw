use tsw_host::{
    Answer, Cx, Engine, Error, Field, FuncType, GuestFn, Host, Kept, Res, Resource, Run, Ticket,
    Val, Wit,
};

struct Order {
    held: bool,
    why: String,
}

impl Resource for Order {
    fn name() -> String {
        "Order".into()
    }
}

type Handler = Kept<Vec<Val>, Option<Val>>;

#[derive(Default)]
struct St {
    handlers: Vec<Handler>,
    tickets: Vec<Ticket>,
    bad_result: bool,
}

fn callback(name: &str, params: Vec<Field>, result: Option<Wit>) -> Field {
    Field::new(
        name,
        Wit::Func(Box::new(FuncType {
            params,
            result,
            is_async: false,
        })),
    )
}

fn mode() -> Wit {
    Wit::Enum(Some("Mode".into()), vec!["read".into(), "edit".into()])
}

fn doc() -> Wit {
    Wit::Record(vec![
        Field::new("title", Wit::String),
        Field::new("size", Wit::S64),
    ])
}

fn hold() -> Wit {
    Wit::Tagged(
        Some("Hold".into()),
        tsw::Tag::default(),
        vec![
            ("flag".into(), vec![Field::new("flag", Wit::Bool)]),
            ("busy".into(), vec![Field::new("why", Wit::String)]),
        ],
    )
}

fn order() -> Wit {
    Wit::Handle("Order".into())
}

type Out = Result<Option<Val>, Error>;

fn held(cx: &mut Cx<'_, St>, args: Vec<Val>) -> Out {
    let [Val::Handle(h), value] = args.as_slice() else {
        return Err(Error::host(format!("held got {args:?}")));
    };
    let b = cx.res(Res::<Order>::from(*h))?;
    match value {
        Val::Tagged(k, fs) if k == "flag" => b.held = fs[0].1 == Val::Bool(true),
        Val::Tagged(k, fs) if k == "busy" => {
            b.held = true;
            if let Val::String(s) = &fs[0].1 {
                b.why.clone_from(s);
            }
        }
        v => return Err(Error::host(format!("held got {v:?}"))),
    }
    Ok(Some(Val::Handle(*h)))
}

fn why(cx: &mut Cx<'_, St>, b: Res<Order>) -> Result<String, Error> {
    let b = cx.res(b)?;
    Ok(if b.held { b.why.clone() } else { "on".into() })
}

fn describe(cx: &mut Cx<'_, St>, args: Vec<Val>) -> Out {
    if cx.data().bad_result {
        return Ok(Some(Val::S64(1)));
    }
    let [Val::Record(fs), Val::Enum(m)] = args.as_slice() else {
        return Err(Error::host(format!("describe got {args:?}")));
    };
    let parts: Vec<String> = fs
        .iter()
        .map(|(_, v)| match v {
            Val::String(s) => s.clone(),
            Val::S64(n) => n.to_string(),
            v => format!("{v:?}"),
        })
        .collect();
    Ok(Some(Val::String(format!("{}/{m}", parts.join("/")))))
}

fn each(cx: &mut Cx<'_, St>, args: Vec<Val>) -> Out {
    let Some(Val::Func(f)) = args.into_iter().next() else {
        return Err(Error::host("each got no function"));
    };
    let f = GuestFn::<Vec<Val>, Option<Val>>::from(f);
    let mut sum = 0;
    for k in 1..=3 {
        match cx.call(&f, vec![Val::S64(k)])? {
            Some(Val::S64(n)) => sum += n,
            v => return Err(Error::host(format!("the callback gave {v:?}"))),
        }
    }
    Ok(Some(Val::S64(sum)))
}

fn on_event(cx: &mut Cx<'_, St>, args: Vec<Val>) -> Out {
    let Some(Val::Func(f)) = args.into_iter().next() else {
        return Err(Error::host("onEvent got no function"));
    };
    let k = cx.keep(&GuestFn::<Vec<Val>, Option<Val>>::from(f))?;
    cx.data_mut().handlers.push(k);
    Ok(None)
}

fn load(cx: &mut Cx<'_, St>, args: Vec<Val>) -> Result<Answer<Option<Val>>, Error> {
    match args.as_slice() {
        [Val::S64(0)] => Ok(Answer::Now(Some(Val::String("now".into())))),
        [Val::S64(n)] if *n < 0 => Err(Error::host("no such id")),
        _ => {
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        }
    }
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "order",
        |cx: &mut Cx<'_, St>| -> Result<Res<Order>, Error> {
            cx.new_res(Order {
                held: false,
                why: String::new(),
            })
        },
    );
    h.resource::<Order>()
        .method_dyn(
            "held",
            vec![Field::new("self", order()), Field::new("value", hold())],
            Some(order()),
            held,
        )
        .method("why", why);
    h.func_dyn(
        "describe",
        vec![Field::new("doc", doc()), Field::new("mode", mode())],
        Some(Wit::String),
        describe,
    );
    h.func_dyn(
        "each",
        vec![callback(
            "f",
            vec![Field::new("k", Wit::S64)],
            Some(Wit::S64),
        )],
        Some(Wit::S64),
        each,
    );
    h.namespace("app").func_dyn(
        "on_event",
        vec![callback(
            "handler",
            vec![Field::new("times", Wit::S64)],
            Some(Wit::S64),
        )],
        None,
        on_event,
    );
    h.func_dyn_async(
        "load",
        vec![Field::new("id", Wit::S64)],
        Some(Wit::String),
        load,
    );
    h.export::<(i64,), i64>("run")
        .export_async::<(i64,), String>("fetch")
        .name_type("Doc", doc());
    h
}

const DECLS: &str = "type Doc = { title: string; size: i64 };
type Hold = { kind: \"flag\"; flag: boolean } | { kind: \"busy\"; why: string };
type Mode = \"read\" | \"edit\";
declare class Order {
  held(value: Readonly<Hold>): Order;
  why(): string;
}
declare function describe(doc: Readonly<Doc>, mode: Mode): string;
declare function each(f: (k: i64) => i64): i64;
declare function load(id: i64): Promise<string>;
declare function order(): Order;
declare namespace app {
  function onEvent(handler: (times: i64) => i64): void;
}
export declare function run(a: i64): i64;
export declare function fetch(a: i64): Promise<string>;
";

const APP: &str = r#"
export function run(n: i64): i64 {
  const b = order().held({ kind: "flag", flag: true }).held({ kind: "busy", why: "busy" });
  app.onEvent((times: i64): i64 => times * 7 + n);
  let out = each((k: i64): i64 => k * 10);
  if (describe({ title: "t", size: n }, "edit") === "t/5/edit") {
    out = out + 1000;
  }
  if (b.why() === "busy") {
    out = out + 100000;
  }
  return out;
}
export async function fetch(id: i64): Promise<string> {
  const s = await load(id);
  return s + "!";
}
"#;

fn program(e: Engine) -> tsw_host::Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn type_err<X>(r: Result<X, Error>) -> String {
    match r {
        Err(Error::Type(m)) => m,
        Err(e) => panic!("not a type error: {e}"),
        Ok(_) => panic!("no error"),
    }
}

#[test]
fn the_world_declares_functions_registered_from_data() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = tsw::World::from_declarations(DECLS).expect("reads back");
    assert_eq!(again.declarations(), DECLS);
}

#[test]
fn functions_registered_from_data_run_with_values() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<(i64,), i64>("run", (5,)).expect("run"),
            100_000 + 1000 + 60,
            "{e:?}"
        );
        assert_eq!(
            p.call::<Vec<Val>, Option<Val>>("run", vec![Val::S64(5)])
                .expect("run with values"),
            Some(Val::S64(101_060)),
            "{e:?}"
        );
        let (r, scope) = p.call_with::<u8, Vec<Val>, Option<Val>>(7, "run", vec![Val::S64(5)]);
        assert_eq!(
            r.expect("run with a scope"),
            Some(Val::S64(101_060)),
            "{e:?}"
        );
        assert_eq!(scope, 7, "{e:?}");
    }
}

#[test]
fn a_kept_callback_runs_with_values() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), i64>("run", (5,)).expect("run");
        let k = p.data_mut().handlers.pop().expect("a kept handler");
        assert_eq!(
            p.run(&k, vec![Val::S64(2)]).expect("run the handler"),
            Some(Val::S64(19)),
            "{e:?}"
        );
        let typed = p
            .call::<(i64,), i64>("run", (1,))
            .map(|_| p.data_mut().handlers.pop().expect("handler"))
            .expect("run");
        assert_eq!(
            p.run::<Vec<Val>, Option<Val>>(&typed, vec![Val::S64(3)])
                .expect("run"),
            Some(Val::S64(22)),
            "{e:?}"
        );
        let m = type_err(p.run(&k, vec![]));
        assert_eq!(m, "0 values where 1 go", "{e:?}");
        let m = type_err(p.run(&k, vec![Val::String("x".into())]));
        assert!(m.contains("does not fit"), "{e:?}: {m}");
    }
}

#[test]
fn an_async_function_from_data_answers_now_and_later() {
    for e in Engine::ALL {
        let mut p = program(*e);
        match p
            .call_async::<Vec<Val>, Option<Val>>("fetch", vec![Val::S64(0)])
            .expect("fetch")
        {
            Run::Done(v) => assert_eq!(v, Some(Val::String("now!".into())), "{e:?}"),
            _ => panic!("{e:?}: fetch waited"),
        }
        let Run::Waiting(task) = p
            .call_async::<Vec<Val>, Option<Val>>("fetch", vec![Val::S64(3)])
            .expect("fetch")
        else {
            panic!("{e:?}: fetch did not wait");
        };
        match p
            .complete(
                task.waits()[0].ticket(),
                task,
                Some(Val::String("later".into())),
            )
            .expect("complete")
        {
            Run::Done(v) => assert_eq!(v, Some(Val::String("later!".into())), "{e:?}"),
            _ => panic!("{e:?}: fetch did not finish"),
        }
        let Run::Waiting(task) = p
            .call_async::<(i64,), String>("fetch", (3,))
            .expect("fetch")
        else {
            panic!("{e:?}: fetch did not wait");
        };
        let m = type_err(p.complete(task.waits()[0].ticket(), task, Some(Val::S64(1))));
        assert!(m.contains("does not fit"), "{e:?}: {m}");
        match p.call_async::<Vec<Val>, Option<Val>>("fetch", vec![Val::S64(-1)]) {
            Err(Error::Host(m)) => assert_eq!(m.error.to_string(), "no such id", "{e:?}"),
            Err(err) => panic!("{e:?}: {err}"),
            Ok(_) => panic!("{e:?}: fetch ran"),
        }
    }
}

#[test]
fn values_that_do_not_fit_are_type_errors() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let m = type_err(p.call::<Vec<Val>, Option<Val>>("run", vec![]));
        assert_eq!(m, "0 values where 1 go", "{e:?}");
        let m = type_err(p.call::<Vec<Val>, Option<Val>>("run", vec![Val::S64(1), Val::S64(2)]));
        assert_eq!(m, "2 values where 1 go", "{e:?}");
        let m = type_err(p.call::<Vec<Val>, Option<Val>>("run", vec![Val::F64(1.0)]));
        assert!(m.contains("F64(1.0) does not fit S64"), "{e:?}: {m}");
        p.data_mut().bad_result = true;
        let m = type_err(p.call::<(i64,), i64>("run", (5,)));
        assert!(m.contains("S64(1) does not fit String"), "{e:?}: {m}");
        p.data_mut().bad_result = false;
        assert_eq!(
            p.call::<(i64,), i64>("run", (5,)).expect("run after"),
            101_060,
            "{e:?}"
        );
    }
}

#[test]
fn the_world_refuses_types_known_only_at_run_time() {
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.export::<Vec<Val>, Option<Val>>("run");
    let Err(Error::World(m)) = h.world() else {
        panic!("the world was built");
    };
    assert!(m.contains("`export` gives `run` no types"), "{m}");

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func(
        "each",
        |_: &mut Cx<'_, St>, _: GuestFn<Vec<Val>, Option<Val>>| -> Result<(), Error> { Ok(()) },
    )
    .params(&["f"]);
    let Err(Error::World(m)) = h.world() else {
        panic!("the world was built");
    };
    assert!(m.contains("register `each` with `func_dyn`"), "{m}");

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.name_type("Doc", Wit::S64);
    let Err(Error::World(m)) = h.world() else {
        panic!("the world was built");
    };
    assert!(
        m.contains(
            "only a record, a choice of numbers, a text type or a union of kinds, or an enum"
        ),
        "{m}"
    );

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.name_type("Doc", doc()).name_type("Doc", mode());
    let Err(Error::World(m)) = h.world() else {
        panic!("the world was built");
    };
    assert!(
        m.contains(
            "only a record, a choice of numbers, a text type or a union of kinds, or an enum"
        ),
        "{m}"
    );

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.name_type("Doc", doc())
        .name_type("Doc", Wit::Record(vec![Field::new("x", Wit::S64)]));
    let Err(Error::World(m)) = h.world() else {
        panic!("the world was built");
    };
    assert!(
        m.contains("two different types are both named `Doc`"),
        "{m}"
    );
}
