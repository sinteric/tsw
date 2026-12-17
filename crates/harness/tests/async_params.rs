use harness::Checker;
use harness::guest::{InStore, from_wasmtime, to_wasmtime};
use tsw_host::canon::{self, Val};
use wasmtime::{Engine, Linker, Module, Store, Val as W};

#[test]
fn an_async_export_takes_and_returns_a_string() {
    let src = "declare function loadNum(k: i64): Promise<i64>;

export async function tag(name: string, k: i64): Promise<string> {
  const v = await loadNum(k);
  return `${name}:${v}`;
}";
    let mut c = Checker::new().expect("node and wasmtime start");
    match c.check(src) {
        Ok(r) => assert!(r.calls > 0, "no calls"),
        Err(m) => panic!("{m}"),
    }
}

const SRC: &str = "declare function loadNum(k: i64): Promise<i64>;

type Pair = { a: i64; b: i64 };

export async function sum(ks: i64[]): Promise<i64> {
  let total = 0;
  for (const k of ks) {
    const v = await loadNum(k);
    total += v;
  }
  return total;
}

export async function both(p: Pair, name: string): Promise<string> {
  const x = await loadNum(p.a);
  const y = await loadNum(p.b);
  return `${name}=${x - y}`;
}
";

struct Wasm {
    store: Store<i64>,
    inst: wasmtime::Instance,
    iface: tsw::Interface,
}

fn start() -> Wasm {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, 0i64);
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap(
            "host",
            "loadNum",
            |mut c: wasmtime::Caller<'_, i64>, k: i64| {
                *c.data_mut() = k * 3 + 1;
                1i32
            },
        )
        .expect("loadNum");
    linker
        .func_wrap("host", "[result]loadNum", |c: wasmtime::Caller<'_, i64>| {
            *c.data()
        })
        .expect("result");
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
    fn raw(&mut self, name: &str, args: &[W]) -> Vec<W> {
        let f = self
            .inst
            .get_func(&mut self.store, name)
            .unwrap_or_else(|| panic!("no export {name}"));
        let mut r = vec![W::I32(0); f.ty(&self.store).results().len()];
        f.call(&mut self.store, args, &mut r)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        r
    }

    fn run(&mut self, name: &str, args: &[Val]) -> Val {
        let item = self.iface.export(name).expect("in the interface").clone();
        let mut g = InStore {
            store: &mut self.store,
            inst: self.inst,
        };
        let flat = canon::lower_args(&mut g, &item.params, args).expect("lower");
        let r = self.raw(name, &to_wasmtime(&flat));
        let [W::I32(fp)] = r.as_slice() else {
            panic!("{name} returns {r:?}, not a frame");
        };
        let fp = *fp;
        let done = self
            .inst
            .get_memory(&mut self.store, "memory")
            .expect("memory");
        let mut state = [0u8; 8];
        done.read(&self.store, fp as usize, &mut state)
            .expect("frame");
        assert_eq!(i64::from_le_bytes(state), -1, "{name} finished at once");
        let res = self
            .iface
            .export(&format!("{name}$result"))
            .expect("result in the interface")
            .clone();
        let r = self.raw(&format!("{name}$result"), &[W::I32(fp)]);
        let mut g = InStore {
            store: &mut self.store,
            inst: self.inst,
        };
        let r = from_wasmtime(&r).expect("flat");
        canon::take_result(&mut g, res.result.as_ref(), &r)
            .expect("take")
            .expect("a value")
    }
}

#[test]
fn an_async_export_takes_a_list() {
    let mut w = start();
    let ks = Val::List(vec![Val::S64(1), Val::S64(5), Val::S64(-2)]);
    assert_eq!(w.run("sum", &[ks]), Val::S64(4 + 16 - 5));
    assert_eq!(w.run("sum", &[Val::List(vec![])]), Val::S64(0));
}

#[test]
fn an_async_export_takes_a_record_and_a_string() {
    let mut w = start();
    let p = Val::Record(vec![("a".into(), Val::S64(10)), ("b".into(), Val::S64(4))]);
    assert_eq!(
        w.run("both", &[p, Val::Str("가".into())]),
        Val::Str("가=18".into())
    );
}
