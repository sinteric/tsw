use wasmtime::{
    Caller, Config, Engine, Instance, Linker, Module, OptLevel, Store, Trap, Val, ValType,
};

use crate::js::{Export, Scalar};
use crate::{Outcome, Value};

const FUEL: u64 = 200_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ready,
    Suspend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Item,
    Order,
    Customer,
}

#[derive(Clone, Copy)]
enum Pending {
    Num(i64),
    Rate(i64),
    Res(Kind, i64),
}

#[derive(Default)]
struct Host {
    ready: bool,
    pending: Option<Pending>,
    result: i64,
    slots: Vec<Option<(Kind, i64)>>,
    free: Vec<i32>,
    owned: Vec<i32>,
    misuse: Option<String>,
}

fn modulo(x: i128, m: i128) -> i64 {
    i64::try_from(x.rem_euclid(m)).expect("a remainder is below its modulus")
}

fn num(k: i64) -> i64 {
    modulo(i128::from(k) * 7919 + 13, 1_000_003)
}

fn rate(region: i64) -> i64 {
    100 + region.rem_euclid(5) * 17
}

fn method(kind: Kind, name: &str, k: i64) -> i64 {
    match (kind, name) {
        (Kind::Item, "price") => modulo(i128::from(k) * 31, 997) - 100,
        (Kind::Item, "stock") => k.rem_euclid(7),
        (Kind::Order, "customer") => k.rem_euclid(50) + 1,
        (Kind::Order, "amount") => modulo(i128::from(k) * 37, 10_007) - 50,
        (Kind::Customer, "region") => k.rem_euclid(5),
        (Kind::Customer, "tier") => k.rem_euclid(4),
        _ => 0,
    }
}

impl Host {
    fn new_res(&mut self, kind: Kind, k: i64) -> i32 {
        let h = match self.free.pop() {
            Some(h) => {
                self.slots[slot(h)] = Some((kind, k));
                h
            }
            None => {
                self.slots.push(Some((kind, k)));
                i32::try_from(self.slots.len()).expect("fewer than 2^31 handles in one test")
            }
        };
        self.owned.push(h);
        h
    }

    fn res(&mut self, kind: Kind, h: i32) -> i64 {
        let got = usize::try_from(h)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.slots.get(i).copied().flatten());
        match got {
            Some((kd, k)) if kd == kind => k,
            _ => {
                self.misuse.get_or_insert_with(|| {
                    format!("use of a dropped or unknown {kind:?} handle {h}")
                });
                0
            }
        }
    }

    fn drop_res(&mut self, kind: Kind, h: i32) {
        let at = usize::try_from(h).ok().and_then(|i| i.checked_sub(1));
        match at.and_then(|i| self.slots.get_mut(i)) {
            Some(s @ Some(_)) if s.is_some_and(|(kd, _)| kd == kind) => {
                *s = None;
                self.free.push(h);
            }
            _ => {
                self.misuse.get_or_insert_with(|| {
                    format!("drop of a dropped or unknown {kind:?} handle {h}")
                });
            }
        }
    }

    fn answer(&mut self, p: Pending) -> i64 {
        match p {
            Pending::Num(k) => num(k),
            Pending::Rate(r) => rate(r),
            Pending::Res(kind, k) => i64::from(self.new_res(kind, k)),
        }
    }

    fn call(&mut self, p: Pending) -> i32 {
        if self.ready {
            self.result = self.answer(p);
            1
        } else {
            if self.pending.is_some() {
                self.misuse
                    .get_or_insert_with(|| "two host calls pending in one task".into());
            }
            self.pending = Some(p);
            0
        }
    }
}

fn slot(h: i32) -> usize {
    usize::try_from(h - 1).expect("handles start at 1")
}

const KINDS: [(Kind, &str, &[&str]); 3] = [
    (Kind::Item, "Item", &["price", "stock"]),
    (Kind::Order, "Order", &["customer", "amount"]),
    (Kind::Customer, "Customer", &["region", "tier"]),
];

