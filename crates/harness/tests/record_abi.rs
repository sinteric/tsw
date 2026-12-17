use harness::guest::{InStore, from_wasmtime, to_wasmtime};
use tsw_host::canon::{self, Flat, Guest, Val};
use wasmtime::{Engine, Linker, Module, Store, Val as W};

const SRC: &str = "type Row = { id: i64; name: string; done: boolean };
type Card = { w: f64; h: f64; label: string | null; rows: Row[] };

export function sum(rs: Row[]): i64 {
  let s = 0;
  for (const r of rs) {
    s = s + r.id + r.name.length + (r.done ? 1000 : 0);
  }
  return s;
}

export function grow(c: Card, n: i64): Card {
  c.rows.push({ id: n, name: \"새\", done: n > 0 });
  return { w: c.w * 2.5, h: c.h, label: c.label ?? \"none\", rows: c.rows };
}

export function many(a: Row, b: Row, c: Row, d: Row, e: Row): i64 {
  return a.id + b.id + c.id + d.id + e.id + e.name.length;
}

export function pick(k: i64): i64 | null {
  if (k > 0) {
    return k * 2;
  }
  return null;
}

export function maybe(v: i64 | null): i64 {
  return v ?? -1;
}

export function names(rs: Row[]): string[] {
  return rs.map((r) => r.name);
}

export function grid(xs: i64[][]): i64 {
  let s = 0;
  for (const row of xs) {
    s = s * 10 + row.length;
  }
  return s;
}
";

struct Wasm {
    store: Store<()>,
    inst: wasmtime::Instance,
    iface: tsw::Interface,
}

fn start() -> Wasm {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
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

fn row(id: i64, name: &str, done: bool) -> Val {
    Val::Record(vec![
        ("id".into(), Val::S64(id)),
        ("name".into(), Val::Str(name.into())),
        ("done".into(), Val::Bool(done)),
    ])
}

fn rows() -> Val {
    Val::List(vec![
        row(1, "가나", true),
        row(20, "abc", false),
        row(-3, "", true),
    ])
}

#[test]
fn a_list_of_records_goes_in() {
    let mut w = start();
    let got = w.call("sum", &[rows()]).expect("sum runs");
    assert_eq!(got, Some(Val::S64(1 + 2 + 1000 + 20 + 3 - 3 + 1000)));
    let empty = w.call("sum", &[Val::List(vec![])]).expect("empty sum runs");
    assert_eq!(empty, Some(Val::S64(0)));
}

#[test]
fn a_record_comes_back_by_copy() {
    let mut w = start();
    let card = Val::Record(vec![
        ("w".into(), Val::F64(1.5)),
        ("h".into(), Val::F64(-2.0)),
        ("label".into(), Val::Opt(None)),
        ("rows".into(), rows()),
    ]);
    let got = w
        .call("grow", &[card, Val::S64(7)])
        .expect("grow runs")
        .expect("grow returns");
    assert_eq!(got.field("w"), Some(&Val::F64(3.75)));
    assert_eq!(got.field("h"), Some(&Val::F64(-2.0)));
    assert_eq!(
        got.field("label"),
        Some(&Val::Opt(Some(Box::new(Val::Str("none".into())))))
    );
    let Some(Val::List(rs)) = got.field("rows") else {
        panic!("rows is a list: {got:?}");
    };
    assert_eq!(rs.len(), 4);
    assert_eq!(rs[3], row(7, "새", true));
    assert_eq!(rs[0], row(1, "가나", true));
}

#[test]
fn many_parameters_spill_to_memory() {
    let mut w = start();
    let args: Vec<Val> = (1..=5).map(|k| row(k * 100, "ab", false)).collect();
    let item = w.iface.export("many").expect("many").clone();
    let flat = canon::lower_args(&mut w.guest(), &item.params, &args).expect("lower");
    assert_eq!(flat.len(), 1, "twenty flat values go by one pointer");
    assert_eq!(
        w.call("many", &args).expect("many runs"),
        Some(Val::S64(1500 + 2))
    );
}

#[test]
fn options_go_both_ways() {
    let mut w = start();
    assert_eq!(
        w.call("pick", &[Val::S64(4)]).expect("pick runs"),
        Some(Val::Opt(Some(Box::new(Val::S64(8)))))
    );
    assert_eq!(
        w.call("pick", &[Val::S64(-4)]).expect("pick runs"),
        Some(Val::Opt(None))
    );
    assert_eq!(
        w.call("maybe", &[Val::Opt(Some(Box::new(Val::S64(9))))])
            .expect("maybe runs"),
        Some(Val::S64(9))
    );
    assert_eq!(
        w.call("maybe", &[Val::Opt(None)]).expect("maybe runs"),
        Some(Val::S64(-1))
    );
}

#[test]
fn lists_of_strings_and_lists() {
    let mut w = start();
    assert_eq!(
        w.call("names", &[rows()]).expect("names runs"),
        Some(Val::List(vec![
            Val::Str("가나".into()),
            Val::Str("abc".into()),
            Val::Str(String::new()),
        ]))
    );
    let grid = Val::List(vec![
        Val::List(vec![Val::S64(1), Val::S64(2)]),
        Val::List(vec![]),
        Val::List(vec![Val::S64(3); 3]),
    ]);
    assert_eq!(
        w.call("grid", &[grid]).expect("grid runs"),
        Some(Val::S64(203))
    );
}

fn traps(r: wasmtime::Result<Vec<W>>) -> bool {
    r.is_err_and(|e| e.downcast_ref::<wasmtime::Trap>().is_some())
}

#[test]
fn a_list_the_guest_did_not_hand_out_traps() {
    let mut w = start();
    let p = w.guest().realloc(8, 32).expect("realloc");
    assert!(
        traps(w.raw("sum", &[W::I32(p as i32), W::I32(2)])),
        "header says 32 bytes, not 2 rows"
    );
    assert!(
        traps(w.raw("sum", &[W::I32(16), W::I32(1)])),
        "an address realloc never gave"
    );
    assert!(
        traps(w.raw("sum", &[W::I32(p as i32 + 4), W::I32(1)])),
        "a misaligned list"
    );
    assert!(
        traps(w.raw("sum", &[W::I32(0x7fff_fff8), W::I32(0x1000_0000)])),
        "a count that cannot fit"
    );
}

#[test]
fn a_bad_option_or_string_traps() {
    let mut w = start();
    assert!(
        traps(w.raw("maybe", &[W::I32(2), W::I64(5)])),
        "discriminant 2"
    );
    let bytes = [0xffu8, 0xfe];
    let s = w.guest().realloc(1, 2).expect("realloc");
    w.guest().write(s, &bytes).expect("write");
    let item = w.iface.export("sum").expect("sum").clone();
    let mut list = canon::lower_args(&mut w.guest(), &item.params, &[rows()]).expect("lower");
    let (Flat::I32(p), Flat::I32(_)) = (list[0], list[1]) else {
        panic!("a list is two i32");
    };
    let name_at = u32::try_from(p).expect("in memory") + 8;
    w.guest().write(name_at, &s.to_le_bytes()).expect("write");
    w.guest()
        .write(name_at + 4, &2u32.to_le_bytes())
        .expect("write");
    list.truncate(2);
    assert!(
        traps(w.raw("sum", &to_wasmtime(&list))),
        "a name that is not UTF-8"
    );
}
