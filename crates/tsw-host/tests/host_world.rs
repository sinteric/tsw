use tsw_host::{
    Answer, Cx, Engine, Enum, Error, Generic, GuestFn, Host, Record, Res, Resource, Run, Ticket,
    Value, ts_name,
};

#[derive(Record, Debug, Clone, PartialEq)]
struct Doc {
    title: String,
    page_count: i64,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq)]
enum Mode {
    Read,
    Edit,
}

struct Counter {
    n: i64,
}

impl Resource for Counter {
    fn name() -> String {
        "Counter".into()
    }
}

struct Signal<V> {
    v: V,
}

impl<V: Value + Send + 'static> Resource for Signal<V> {
    fn name() -> String {
        format!("Signal<{}>", ts_name::<V>())
    }
}

#[derive(Default)]
struct St {
    saved: Vec<(Doc, Mode)>,
    tickets: Vec<Ticket>,
}

fn get<V: Value + Clone + Send + 'static>(
    cx: &mut Cx<'_, St>,
    s: Res<Signal<V>>,
) -> Result<V, Error> {
    Ok(cx.res(s)?.v.clone())
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.namespace("app")
        .func(
            "save_doc",
            |cx: &mut Cx<'_, St>, doc: Doc, mode: Mode| -> Result<bool, Error> {
                cx.data_mut().saved.push((doc, mode));
                Ok(true)
            },
        )
        .params(&["doc", "mode"])
        .func_async(
            "load_doc",
            |cx: &mut Cx<'_, St>, _id: i64| -> Result<Answer<Doc>, Error> {
                let t = cx.defer();
                cx.data_mut().tickets.push(t);
                Ok(Answer::Later(t))
            },
        )
        .params(&["id"]);
    h.func(
        "counter",
        |cx: &mut Cx<'_, St>, start: i64| -> Result<Res<Counter>, Error> {
            cx.new_res(Counter { n: start })
        },
    )
    .params(&["start"]);
    h.resource::<Counter>()
        .method(
            "bump_by",
            |cx: &mut Cx<'_, St>, c: Res<Counter>, by: i64| -> Result<i64, Error> {
                let c = cx.res(c)?;
                c.n += by;
                Ok(c.n)
            },
        )
        .params(&["by"]);
    h.func(
        "each",
        |cx: &mut Cx<'_, St>, f: GuestFn<(i64,), i64>| -> Result<i64, Error> {
            let mut sum = 0;
            for k in 1..=3 {
                sum += cx.call(&f, (k,))?;
            }
            Ok(sum)
        },
    )
    .params(&["f"]);
    h.func(
        "signal",
        |cx: &mut Cx<'_, St>, v: String| -> Result<Res<Signal<String>>, Error> {
            cx.new_res(Signal { v })
        },
    )
    .params(&["v"]);
    h.resource::<Signal<Generic<0>>>()
        .method("get", get::<Generic<0>>);
    h.resource::<Signal<String>>().method("get", get::<String>);
    h.export::<(i64,), i64>("run")
        .export_async::<(i64,), String>("fetch");
    h
}

const DECLS: &str = "type Doc = { title: string; pageCount: i64 };
type Mode = \"read\" | \"edit\";
declare class Counter {
  bumpBy(by: i64): i64;
}
declare class Signal<T> {
  get(): T;
}
declare function counter(start: i64): Counter;
declare function each(f: (a: i64) => i64): i64;
declare function signal(v: string): Signal<string>;
declare namespace app {
  function loadDoc(id: i64): Promise<Doc>;
  function saveDoc(doc: Doc, mode: Mode): boolean;
}
";

const APP: &str = r#"
export function run(n: i64): i64 {
  const c = counter(n);
  const d: Doc = { title: "t", pageCount: c.bumpBy(2) };
  const s = signal("abc");
  let out = each((k: i64): i64 => k * 10) + d.pageCount;
  if (app.saveDoc(d, "edit")) {
    out = out + 1000;
  }
  if (s.get() === "abc") {
    out = out + 100000;
  }
  return out;
}
export async function fetch(id: i64): Promise<string> {
  const d = await app.loadDoc(id);
  return d.title + ":" + `${d.pageCount}`;
}
"#;