fn linker(engine: &Engine) -> Result<Linker<Host>, String> {
    let mut l = Linker::new(engine);
    let e = |x: wasmtime::Error| x.to_string();
    l.func_wrap("host", "getNum", |_: Caller<'_, Host>, k: i64| num(k))
        .map_err(e)?;
    l.func_wrap("host", "getRate", |_: Caller<'_, Host>, r: i64| rate(r))
        .map_err(e)?;
    l.func_wrap("host", "loadNum", |mut c: Caller<'_, Host>, k: i64| {
        c.data_mut().call(Pending::Num(k))
    })
    .map_err(e)?;
    l.func_wrap("host", "fetchRate", |mut c: Caller<'_, Host>, r: i64| {
        c.data_mut().call(Pending::Rate(r))
    })
    .map_err(e)?;
    for f in ["[result]loadNum", "[result]fetchRate"] {
        l.func_wrap("host", f, |c: Caller<'_, Host>| c.data().result)
            .map_err(e)?;
    }
    for (kind, name, methods) in KINDS {
        l.func_wrap(
            "host",
            &format!("get{name}"),
            move |mut c: Caller<'_, Host>, k: i64| c.data_mut().new_res(kind, k),
        )
        .map_err(e)?;
        let load = if kind == Kind::Item {
            "loadItem".to_owned()
        } else {
            format!("fetch{name}")
        };
        l.func_wrap("host", &load, move |mut c: Caller<'_, Host>, k: i64| {
            c.data_mut().call(Pending::Res(kind, k))
        })
        .map_err(e)?;
        l.func_wrap("host", &format!("[result]{load}"), |c: Caller<'_, Host>| {
            i32::try_from(c.data().result).unwrap_or(0)
        })
        .map_err(e)?;
        for m in methods {
            l.func_wrap(
                "host",
                &format!("[method]{name}.{m}"),
                move |mut c: Caller<'_, Host>, h: i32| {
                    let k = c.data_mut().res(kind, h);
                    method(kind, m, k)
                },
            )
            .map_err(e)?;
        }
        l.func_wrap(
            "host",
            &format!("[resource-drop]{name}"),
            move |mut c: Caller<'_, Host>, h: i32| {
                c.data_mut().drop_res(kind, h);
            },
        )
        .map_err(e)?;
    }
    l.func_wrap("host", "__keep", |_: Caller<'_, Host>, _h: i32| {})
        .map_err(e)?;
    Ok(l)
}

pub struct Runner {
    engine: Engine,
    linker: Linker<Host>,
}

pub struct Program {
    store: Store<Host>,
    inst: Instance,
}

impl Runner {
    pub fn new() -> Result<Runner, String> {
        let mut cfg = Config::new();
        cfg.consume_fuel(true);
        cfg.cranelift_opt_level(OptLevel::None);
        let engine = Engine::new(&cfg).map_err(|e| e.to_string())?;
        let linker = linker(&engine)?;
        Ok(Runner { engine, linker })
    }

    pub fn load(&self, wasm: &[u8]) -> Result<Program, String> {
        let module = Module::new(&self.engine, wasm).map_err(|e| format!("module: {e}"))?;
        let mut store = Store::new(&self.engine, Host::default());
        let inst = self
            .linker
            .instantiate(&mut store, &module)
            .map_err(|e| format!("instantiate: {e}"))?;
        Ok(Program { store, inst })
    }
}

#[derive(Debug)]
pub enum CallError {
    OutOfFuel,
    Harness(String),
}

enum Fail {
    Trap(String),
    Fuel,
    Harness(String),
}

fn classify(e: &wasmtime::Error) -> Fail {
    match e.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => Fail::Fuel,
        Some(t) => Fail::Trap(t.to_string()),
        None => Fail::Harness(format!("{e:#}")),
    }
}

