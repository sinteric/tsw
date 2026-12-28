use wasmtime::{Caller, Engine, Linker, Module, Store, Val as W};

const SRC: &str = "declare function refuse(words: string): never;
declare function gone(n: i64): Promise<never>;

export function early(n: i64): i64 {
  if (n > 0) {
    refuse(\"over\");
  }
  return n;
}

export function last(n: i64): i64 {
  try {
    return n > 0 ? refuse(\"over\") : n;
  } catch {
    return -1;
  }
}

export async function waits(n: i64): Promise<i64> {
  return n > 0 ? await gone(n) : n;
}
";

fn stop(name: &str, n: i64) -> Option<(tsw::TrapKind, usize)> {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, ());
    let mut linker = Linker::new(&engine);
    let ready = |_: Caller<'_, ()>, _: i64| 1_i32;
    linker
        .func_wrap("host", "refuse", |_: Caller<'_, ()>, _: i32, _: i32| {})
        .and_then(|l| l.func_wrap("host", "gone", ready))
        .and_then(|l| l.func_wrap("host", "[result]gone", |_: Caller<'_, ()>| {}))
        .and_then(|l| l.func_wrap("host", "[result]waits", |_: Caller<'_, ()>, _: i64| {}))
        .expect("the host functions");
    let inst = linker
        .instantiate(&mut store, &module)
        .expect("instantiate");
    let f = inst.get_func(&mut store, name).expect("the export");
    let mut gives = vec![W::I64(0); f.ty(&store).results().len()];
    if f.call(&mut store, &[W::I64(n)], &mut gives).is_ok() {
        return None;
    }
    let site = inst.get_global(&mut store, tsw::SITE_GLOBAL);
    let site = site.expect("the site").get(&mut store).unwrap_i32();
    let at = tsw::trap_site(&out.wasm, site.cast_unsigned()).expect("a place");
    Some((at.kind, at.line))
}

#[test]
fn a_host_that_returns_all_the_same_stops_the_program() {
    for (name, line) in [("early", 6), ("last", 13), ("waits", 20)] {
        assert_eq!(stop(name, 0), None, "{name}: no call");
        assert_eq!(
            stop(name, 1),
            Some((tsw::TrapKind::Assert, line)),
            "{name}: the stop"
        );
    }
}
