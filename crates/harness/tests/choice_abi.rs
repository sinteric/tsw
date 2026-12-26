use harness::canon::{self, InStore, Val};
use wasmtime::{Caller, Engine, Instance, Linker, Module, Store, Val as W};

const SRC: &str = "type Priority = 1 | 2 | 3;
type Rate = -0.5 | 0.0 | 2.5;
declare function first(): Priority;

export function start(): Priority {
  return first();
}

export function same(p: Priority): Priority {
  return p;
}

export function rate(r: Rate): Rate {
  return r;
}

export function maybe(p: Priority | null): boolean {
  return p === null;
}

export function total(ps: Priority[]): i64 {
  let sum = 0;
  for (const p of ps) {
    sum += p;
  }
  return sum;
}
";

struct Wasm {
    store: Store<i64>,
    inst: Instance,
    iface: tsw::Interface,
}

fn start(first: i64) -> Wasm {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, first);
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap("host", "first", |c: Caller<'_, i64>| *c.data())
        .expect("a host function");
    let inst = linker
        .instantiate(&mut store, &module)
        .expect("instantiate");
    Wasm {
        store,
        inst,
        iface: out.interface,
    }
}

impl Wasm {
    fn raw(&mut self, name: &str, args: &[W]) -> wasmtime::Result<()> {
        let f = self
            .inst
            .get_func(&mut self.store, name)
            .unwrap_or_else(|| panic!("no export {name}"));
        let mut r = vec![W::I32(0); f.ty(&self.store).results().len()];
        f.call(&mut self.store, args, &mut r)
    }

    fn traps(&mut self, name: &str, args: &[W]) -> bool {
        let r = self.raw(name, args);
        r.is_err_and(|e| e.downcast_ref::<wasmtime::Trap>().is_some())
    }
}

fn rate(v: f64) -> [W; 1] {
    [W::F64(v.to_bits())]
}

#[test]
fn a_number_outside_the_choices_traps() {
    let mut w = start(4);
    assert!(w.raw("same", &[W::I64(3)]).is_ok());
    for n in [0, 4, -1, i64::MAX] {
        assert!(w.traps("same", &[W::I64(n)]), "{n}");
    }
    for r in [-0.5, 0.0, -0.0, 2.5] {
        assert!(w.raw("rate", &rate(r)).is_ok(), "{r}");
    }
    for r in [0.5, f64::NAN, f64::INFINITY] {
        assert!(w.traps("rate", &rate(r)), "{r}");
    }
    assert!(w.traps("start", &[]), "what a host function gives");
    assert!(start(2).raw("start", &[]).is_ok());
}

#[test]
fn a_number_outside_the_choices_traps_inside_other_values() {
    let mut w = start(1);
    assert!(w.raw("maybe", &[W::I32(0), W::I64(9)]).is_ok());
    assert!(w.traps("maybe", &[W::I32(1), W::I64(9)]));
    let total = w.iface.export("total").expect("total").clone();
    let mut guest = InStore {
        store: &mut w.store,
        inst: w.inst,
    };
    let list = Val::List(vec![Val::S64(1), Val::S64(3)]);
    let list = canon::lower_args(&mut guest, &total.func.param_types(), &[list]);
    let list = list.expect("lower");
    let W::I32(p) = list[0] else {
        panic!("a list starts with an i32");
    };
    let second = u32::try_from(p).expect("in memory") + 8;
    canon::Guest::write(&mut guest, second, &[9]).expect("write");
    assert!(w.traps("total", &list));
}
