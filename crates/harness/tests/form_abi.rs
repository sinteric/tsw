use harness::canon::{self, InStore, Val};
use wasmtime::{Caller, Engine, Extern, Instance, Linker, Module, Store, Val as W};

const SRC: &str = "type YearMonth = `${number}-${number}`;
declare function first(): YearMonth;

export function start(): string {
  return first();
}

export function same(m: YearMonth): i64 {
  return m.length;
}

export function maybe(m: YearMonth | null): boolean {
  return m === null;
}

export function total(ms: YearMonth[]): i64 {
  return ms.length;
}
";

struct Wasm {
    store: Store<&'static str>,
    inst: Instance,
    iface: tsw::Interface,
}

fn start(first: &'static str) -> Wasm {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).expect("module");
    let mut store = Store::new(&engine, first);
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap(
            "host",
            "first",
            |mut c: Caller<'_, &'static str>, at: i32| {
                let text = c.data().as_bytes();
                let memory = c.get_export("memory").and_then(Extern::into_memory);
                let memory = memory.expect("a memory");
                let realloc = c.get_export("cabi_realloc").and_then(Extern::into_func);
                let realloc = realloc.expect("the program makes room");
                let realloc = realloc.typed::<(i32, i32, i32, i32), i32>(&c)?;
                let len = i32::try_from(text.len())?;
                let p = realloc.call(&mut c, (0, 0, 1, len))?;
                memory.write(&mut c, usize::try_from(p)?, text)?;
                let at = usize::try_from(at)?;
                memory.write(&mut c, at, &p.to_le_bytes())?;
                memory.write(&mut c, at + 4, &len.to_le_bytes())?;
                Ok(())
            },
        )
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

fn plain(w: &tsw::Wit) -> tsw::Wit {
    match w {
        tsw::Wit::Form(_) => tsw::Wit::String,
        tsw::Wit::Option(t) => tsw::Wit::Option(Box::new(plain(t))),
        tsw::Wit::List(t) => tsw::Wit::List(Box::new(plain(t))),
        t => t.clone(),
    }
}

impl Wasm {
    fn stops(&mut self, name: &str, arg: Option<Val>) -> bool {
        let export = self.iface.export(name).expect("the export").clone();
        let types: Vec<tsw::Wit> = export.func.param_types().iter().map(plain).collect();
        let mut guest = InStore {
            store: &mut self.store,
            inst: self.inst,
        };
        let args: Vec<Val> = arg.into_iter().collect();
        let args = canon::lower_args(&mut guest, &types, &args).expect("lower");
        let f = self
            .inst
            .get_func(&mut self.store, name)
            .expect("a function");
        let mut out = vec![W::I32(0); f.ty(&self.store).results().len()];
        let r = f.call(&mut self.store, &args, &mut out);
        r.is_err_and(|e| e.downcast_ref::<wasmtime::Trap>().is_some())
    }
}

fn text(s: &str) -> Val {
    Val::String(s.to_owned())
}

#[test]
fn a_text_without_the_form_traps() {
    let mut w = start("2024");
    for (s, stops) in [("1-1", false), ("2024-01", false), ("", true), ("1-", true)] {
        assert_eq!(w.stops("same", Some(text(s))), stops, "{s}");
        let some = Val::Option(Some(Box::new(text(s))));
        assert_eq!(w.stops("maybe", Some(some)), stops, "{s}");
        let list = Val::List(vec![text("1-1"), text(s)]);
        assert_eq!(w.stops("total", Some(list)), stops, "{s}");
    }
    assert!(!w.stops("maybe", Some(Val::Option(None))));
    assert!(w.stops("start", None), "what a host function gives");
    assert!(!start("2024-01").stops("start", None));
}