#[test]
fn the_host_gives_its_world_from_its_registrations() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
}

#[test]
fn a_script_written_to_the_world_compiles_against_it_and_runs() {
    for e in Engine::ALL {
        let h = host(*e);
        let w = h.world().expect("world");
        let src = format!("{}{APP}", w.declarations());
        let out = tsw::compile_for(&src, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
        let mut p = h
            .instantiate(&out, St::default())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(
            p.call::<(i64,), i64>("run", (5,)).expect("run"),
            100_000 + 1000 + 60 + 7,
            "{e:?}"
        );
        assert_eq!(
            p.data_mut().saved,
            vec![(
                Doc {
                    title: "t".into(),
                    page_count: 7
                },
                Mode::Edit
            )],
            "{e:?}"
        );
        let Run::Waiting(task) = p
            .call_async::<(i64,), String>("fetch", (3,))
            .expect("fetch")
        else {
            panic!("{e:?}: fetch did not wait");
        };
        let doc = Doc {
            title: "x".into(),
            page_count: 4,
        };
        match p.complete(task, doc).expect("complete") {
            Run::Done(s) => assert_eq!(s, "x:4", "{e:?}"),
            _ => panic!("{e:?}: fetch did not finish"),
        }
    }
}

#[test]
fn a_script_that_strays_from_the_world_is_refused() {
    let w = host(Engine::Wasmi).world().expect("world");
    let decls = w
        .declarations()
        .replace("counter(start: i64)", "counter(start: string)");
    let src = format!(
        "{decls}export function run(n: i64): i64 {{ return n; }}\nexport async function fetch(id: i64): Promise<string> {{ return \"\"; }}\n"
    );
    let err = refused(&src, &w);
    assert_eq!(err.rule, Some("host-from-world"), "{err:?}");
    assert!(
        err.msg
            .contains("declare function counter(start: i64): Counter;"),
        "{err:?}"
    );
    let err = refused(
        &format!(
            "{}export function other(): i64 {{ return 1; }}\n",
            w.declarations()
        ),
        &w,
    );
    assert_eq!(err.rule, Some("export-matches-world"), "{err:?}");
}

fn refused(src: &str, w: &tsw::World) -> tsw::CompileError {
    match tsw::compile_for(src, w) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e,
    }
}

fn world_err(h: &Host<St>) -> String {
    match h.world() {
        Ok(_) => panic!("the world was built"),
        Err(Error::World(m)) => m,
        Err(e) => panic!("another error: {e}"),
    }
}

#[test]
fn a_generic_resource_needs_its_generic_methods() {
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.resource::<Signal<String>>().method("get", get::<String>);
    assert!(
        world_err(&h).contains("register `Signal`'s methods for `Signal<Generic<0>>` too"),
        "{}",
        world_err(&h)
    );
}

#[test]
fn the_world_refuses_a_wrong_registration() {
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func("one", |_: &mut Cx<'_, St>, _: i64| -> Result<(), Error> {
        Ok(())
    })
    .params(&["a", "b"]);
    assert_eq!(
        world_err(&h),
        "`one` takes 1 parameters, and `params` names 2"
    );

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.resource::<Counter>()
        .method("bump", |_: &mut Cx<'_, St>, n: i64| -> Result<i64, Error> {
            Ok(n)
        });
    assert!(
        world_err(&h).contains("where a method of `Counter` takes its `Res<Counter>`"),
        "{}",
        world_err(&h)
    );

    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func("[static]x", |_: &mut Cx<'_, St>| -> Result<(), Error> {
        Ok(())
    });
    assert!(world_err(&h).contains("is not a name a world gives"));

    #[derive(Record)]
    #[tsw(name = "Doc")]
    struct Other {
        x: i64,
    }
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func("a", |_: &mut Cx<'_, St>, _: Doc| -> Result<(), Error> {
        Ok(())
    })
    .func("b", |_: &mut Cx<'_, St>, o: Other| -> Result<i64, Error> {
        Ok(o.x)
    });
    assert!(
        world_err(&h).contains("two different types are both named `Doc`"),
        "{}",
        world_err(&h)
    );
}
