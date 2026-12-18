use tsw_host::{
    Answer, Cx, Engine, Error, Generic, GuestFn, Host, Res, Resource, Run, Ticket, Val, Value,
    ts_name,
};

struct Signal<V> {
    v: V,
}

impl<V: Value + Send + 'static> Resource for Signal<V> {
    fn name() -> String {
        format!("Signal<{}>", ts_name::<V>())
    }
}

type Sig = Signal<Generic<0>>;

#[derive(Default)]
struct St {
    seen: Vec<String>,
    fast: u32,
    tickets: Vec<(Ticket, Val)>,
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "signal",
        |cx: &mut Cx<'_, St>, v: Generic<0>| -> Result<Res<Sig>, Error> {
            let made = cx.res_name::<Sig>();
            cx.data_mut().seen.push(made);
            cx.new_res(Signal { v })
        },
    )
    .params(&["v"]);
    h.func(
        "signal<i64>",
        |cx: &mut Cx<'_, St>, v: i64| -> Result<Res<Sig>, Error> {
            cx.data_mut().fast += 1;
            cx.new_res(Signal {
                v: Generic(Val::S64(v)),
            })
        },
    );
    h.resource::<Sig>()
        .method(
            "get",
            |cx: &mut Cx<'_, St>, s: Res<Sig>| -> Result<Generic<0>, Error> {
                Ok(cx.res(s)?.v.clone())
            },
        )
        .method(
            "set",
            |cx: &mut Cx<'_, St>, s: Res<Sig>, v: Generic<0>| -> Result<(), Error> {
                cx.res(s)?.v = v;
                Ok(())
            },
        )
        .params(&["v"]);
    h.func(
        "pair",
        |cx: &mut Cx<'_, St>, _a: Generic<0>, b: Generic<1>| -> Result<Generic<1>, Error> {
            let args = cx.type_args().join(", ");
            cx.data_mut().seen.push(format!("pair<{args}>"));
            Ok(b)
        },
    )
    .params(&["a", "b"]);
    h.func(
        "apply",
        |cx: &mut Cx<'_, St>,
         v: Generic<0>,
         f: GuestFn<(Generic<0>,), Generic<0>>|
         -> Result<Generic<0>, Error> { cx.call(&f, (v,)) },
    )
    .params(&["v", "f"]);
    h.func_async(
        "later",
        |cx: &mut Cx<'_, St>, v: Generic<0>| -> Result<Answer<Generic<0>>, Error> {
            let t = cx.defer();
            cx.data_mut().tickets.push((t, v.0));
            Ok(Answer::Later(t))
        },
    )
    .params(&["v"]);
    h.export::<(), i64>("run").export_async::<(), i64>("wait");
    h
}

const DECLS: &str = "declare class Signal<T> {
  get(): T;
  set(v: T): void;
}
declare function apply<T>(v: T, f: (a: T) => T): T;
declare function later<T>(v: T): Promise<T>;
declare function pair<T, U>(a: T, b: U): U;
declare function signal<T>(v: T): Signal<T>;
export declare function run(): i64;
export declare function wait(): Promise<i64>;
";

const APP: &str = r#"
type Pt = { x: i64; y: i64 };
export function run(): i64 {
  const a = signal<i64>(1);
  const p = signal<Pt>({ x: 1, y: 2 });
  p.set({ x: 3, y: 4 });
  const n = signal<Pt[]>([{ x: 5, y: 6 }]);
  const s = pair<string, Pt>("a", { x: 10, y: 0 });
  const k = apply<Pt>({ x: 7, y: 0 }, (v: Pt): Pt => ({ x: v.x * 2, y: v.y }));
  let y: i64 = 0;
  const first = n.get()[0];
  if (first !== null) {
    y = first.y;
  }
  return a.get() + p.get().x * 10 + y * 100 + s.x * 1000 + k.x * 10000;
}
export async function wait(): Promise<i64> {
  const p = await later<Pt>({ x: 2, y: 3 });
  return p.x * p.y;
}
"#;

fn program(e: Engine) -> tsw_host::Program<St> {
    let h = host(e);
    let w = h.world().expect("world");
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn a_generic_registration_declares_the_generic_world() {
    assert_eq!(
        host(Engine::Wasmi).world().expect("world").declarations(),
        DECLS
    );
}

#[test]
fn a_generic_registration_serves_every_type_the_script_uses() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            p.call::<(), i64>("run", ()).expect("run"),
            1 + 30 + 600 + 10_000 + 140_000,
            "{e:?}"
        );
        assert_eq!(
            p.data_mut().seen,
            ["Signal<Pt>", "Signal<Pt[]>", "pair<string, Pt>"],
            "{e:?}"
        );
        assert_eq!(p.data_mut().fast, 1, "{e:?}");
    }
}

#[test]
fn a_generic_async_function_is_answered_with_a_value_of_its_type() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let Run::Waiting(task) = p.call_async::<(), i64>("wait", ()).expect("wait") else {
            panic!("{e:?}: wait did not wait");
        };
        let (_, v) = p.data_mut().tickets.pop().expect("a ticket");
        match p.complete(task, Generic::<0>(v)).expect("complete") {
            Run::Done(n) => assert_eq!(n, 6, "{e:?}"),
            _ => panic!("{e:?}: wait did not finish"),
        }
    }
}

fn link_err(h: &Host<St>, src: &str) -> String {
    let out = tsw::compile(src).unwrap_or_else(|err| panic!("{err:?}"));
    match h.instantiate(&out, St::default()) {
        Ok(_) => panic!("linked, but should not"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_generic_registration_that_does_not_fit_the_import_is_refused() {
    let h = host(Engine::Wasmi);
    let err = link_err(
        &h,
        "declare function pair<T, U>(a: T, b: U): T;\nexport function run(): i64 { return pair<i64, string>(1, \"x\"); }\n",
    );
    assert!(err.contains("`pair<i64, string>`"), "{err}");
    let err = link_err(
        &h,
        "declare function pair<T>(a: T, b: T): T;\nexport function run(): i64 { return pair<i64>(1, 2); }\n",
    );
    assert!(err.contains("the host gives no `pair<i64>`"), "{err}");
}

#[test]
fn a_value_that_does_not_fit_the_type_argument_fails_the_call() {
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "make",
            |_: &mut Cx<'_, St>, _v: Generic<0>| -> Result<Generic<0>, Error> {
                Ok(Generic(Val::String("not a point".into())))
            },
        );
        let out = tsw::compile(
            "type Pt = { x: i64; y: i64 };\ndeclare function make<T>(v: T): T;\nexport function run(): i64 { return make<Pt>({ x: 1, y: 2 }).x; }\n",
        )
        .unwrap_or_else(|err| panic!("{err:?}"));
        let mut p = h.instantiate(&out, St::default()).expect("link");
        let err = p.call::<(), i64>("run", ()).expect_err("a wrong value");
        assert!(err.to_string().contains("does not fit"), "{e:?}: {err}");
    }
}

#[test]
fn an_instance_with_no_generic_registration_has_no_world() {
    let mut h = Host::<St>::new(Engine::Wasmi);
    h.func(
        "box<i64>",
        |_: &mut Cx<'_, St>, v: i64| -> Result<i64, Error> { Ok(v) },
    );
    match h.world() {
        Ok(_) => panic!("the world was built"),
        Err(Error::World(m)) => assert!(
            m.contains("the host gives `box<i64>`, but no `box` with type parameters"),
            "{m}"
        ),
        Err(e) => panic!("another error: {e}"),
    }
}
