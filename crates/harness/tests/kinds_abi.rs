use harness::canon::{self, Guest, InStore, Val};
use wasmtime::{Engine, Linker, Module, Store, Val as W};

const SRC: &str = "type Value = string | i64 | boolean;
type Node = { id: i64; kids: Node[]; up: Node | null };

export function size(v: Value): i64 {
  return typeof v === \"string\" ? v.length : typeof v === \"boolean\" ? 1 : v;
}

export function sizes(vs: (Value | null)[]): i64 {
  return vs.reduce((s, v) => s * 10 + (v === null ? 0 : size(v)), 0);
}

export function count(n: Node): i64 {
  return n.kids.reduce((s, k) => s + count(k), 1) + (n.up === null ? 0 : count(n.up));
}

export function first(x: { team: string } | { all: i64[]; id: i64 } | { id: i64; name: string }): i64 {
  if (\"team\" in x) return x.team.length;
  return \"all\" in x ? x.all.length + x.id : x.name.length * 10 + x.id;
}
";

struct Wasm {
    store: Store<()>,
    inst: wasmtime::Instance,
    iface: tsw::Interface,
}

impl Wasm {
    fn new() -> Wasm {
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

    fn guest(&mut self) -> InStore<'_, ()> {
        InStore {
            store: &mut self.store,
            inst: self.inst,
        }
    }

    fn flat(&mut self, name: &str, args: &[Val]) -> Vec<W> {
        let item = self.iface.export(name).expect("in the interface").clone();
        canon::lower_args(&mut self.guest(), &item.func.param_types(), args).expect("lowers")
    }

    fn run(&mut self, name: &str, args: &[W]) -> Result<i64, Option<tsw::TrapKind>> {
        let f = self
            .inst
            .get_func(&mut self.store, name)
            .unwrap_or_else(|| panic!("no export {name}"));
        let mut r = [W::I64(0)];
        if f.call(&mut self.store, args, &mut r).is_ok() {
            return Ok(r[0].unwrap_i64());
        }
        let site = self.inst.get_global(&mut self.store, tsw::SITE_GLOBAL);
        let site = site.expect("the site").get(&mut self.store).unwrap_i32();
        Err(tsw::site_kind(site.cast_unsigned()))
    }

    fn word(&mut self, at: u32) -> u32 {
        let b = self.guest().read(at, 4).expect("reads");
        u32::from_le_bytes(b.try_into().expect("four bytes"))
    }

    fn put(&mut self, at: u32, x: u32) {
        self.guest().write(at, &x.to_le_bytes()).expect("writes");
    }
}

fn node(id: i64, kids: Vec<Val>, up: Option<Val>) -> Val {
    Val::Record(vec![
        ("id".into(), Val::S64(id)),
        ("kids".into(), Val::List(kids)),
        ("up".into(), Val::Option(up.map(Box::new))),
    ])
}

fn family() -> Val {
    let up = node(3, vec![], None);
    node(
        1,
        vec![node(2, vec![], Some(up)), node(4, vec![], None)],
        None,
    )
}

fn pointer(w: &W) -> u32 {
    w.unwrap_i32().cast_unsigned()
}

#[test]
fn a_union_is_the_place_of_its_kind_and_a_value() {
    let mut w = Wasm::new();
    for (v, want) in [
        (Val::String("가나".into()), 2),
        (Val::S64(40), 40),
        (Val::Bool(true), 1),
    ] {
        let flat = w.flat("size", &[v]);
        assert_eq!(flat.len(), 3, "a kind, then room for a text");
        assert_eq!(w.run("size", &flat), Ok(want));
    }
    let some = |v| Val::Option(Some(Box::new(v)));
    let all = vec![some(Val::S64(4)), Val::Option(None), some(Val::Bool(false))];
    let flat = w.flat("sizes", &[Val::List(all)]);
    assert_eq!(w.run("sizes", &flat), Ok(401));
}

#[test]
fn a_kind_past_the_last_one_stops_the_program() {
    let mut w = Wasm::new();
    for kind in [3, 200, -1] {
        let mut flat = w.flat("size", &[Val::S64(1)]);
        flat[0] = W::I32(kind);
        assert!(w.run("size", &flat).is_err(), "{kind}");
    }
}

#[test]
fn objects_told_apart_by_a_field_stand_in_the_order_of_their_fields() {
    let mut w = Wasm::new();
    let record = |fields: Vec<(&str, Val)>| {
        let all = fields.into_iter();
        Val::Record(all.map(|(n, v)| (n.to_owned(), v)).collect())
    };
    let text = |s: &str| Val::String(s.into());
    let all = Val::List(vec![Val::S64(5), Val::S64(6)]);
    for (place, v, want) in [
        (0, record(vec![("all", all), ("id", Val::S64(40))]), 42),
        (
            1,
            record(vec![("id", Val::S64(3)), ("name", text("ab"))]),
            23,
        ),
        (2, record(vec![("team", text("red"))]), 3),
    ] {
        let mut flat = w.flat("first", &[v]);
        assert_eq!(flat[0].unwrap_i32(), place);
        assert_eq!(w.run("first", &flat), Ok(want));
        for past in [3, 255, -1] {
            flat[0] = W::I32(past);
            assert!(w.run("first", &flat).is_err(), "{past}");
        }
    }
}

#[test]
fn a_tree_is_a_pointer_to_a_block_of_its_own() {
    let mut w = Wasm::new();
    let flat = w.flat("count", &[family()]);
    assert_eq!(flat.len(), 1);
    assert_eq!(w.run("count", &flat), Ok(4));
}

#[test]
fn a_pointer_that_is_no_block_of_that_size_stops_the_program() {
    let mut w = Wasm::new();
    for off in [0, 1, 4, 8, u32::MAX - 7] {
        let flat = w.flat("count", &[family()]);
        let at = if off == 0 {
            0
        } else {
            pointer(&flat[0]).wrapping_add(off)
        };
        assert!(
            w.run("count", &[W::I32(at.cast_signed())]).is_err(),
            "{off}"
        );
    }
    let flat = w.flat("sizes", &[Val::List(vec![Val::Option(None); 9])]);
    assert!(w.run("count", &flat[..1]).is_err(), "a list's block");
}

#[test]
fn a_tree_that_holds_itself_stops_the_program() {
    let mut w = Wasm::new();
    let flat = w.flat("count", &[family()]);
    let top = pointer(&flat[0]);
    let kids = w.word(top + 8);
    assert_eq!(w.word(top + 12), 2, "two kids");
    w.put(kids, top);
    assert_eq!(w.run("count", &flat), Err(Some(tsw::TrapKind::Deep)));
}
