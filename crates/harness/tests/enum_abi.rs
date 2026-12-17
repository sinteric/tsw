use harness::guest::{InStore, from_wasmtime, to_wasmtime};
use tsw::Wit;
use tsw_host::canon::{self, Flat, Guest, Val};
use wasmtime::{Engine, Linker, Module, Store, Val as W};

const SRC: &str = "type Size = \"small\" | \"medium\" | \"large\";
type Item = { name: string; size: Size; spare: Size };
type Wide = BIG;

export function bigger(s: Size): Size {
  switch (s) {
    case \"small\":
      return \"medium\";
    case \"medium\":
    case \"large\":
      return \"large\";
  }
}

export function count(xs: Item[], s: Size): i64 {
  let n = 0;
  for (const x of xs) {
    if (x.size === s || x.spare === s) {
      n = n + 1;
    }
  }
  return n;
}

export function upsize(x: Item): Item {
  return { name: x.name, size: bigger(x.size), spare: x.size };
}

export function sizes(xs: Item[]): Size[] {
  return xs.map((x) => x.size);
}

export function orSmall(s: Size | null): Size {
  return s ?? \"small\";
}

export function maybeBig(k: i64): Size | null {
  return k > 0 ? \"large\" : null;
}

export function wide(w: Wide): Wide {
  return w === \"c299\" ? \"c0\" : \"c299\";
}
";

fn source() -> String {
    let cases: Vec<String> = (0..300).map(|i| format!("\"c{i}\"")).collect();
    SRC.replace("BIG", &cases.join(" | "))
}

fn start() -> Wasm {
    let out = tsw::compile(&source()).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, ());
    let inst = Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiate");
    Wasm {
        store,
        inst,
        iface: out.interface,
    }
}

struct Wasm {
    store: Store<()>,
    inst: wasmtime::Instance,
    iface: tsw::Interface,
}

impl Wasm {
    fn guest(&mut self) -> InStore<'_, ()> {
        InStore {
            store: &mut self.store,
            inst: self.inst,
        }
    }

    fn raw(&mut self, name: &str, args: &[W]) -> wasmtime::Result<Vec<W>> {
        let f = self
            .inst
            .get_func(&mut self.store, name)
            .unwrap_or_else(|| panic!("no export {name}"));
        let mut r = vec![W::I32(0); f.ty(&self.store).results().len()];
        f.call(&mut self.store, args, &mut r)?;
        Ok(r)
    }

    fn call(&mut self, name: &str, args: &[Val]) -> wasmtime::Result<Option<Val>> {
        let item = self.iface.export(name).expect("in the interface").clone();
        let args: Vec<Val> = args
            .iter()
            .zip(&item.params)
            .map(|(v, w)| canon::fit(w, v.clone()))
            .collect::<Result<_, _>>()?;
        let flat = canon::lower_args(&mut self.guest(), &item.params, &args)?;
        let r = from_wasmtime(&self.raw(name, &to_wasmtime(&flat))?)?;
        canon::take_result(&mut self.guest(), item.result.as_ref(), &r)
    }
}

fn s(x: &str) -> Val {
    Val::Str(x.into())
}

fn item(name: &str, size: &str, spare: &str) -> Val {
    Val::Record(vec![
        ("name".into(), s(name)),
        ("size".into(), s(size)),
        ("spare".into(), s(spare)),
    ])
}

fn items() -> Val {
    Val::List(vec![
        item("a", "small", "medium"),
        item("b", "large", "small"),
        item("c", "medium", "large"),
    ])
}

#[test]
fn a_named_union_is_an_enum_in_the_interface() {
    let w = start();
    let cases = vec!["small".to_owned(), "medium".into(), "large".into()];
    let item = w.iface.export("bigger").expect("bigger");
    assert_eq!(item.params, vec![Wit::Enum("Size".into(), cases.clone())]);
    assert_eq!(item.result, Some(Wit::Enum("Size".into(), cases)));
    assert_eq!(canon::size_align(&item.params[0]), (1, 1));
    let wide = w.iface.export("wide").expect("wide");
    assert_eq!(canon::size_align(&wide.params[0]), (2, 2));
}

#[test]
fn an_enum_goes_both_ways() {
    let mut w = start();
    for (a, b) in [("small", "medium"), ("medium", "large"), ("large", "large")] {
        assert_eq!(w.call("bigger", &[s(a)]).expect("bigger runs"), Some(s(b)));
    }
    assert_eq!(
        w.call("wide", &[s("c299")]).expect("wide runs"),
        Some(s("c0"))
    );
    assert_eq!(
        w.call("wide", &[s("c7")]).expect("wide runs"),
        Some(s("c299"))
    );
}

#[test]
fn enums_inside_records_lists_and_options() {
    let mut w = start();
    assert_eq!(
        w.call("count", &[items(), s("small")]).expect("count runs"),
        Some(Val::S64(2))
    );
    assert_eq!(
        w.call("count", &[items(), s("large")]).expect("count runs"),
        Some(Val::S64(2))
    );
    assert_eq!(
        w.call("upsize", &[item("z", "small", "large")])
            .expect("upsize runs"),
        Some(item("z", "medium", "small"))
    );
    assert_eq!(
        w.call("sizes", &[items()]).expect("sizes runs"),
        Some(Val::List(vec![s("small"), s("large"), s("medium")]))
    );
    assert_eq!(
        w.call("orSmall", &[Val::Opt(None)]).expect("orSmall runs"),
        Some(s("small"))
    );
    assert_eq!(
        w.call("orSmall", &[Val::Opt(Some(Box::new(s("large"))))])
            .expect("orSmall runs"),
        Some(s("large"))
    );
    assert_eq!(
        w.call("maybeBig", &[Val::S64(1)]).expect("maybeBig runs"),
        Some(Val::Opt(Some(Box::new(s("large")))))
    );
    assert_eq!(
        w.call("maybeBig", &[Val::S64(0)]).expect("maybeBig runs"),
        Some(Val::Opt(None))
    );
}

fn traps(r: wasmtime::Result<Vec<W>>) -> bool {
    r.is_err_and(|e| e.downcast_ref::<wasmtime::Trap>().is_some())
}

#[test]
fn a_case_out_of_range_traps() {
    let mut w = start();
    assert!(traps(w.raw("bigger", &[W::I32(3)])), "Size has three cases");
    assert!(traps(w.raw("bigger", &[W::I32(-1)])), "a negative case");
    assert!(traps(w.raw("wide", &[W::I32(300)])), "Wide has 300 cases");
    assert!(
        traps(w.raw("orSmall", &[W::I32(1), W::I32(3)])),
        "an option holding case 3"
    );
    let item = w.iface.export("sizes").expect("sizes").clone();
    let list = canon::lower_args(&mut w.guest(), &item.params, &[items()]).expect("lower");
    let Flat::I32(p) = list[0] else {
        panic!("a list starts with an i32");
    };
    let size_at = u32::try_from(p).expect("in memory") + 8;
    w.guest().write(size_at, &[9]).expect("write");
    assert!(
        traps(w.raw("sizes", &to_wasmtime(&list))),
        "a stored case out of range"
    );
}