impl Program {
    pub fn call(&mut self, ex: &Export, args: &[Value], mode: Mode) -> Result<Outcome, CallError> {
        self.store
            .set_fuel(FUEL)
            .map_err(|e| CallError::Harness(e.to_string()))?;
        let h = self.store.data_mut();
        h.ready = mode == Mode::Ready;
        h.pending = None;
        h.misuse = None;
        let r = if ex.is_async {
            self.call_async(ex, args)
        } else {
            self.call_sync(ex, args)
        };
        let mut owned = std::mem::take(&mut self.store.data_mut().owned);
        owned.sort_unstable();
        owned.dedup();
        let h = self.store.data_mut();
        for x in owned {
            if let Some(s) = h.slots.get_mut(slot(x))
                && s.take().is_some()
            {
                h.free.push(x);
            }
        }
        if let Some(m) = self.store.data_mut().misuse.take() {
            return Err(CallError::Harness(format!("host misuse: {m}")));
        }
        match r {
            Ok(v) => Ok(Outcome::Value(v)),
            Err(Fail::Trap(t)) => Ok(Outcome::Trap(t)),
            Err(Fail::Fuel) => Err(CallError::OutOfFuel),
            Err(Fail::Harness(m)) => Err(CallError::Harness(m)),
        }
    }

    fn reset(&mut self) -> Result<(), Fail> {
        let f = self
            .inst
            .get_typed_func::<(), ()>(&mut self.store, "__reset")
            .map_err(|e| Fail::Harness(e.to_string()))?;
        f.call(&mut self.store, ()).map_err(|e| classify(&e))
    }

    fn func(&mut self, name: &str) -> Result<wasmtime::Func, Fail> {
        self.inst
            .get_func(&mut self.store, name)
            .ok_or_else(|| Fail::Harness(format!("no export `{name}`")))
    }

    fn invoke(&mut self, name: &str, args: &[Val]) -> Result<Vec<Val>, Fail> {
        let f = self.func(name)?;
        let ty = f.ty(&self.store);
        let mut out: Vec<Val> = ty.results().map(|t| zero(&t)).collect();
        f.call(&mut self.store, args, &mut out)
            .map_err(|e| classify(&e))?;
        Ok(out)
    }

    fn call_sync(&mut self, ex: &Export, args: &[Value]) -> Result<Value, Fail> {
        self.reset()?;
        let a = to_vals(args);
        let out = self.invoke(&ex.name, &a)?;
        self.value_of(&out, ex.ret)
    }

    fn value_of(&mut self, out: &[Val], ret: Scalar) -> Result<Value, Fail> {
        match (ret, out) {
            (Scalar::I64, [Val::I64(x)]) => Ok(Value::I64(*x)),
            (Scalar::F64, [Val::F64(b)]) => Ok(Value::F64(*b)),
            (Scalar::Bool, [Val::I32(x)]) => Ok(Value::Bool(*x != 0)),
            (Scalar::Str, [Val::I32(p)]) => self.string(*p),
            (Scalar::Void, []) => Ok(Value::Void),
            (r, o) => Err(Fail::Harness(format!(
                "export returned {} values for {r:?}",
                o.len()
            ))),
        }
    }

    fn string(&mut self, p: i32) -> Result<Value, Fail> {
        let m = self.memory()?;
        let d = m.data(&self.store);
        let at = usize::try_from(p).map_err(|_| Fail::Harness("negative string".into()))?;
        let len = d
            .get(at..at + 4)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(u32::from_le_bytes)
            .ok_or_else(|| Fail::Harness("string out of memory".into()))?;
        let len = usize::try_from(len).map_err(|_| Fail::Harness("string too long".into()))?;
        let bytes = d
            .get(at + 4..at + 4 + len)
            .ok_or_else(|| Fail::Harness("string out of memory".into()))?;
        String::from_utf8(bytes.to_vec())
            .map(Value::Str)
            .map_err(|e| Fail::Harness(format!("string is not UTF-8: {e}")))
    }

