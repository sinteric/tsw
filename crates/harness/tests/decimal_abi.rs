use wasmtime::{Engine, Instance, Linker, Module, Store, Val as W};

const SRC: &str = "export function same(a: decimal): decimal {
  return a;
}

export function shown(a: decimal, p: Places): string {
  return a.toFixed(p);
}
";

fn start() -> (Store<()>, Instance) {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, ());
    let inst = Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiate");
    (store, inst)
}

fn raw(store: &mut Store<()>, inst: Instance, name: &str, args: &[W]) -> wasmtime::Result<()> {
    let f = inst
        .get_func(&mut *store, name)
        .unwrap_or_else(|| panic!("no export {name}"));
    let mut r = vec![W::I32(0); f.ty(&*store).results().len()];
    f.call(store, args, &mut r)
}

fn traps(r: wasmtime::Result<()>) -> bool {
    r.is_err_and(|e| e.downcast_ref::<wasmtime::Trap>().is_some())
}

#[test]
fn a_decimal_the_program_does_not_make_traps() {
    let (mut store, inst) = start();
    let mut same = |lo: i64, hi: i64| raw(&mut store, inst, "same", &[W::I64(lo), W::I64(hi)]);
    assert!(same(5, 2 << 32).is_ok(), "0.05");
    assert!(
        same(-1, (28 << 32) | 0xffff_ffff).is_ok(),
        "the largest number at 28 places"
    );
    assert!(traps(same(1, 29 << 32)), "29 places");
    assert!(traps(same(1, 1 << 40)), "a flag bit past the scale");
    assert!(traps(same(0, i64::MIN)), "a negative zero");
}

#[test]
fn places_past_28_trap() {
    let (mut store, inst) = start();
    let mut shown = |p: i32| {
        raw(
            &mut store,
            inst,
            "shown",
            &[W::I64(5), W::I64(0), W::I32(p)],
        )
    };
    assert!(shown(28).is_ok());
    assert!(traps(shown(29)));
    assert!(traps(shown(-1)));
}
