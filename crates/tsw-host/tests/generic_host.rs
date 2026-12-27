use tsw_host::indexmap::IndexMap;
use tsw_host::{
    Answer, Cx, Dict, Engine, Error, Generic, GuestFn, Host, Res, Resource, Run, Ticket, Val,
    Value, ts_name,
};

struct Cell<V> {
    v: V,
}

impl<V: Value + Send + 'static> Resource for Cell<V> {
    fn name() -> String {
        format!("Cell<{}>", ts_name::<V>())
    }
}

type Sig = Cell<Generic<0>>;

#[derive(Default)]
struct St {
    seen: Vec<String>,
    fast: u32,
    tickets: Vec<(Ticket, Val)>,
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "cell",
        |cx: &mut Cx<'_, St>, v: Generic<0>| -> Result<Res<Sig>, Error> {
            let made = cx.res_name::<Sig>();
            cx.data_mut().seen.push(made);
            cx.new_res(Cell { v })
        },
    )
    .params(&["v"]);
    h.func(
        "cell<i64>",
        |cx: &mut Cx<'_, St>, v: i64| -> Result<Res<Sig>, Error> {
            cx.data_mut().fast += 1;
            cx.new_res(Cell {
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

const DECLS: &str = "declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function apply<T>(v: T, f: (a: T) => T): T;
declare function cell<T>(v: T): Cell<T>;
declare function later<T>(v: T): Promise<T>;
declare function pair<T, U>(a: T, b: U): U;
export declare function run(): i64;
export declare function wait(): Promise<i64>;
";

const APP: &str = r#"
type Pt = { x: i64; y: i64 };
export function run(): i64 {
  const a = cell<i64>(1);
  const p = cell<Pt>({ x: 1, y: 2 });
  p.set({ x: 3, y: 4 });
  const n = cell<Pt[]>([{ x: 5, y: 6 }]);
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
            ["Cell<Pt>", "Cell<Pt[]>", "pair<string, Pt>"],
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
        match p
            .complete(task.waits()[0].ticket(), task, Generic::<0>(v))
            .expect("complete")
        {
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

const PARTS: &str = r#"
type Pt = { x: i64; at: [i64, i64] };
export function run(): i64 {
  const s = cell<[string, f64]>(["p", 1.5]);
  s.set(["pq", 2.5]);
  const [word, half] = s.get();
  const xs = cell<[i64, i64][]>([[1, 2], [3, 4]]);
  xs.set([...xs.get(), [5, 6]]);
  const by = cell(new Map<string, [i64, boolean]>([["a", [7, true]]]));
  const p = cell<Pt | null>({ x: 8, at: [9, 10] });
  const deep = cell<[[i64, string], (string | null)[]]>([[11, ","], ["]", null]]);
  const second = pair<[string, "a,b" | "]"], Map<i64, [i64, i64]>>(["x", "]"], new Map([[1, [12, 13]]]));
  const f = apply<[i64, i64]>([14, 15], ([a, b]) => [b, a]);
  let sum = word.length * 100 + toI64(half * 2);
  for (const [a, b] of xs.get()) {
    sum += a * b;
  }
  sum += by.get().get("a")?.[0] ?? 0;
  sum += p.get()?.at[1] ?? 0;
  sum += deep.get()[0][0] + deep.get()[1].length;
  sum += second.get(1)?.[1] ?? 0;
  return sum * 100 + f[0];
}
export async function wait(): Promise<i64> {
  const got = await later<[i64, string]>([3, "abcd"]);
  return got[0] * got[1].length;
}
"#;

#[test]
fn a_type_argument_with_commas_of_its_own_is_one_argument() {
    for e in Engine::ALL {
        let h = host(*e);
        let w = h.world().expect("world");
        let out = tsw::compile_for(PARTS, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
        let mut p = h
            .instantiate(&out, St::default())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let sum = 205 + 2 + 12 + 30 + 7 + 10 + 13 + 13;
        assert_eq!(p.call::<(), i64>("run", ()).expect("run"), sum * 100 + 15);
        assert_eq!(
            p.data_mut().seen,
            [
                "Cell<[string, f64]>",
                "Cell<[i64, i64][]>",
                "Cell<Map<string, [i64, boolean]>>",
                "Cell<Pt | null>",
                "Cell<[[i64, string], (string | null)[]]>",
                "pair<[string, \"a,b\" | \"]\"], Map<i64, [i64, i64]>>",
            ],
            "{e:?}"
        );
        let Run::Waiting(task) = p.call_async::<(), i64>("wait", ()).expect("wait") else {
            panic!("{e:?}: wait did not wait");
        };
        let (_, v) = p.data_mut().tickets.pop().expect("a ticket");
        match p
            .complete(task.waits()[0].ticket(), task, Generic::<0>(v))
            .expect("complete")
        {
            Run::Done(n) => assert_eq!(n, 12, "{e:?}"),
            _ => panic!("{e:?}: wait did not finish"),
        }
    }
}

#[test]
fn a_type_is_named_the_same_by_the_host_and_the_program() {
    fn same<V: Value>(written: &str) {
        let name = ts_name::<V>();
        let src = format!(
            "type Pt = {{ x: i64 }};\ndeclare function none<T>(): T | null;\nexport function run(): boolean {{ return none<{written}>() === null; }}\n"
        );
        let out = tsw::compile(&src).unwrap_or_else(|err| panic!("{written}: {err:?}"));
        let all = &out.interface.imports;
        let want = format!("none<{name}>");
        assert!(all.iter().any(|i| i.name == want), "{want}: {all:?}");
    }
    same::<(String, f64)>("[string, f64]");
    same::<Vec<(i64, i64)>>("[i64, i64][]");
    same::<Vec<Vec<(i64, i64)>>>("[i64, i64][][]");
    same::<Vec<IndexMap<String, (i64, bool)>>>("Map<string, [i64, boolean]>[]");
    same::<Vec<Dict<IndexMap<String, i64>>>>("Record<string, i64>[]");
    same::<Vec<Option<(i64, i64)>>>("([i64, i64] | null)[]");
    same::<GuestFn<(i64,), i64>>("(n: i64) => i64");
    same::<(Vec<(i64, i64)>, Option<Vec<String>>)>("[[i64, i64][], string[] | null]");
}

#[test]
fn a_list_of_a_type_argument_is_named_as_the_program_names_it() {
    const SRC: &str = r#"
export function run(): i64 {
  const xs = twice<i64 | null>(null);
  const ys = twice<[i64, string]>([4, "b"]);
  const zs = twice<(n: i64) => i64>((n) => n + 1);
  return xs.length * 100 + (ys[1]?.[0] ?? 0) * 10 + zs.length;
}
export async function wait(): Promise<i64> {
  return 1;
}
"#;
    for e in Engine::ALL {
        let mut h = host(*e);
        h.func(
            "twice",
            |cx: &mut Cx<'_, St>, v: Generic<0>| -> Result<Vec<Generic<0>>, Error> {
                let name = cx.res_name::<Cell<Vec<Generic<0>>>>();
                cx.data_mut().seen.push(name);
                Ok(vec![v.clone(), v])
            },
        );
        let w = h.world().expect("world");
        let out = tsw::compile_for(SRC, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
        let mut p = h.instantiate(&out, St::default()).expect("link");
        assert_eq!(p.call::<(), i64>("run", ()).expect("run"), 242, "{e:?}");
        assert_eq!(
            p.data_mut().seen,
            [
                "Cell<(i64 | null)[]>",
                "Cell<[i64, string][]>",
                "Cell<((a: i64) => i64)[]>",
            ],
            "{e:?}"
        );
    }
}