    fn state(&mut self, fp: i32) -> Result<i64, Fail> {
        let m = self.memory()?;
        let at = usize::try_from(fp).map_err(|_| Fail::Harness("negative frame pointer".into()))?;
        let bytes = m
            .data(&self.store)
            .get(at..at + 8)
            .ok_or_else(|| Fail::Harness("frame pointer out of memory".into()))?;
        let mut b = [0u8; 8];
        b.copy_from_slice(bytes);
        Ok(i64::from_le_bytes(b))
    }

    fn memory(&mut self) -> Result<wasmtime::Memory, Fail> {
        self.inst
            .get_memory(&mut self.store, "memory")
            .ok_or_else(|| Fail::Harness("no exported memory".into()))
    }

    fn global(&mut self, name: &str) -> Result<usize, Fail> {
        let g = self
            .inst
            .get_global(&mut self.store, name)
            .ok_or_else(|| Fail::Harness(format!("no global `{name}`")))?;
        let v = g
            .get(&mut self.store)
            .i32()
            .ok_or_else(|| Fail::Harness(format!("`{name}` is not i32")))?;
        usize::try_from(v).map_err(|_| Fail::Harness(format!("`{name}` is negative")))
    }

    fn one_i32(&mut self, name: &str, args: &[Val]) -> Result<i32, Fail> {
        let out = self.invoke(name, args)?;
        match out.as_slice() {
            [Val::I32(x)] => Ok(*x),
            _ => Err(Fail::Harness(format!("`{name}` did not return one i32"))),
        }
    }

    fn call_async(&mut self, ex: &Export, args: &[Value]) -> Result<Value, Fail> {
        self.reset()?;
        let a = to_vals(args);
        let mut fp = self.one_i32(&ex.name, &a)?;
        let mut scramble = 0u8;
        loop {
            if self.state(fp)? == -1 {
                let out = self.invoke(&format!("{}$result", ex.name), &[Val::I32(fp)])?;
                return self.value_of(&out, ex.ret);
            }
            let Some(p) = self.store.data_mut().pending.take() else {
                return Err(Fail::Harness(
                    "suspended without a pending host call".into(),
                ));
            };
            let off = self.one_i32("__pack", &[Val::I32(fp)])?;
            let lo = self.global("__live_lo")?;
            let hi = self.global("__live_hi")?;
            let m = self.memory()?;
            let blob = m
                .data(&self.store)
                .get(lo..hi)
                .ok_or_else(|| Fail::Harness("live block out of memory".into()))?
                .to_vec();
            let v = self.store.data_mut().answer(p);
            self.store.data_mut().result = v;
            let len =
                i32::try_from(blob.len()).map_err(|_| Fail::Harness("frame over 2 GiB".into()))?;
            let base = usize::try_from(self.one_i32("__blob", &[Val::I32(len)])?)
                .map_err(|_| Fail::Harness("negative blob base".into()))?;
            scramble = scramble.wrapping_add(0x5b);
            let d = m.data_mut(&mut self.store);
            let Some(rest) = d.get_mut(base..) else {
                return Err(Fail::Harness("blob base out of memory".into()));
            };
            rest.fill(scramble);
            let Some(dst) = rest.get_mut(..blob.len()) else {
                return Err(Fail::Harness("blob does not fit".into()));
            };
            dst.copy_from_slice(&blob);
            fp = self.one_i32("__unpack", &[Val::I32(len), Val::I32(off)])?;
            self.invoke(&format!("{}$resume", ex.name), &[Val::I32(fp)])?;
        }
    }
}

fn zero(t: &ValType) -> Val {
    match t {
        ValType::I64 => Val::I64(0),
        ValType::F32 => Val::F32(0),
        ValType::F64 => Val::F64(0),
        _ => Val::I32(0),
    }
}

fn to_vals(args: &[Value]) -> Vec<Val> {
    args.iter()
        .map(|a| match a {
            Value::I64(x) => Val::I64(*x),
            Value::F64(b) => Val::F64(*b),
            Value::Bool(b) => Val::I32(i32::from(*b)),
            Value::Str(_) | Value::Void => Val::I32(0),
        })
        .collect()
}
