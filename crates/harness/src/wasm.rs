use std::collections::HashMap;

use wasmtime::{
    Caller, Config, Engine, Extern, Instance, Linker, Module, OptLevel, Store, Trap, Val, ValType,
    WasmTy,
};

use crate::canon::Val as Shaped;
use crate::js::{Export, Scalar};
use crate::{Outcome, Value};

mod shaped;

const FUEL: u64 = 200_000_000;
const LATER_MAX: usize = 32;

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
    CellI64,
    CellF64,
    CellBool,
    CellAny,
}

#[derive(Clone, Copy)]
enum Pending {
    Num(i64),
    Asked(i64),
    Refused(i64),
    Rate(i64),
    Res(Kind, i64),
    Rows(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    Num,
    With,
    Text,
    Void,
    Sold(i64),
    Hear(&'static str),
    AsyncNum,
    AsyncWith,
    AsyncText,
    AsyncVoid,
}

impl Kept {
    fn export(self) -> String {
        let (params, result) = match self {
            Kept::Num | Kept::AsyncNum => (vec![], Some(tsw::Wit::S64)),
            Kept::With | Kept::Sold(_) | Kept::AsyncWith => {
                (vec![tsw::Wit::S64], Some(tsw::Wit::S64))
            }
            Kept::Text | Kept::AsyncText => (vec![], Some(tsw::Wit::String)),
            Kept::Void | Kept::AsyncVoid => (vec![], None),
            Kept::Hear(_) => (vec![tsw::Wit::String], Some(tsw::Wit::String)),
        };
        call_name(params, result, self.is_async())
    }

    fn is_async(self) -> bool {
        matches!(
            self,
            Kept::AsyncNum | Kept::AsyncWith | Kept::AsyncText | Kept::AsyncVoid
        )
    }

    fn ret(self) -> Scalar {
        match self {
            Kept::Num | Kept::With | Kept::Sold(_) | Kept::AsyncNum | Kept::AsyncWith => {
                Scalar::I64
            }
            Kept::Text | Kept::Hear(_) | Kept::AsyncText => Scalar::Str,
            Kept::Void | Kept::AsyncVoid => Scalar::Void,
        }
    }
}

#[derive(Default)]
struct Host {
    kept: Vec<(Kept, i32)>,
    ready: bool,
    pending: Vec<(i64, Pending)>,
    steps: usize,
    answers: HashMap<i64, Given>,
    slots: Vec<Option<(Kind, i64)>>,
    free: Vec<i32>,
    owned: Vec<i32>,
    misuse: Option<String>,
    strict: bool,
    reported: Vec<i32>,
    anys: Vec<Shaped>,
    said: Vec<String>,
}

#[derive(Default)]
struct Given {
    value: i64,
    refused: Option<i64>,
    rows: Option<Shaped>,
}

#[derive(Debug)]
struct Escaped;

impl std::fmt::Display for Escaped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a function of the program threw")
    }
}

impl std::error::Error for Escaped {}

fn escaped<R>(r: wasmtime::Result<R>, instead: R) -> wasmtime::Result<R> {
    match r {
        Err(e) if e.is::<Escaped>() => Ok(instead),
        r => r,
    }
}

fn call_back<A, R>(
    c: &mut Caller<'_, Host>,
    f: &wasmtime::TypedFunc<A, R>,
    args: A,
) -> wasmtime::Result<R>
where
    A: wasmtime::WasmParams,
    R: wasmtime::WasmResults,
{
    let out = f.call(&mut *c, args)?;
    not_thrown(c)?;
    Ok(out)
}

fn not_thrown(c: &mut Caller<'_, Host>) -> wasmtime::Result<()> {
    let g = c
        .get_export(tsw::THROWN_GLOBAL)
        .and_then(Extern::into_global);
    match g.map(|g| g.get(&mut *c)) {
        Some(Val::I32(at)) if at != 0 => Err(Escaped.into()),
        _ => Ok(()),
    }
}

fn refuse(c: &mut Caller<'_, Host>, k: i64) -> wasmtime::Result<()> {
    let (name, name_len) = put_str(c, "Refused")?;
    let (text, text_len) = put_str(c, &format!("{k} is refused"))?;
    let made = export_fn(c, tsw::NEW_ERROR)?
        .typed::<(i32, i32, i32, i32), i32>(&*c)?
        .call(&mut *c, (name, name_len, text, text_len))?;
    export_fn(c, tsw::THROW)?
        .typed::<i32, ()>(&*c)?
        .call(&mut *c, made)
}

fn is_refused(k: i64) -> bool {
    k.rem_euclid(5) == 3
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
        if self.strict {
            self.reported.push(h);
        }
        h
    }

    fn res(&mut self, kind: Kind, h: i32) -> i64 {
        let got = usize::try_from(h)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.slots.get(i).copied().flatten());
        if self.strict && !self.reported.contains(&h) {
            self.misuse.get_or_insert_with(|| {
                format!("a later run used {kind:?} handle {h}, which `__hold` or `__compact` did not report")
            });
        }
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

    fn set_res(&mut self, kind: Kind, h: i32, v: i64) {
        let at = usize::try_from(h).ok().and_then(|i| i.checked_sub(1));
        match at.and_then(|i| self.slots.get_mut(i)) {
            Some(Some((kd, k))) if *kd == kind => *k = v,
            _ => {
                self.misuse.get_or_insert_with(|| {
                    format!("set on a dropped or unknown {kind:?} handle {h}")
                });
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

    fn keep(&mut self, h: i32) {
        if h == 0 {
            return;
        }
        let live = usize::try_from(h)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.slots.get(i).copied().flatten())
            .is_some();
        if !live {
            self.misuse
                .get_or_insert_with(|| format!("`__keep` of a dropped or unknown handle {h}"));
        }
        self.reported.push(h);
    }

    fn answer(&mut self, place: i64, p: Pending) {
        let mut given = Given::default();
        match p {
            Pending::Num(k) => given.value = num(k),
            Pending::Asked(k) => {
                given.refused = is_refused(k).then_some(k);
                given.value = num(k);
            }
            Pending::Refused(k) => given.refused = Some(k),
            Pending::Rate(r) => given.value = rate(r),
            Pending::Res(kind, k) => given.value = i64::from(self.new_res(kind, k)),
            Pending::Rows(n) => given.rows = Some(shaped::rows(n)),
        }
        if self.answers.insert(place, given).is_some() {
            self.misuse
                .get_or_insert_with(|| format!("two answers for the call {place}"));
        }
    }

    fn answer_one(&mut self) -> Option<i64> {
        if self.pending.is_empty() {
            return None;
        }
        let at = (self.steps * 7 + 3) % self.pending.len();
        self.steps += 1;
        let (place, p) = self.pending.remove(at);
        self.answer(place, p);
        Some(place)
    }
}

fn answer_place(c: &mut Caller<'_, Host>) -> i64 {
    let g = c
        .get_export(tsw::ANSWER_GLOBAL)
        .and_then(Extern::into_global);
    g.and_then(|g| g.get(&mut *c).i64()).unwrap_or(0)
}

fn asked(c: &mut Caller<'_, Host>, p: Pending) -> i32 {
    let place = answer_place(c);
    let host = c.data_mut();
    if host.ready {
        host.answer(place, p);
        return 1;
    }
    host.pending.push((place, p));
    0
}

fn given(c: &mut Caller<'_, Host>) -> Given {
    let place = answer_place(c);
    let host = c.data_mut();
    host.answers.remove(&place).unwrap_or_else(|| {
        host.misuse
            .get_or_insert_with(|| format!("no answer for the call {place}"));
        Given::default()
    })
}

fn slot(h: i32) -> usize {
    usize::try_from(h - 1).expect("handles start at 1")
}

const KINDS: [(Kind, &str, &[&str]); 3] = [
    (Kind::Item, "Item", &["price", "stock"]),
    (Kind::Order, "Order", &["customer", "amount"]),
    (Kind::Customer, "Customer", &["region", "tier"]),
];

fn cell<T: WasmTy + 'static>(
    l: &mut Linker<Host>,
    ty: &str,
    kind: Kind,
    to: fn(T) -> i64,
    from: fn(i64) -> T,
) -> wasmtime::Result<()> {
    l.func_wrap(
        "host",
        &format!("cell<{ty}>"),
        move |mut c: Caller<'_, Host>, v: T| c.data_mut().new_res(kind, to(v)),
    )?;
    l.func_wrap(
        "host",
        &format!("[method]Cell<{ty}>.get"),
        move |mut c: Caller<'_, Host>, h: i32| from(c.data_mut().res(kind, h)),
    )?;
    l.func_wrap(
        "host",
        &format!("[method]Cell<{ty}>.set"),
        move |mut c: Caller<'_, Host>, h: i32, v: T| c.data_mut().set_res(kind, h, to(v)),
    )?;
    l.func_wrap(
        "host",
        &format!("[resource-drop]Cell<{ty}>"),
        move |mut c: Caller<'_, Host>, h: i32| c.data_mut().drop_res(kind, h),
    )?;
    Ok(())
}

fn cells(l: &mut Linker<Host>) -> wasmtime::Result<()> {
    cell::<i64>(l, "i64", Kind::CellI64, |v| v, |k| k)?;
    cell::<f64>(
        l,
        "f64",
        Kind::CellF64,
        |v| i64::from_ne_bytes(v.to_ne_bytes()),
        |k| f64::from_ne_bytes(k.to_ne_bytes()),
    )?;
    cell::<i32>(l, "boolean", Kind::CellBool, i64::from, |k| {
        i32::from(k != 0)
    })
}

fn refusers(l: &mut Linker<Host>) -> Result<(), String> {
    let e = |x: wasmtime::Error| x.to_string();
    l.func_wrap("host", "refuseNum", |mut c: Caller<'_, Host>, k: i64| {
        refuse(&mut c, k)
    })
    .map_err(e)?;
    l.func_wrap("host", "refuseLater", |mut c: Caller<'_, Host>, k: i64| {
        asked(&mut c, Pending::Refused(k))
    })
    .map_err(e)?;
    l.func_wrap("host", "[result]refuseLater", |mut c: Caller<'_, Host>| {
        let k = given(&mut c).refused.unwrap_or(0);
        refuse(&mut c, k)
    })
    .map_err(e)?;
    Ok(())
}

fn linker(engine: &Engine) -> Result<Linker<Host>, String> {
    let mut l = Linker::new(engine);
    let e = |x: wasmtime::Error| x.to_string();
    l.func_wrap("host", "getNum", |_: Caller<'_, Host>, k: i64| num(k))
        .map_err(e)?;
    l.func_wrap("host", "getRate", |_: Caller<'_, Host>, r: i64| rate(r))
        .map_err(e)?;
    l.func_wrap("host", "loadNum", |mut c: Caller<'_, Host>, k: i64| {
        asked(&mut c, Pending::Num(k))
    })
    .map_err(e)?;
    l.func_wrap("host", "fetchRate", |mut c: Caller<'_, Host>, r: i64| {
        asked(&mut c, Pending::Rate(r))
    })
    .map_err(e)?;
    l.func_wrap(
        "host",
        "askNum",
        |mut c: Caller<'_, Host>, k: i64| -> wasmtime::Result<i64> {
            if is_refused(k) {
                refuse(&mut c, k)?;
                return Ok(0);
            }
            Ok(num(k))
        },
    )
    .map_err(e)?;
    refusers(&mut l)?;
    l.func_wrap("host", "askLater", |mut c: Caller<'_, Host>, k: i64| {
        asked(&mut c, Pending::Asked(k))
    })
    .map_err(e)?;
    l.func_wrap(
        "host",
        "[result]askLater",
        |mut c: Caller<'_, Host>| -> wasmtime::Result<i64> {
            let given = given(&mut c);
            if let Some(k) = given.refused {
                refuse(&mut c, k)?;
                return Ok(0);
            }
            Ok(given.value)
        },
    )
    .map_err(e)?;
    for f in ["[result]loadNum", "[result]fetchRate"] {
        l.func_wrap("host", f, |mut c: Caller<'_, Host>| given(&mut c).value)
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
            asked(&mut c, Pending::Res(kind, k))
        })
        .map_err(e)?;
        l.func_wrap(
            "host",
            &format!("[result]{load}"),
            |mut c: Caller<'_, Host>| i32::try_from(given(&mut c).value).unwrap_or(0),
        )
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
    l.func_wrap("host", "__keep", |mut c: Caller<'_, Host>, h: i32| {
        c.data_mut().keep(h);
    })
    .map_err(e)?;
    cells(&mut l).map_err(e)?;
    handler_hosts(&mut l).map_err(e)?;
    Ok(l)
}

fn handler_hosts(l: &mut Linker<Host>) -> wasmtime::Result<()> {
    l.func_wrap(
        "host",
        "[method]Item.apply",
        |mut c: Caller<'_, Host>, it: i32, h: i32| -> wasmtime::Result<i64> {
            let k = c.data_mut().res(Kind::Item, it);
            both(
                &mut c,
                h,
                [
                    method(Kind::Item, "price", k),
                    method(Kind::Item, "stock", k),
                ],
            )
        },
    )?;
    l.func_wrap(
        "host",
        "[method]Item.onSold",
        |mut c: Caller<'_, Host>, it: i32, h: i32| -> i32 {
            let k = c.data_mut().res(Kind::Item, it);
            let left = method(Kind::Item, "stock", k);
            c.data_mut().kept.push((Kept::Sold(left), h));
            it
        },
    )?;
    for (name, kind) in [
        ("later", Kept::Num),
        ("laterWith", Kept::With),
        ("laterText", Kept::Text),
        ("laterVoid", Kept::Void),
        ("laterAsync", Kept::AsyncNum),
        ("laterAsyncWith", Kept::AsyncWith),
        ("laterAsyncText", Kept::AsyncText),
        ("laterAsyncVoid", Kept::AsyncVoid),
    ] {
        l.func_wrap("host", name, move |mut c: Caller<'_, Host>, h: i32| {
            c.data_mut().kept.push((kind, h));
        })?;
    }
    l.func_wrap("host", "laterHear", |mut c: Caller<'_, Host>, h: i32| {
        for text in TEXTS {
            c.data_mut().kept.push((Kept::Hear(text), h));
        }
    })?;
    l.func_wrap(
        "host",
        "applyText",
        |mut c: Caller<'_, Host>, h: i32| -> wasmtime::Result<i64> {
            let name = call_name(vec![tsw::Wit::String], Some(tsw::Wit::S64), false);
            let f = export_fn(&mut c, &name)?.typed::<(i32, i32, i32), i64>(&c)?;
            let mut out = 0;
            for text in TEXTS {
                let (p, len) = put_str(&mut c, text)?;
                match call_back(&mut c, &f, (h, p, len)) {
                    Ok(x) => out ^= x,
                    r => return escaped(r, 0),
                }
            }
            Ok(out)
        },
    )?;
    l.func_wrap(
        "host",
        "applyNow",
        |mut c: Caller<'_, Host>, h: i32| -> wasmtime::Result<i64> { both(&mut c, h, [2, 5]) },
    )?;
    l.func_wrap(
        "host",
        "applyItem",
        |mut c: Caller<'_, Host>, k: i64, h: i32| -> wasmtime::Result<i64> {
            let it = c.data_mut().new_res(Kind::Item, k);
            let name = call_name(
                vec![tsw::Wit::Handle("Item".into())],
                Some(tsw::Wit::S64),
                false,
            );
            let f = export_fn(&mut c, &name)?.typed::<(i32, i32), i64>(&c)?;
            escaped(call_back(&mut c, &f, (h, it)), 0)
        },
    )?;
    Ok(())
}

fn both(c: &mut Caller<'_, Host>, h: i32, args: [i64; 2]) -> wasmtime::Result<i64> {
    let f = export_fn(c, &i64_to_i64())?.typed::<(i32, i64), i64>(&*c)?;
    let mut out = 0;
    for k in args {
        match call_back(c, &f, (h, k)) {
            Ok(x) => out ^= x,
            r => return escaped(r, 0),
        }
    }
    Ok(out)
}

const TEXTS: [&str; 2] = ["가나 abc", ""];

fn call_name(params: Vec<tsw::Wit>, result: Option<tsw::Wit>, is_async: bool) -> String {
    tsw::call_export_name(&tsw::FuncType::new(params, result, is_async))
}

fn i64_to_i64() -> String {
    call_name(vec![tsw::Wit::S64], Some(tsw::Wit::S64), false)
}

fn put_str(c: &mut Caller<'_, Host>, text: &str) -> wasmtime::Result<(i32, i32)> {
    let len = i32::try_from(text.len())?;
    let p = export_fn(c, "cabi_realloc")?
        .typed::<(i32, i32, i32, i32), i32>(&*c)?
        .call(&mut *c, (0, 0, 1, len))?;
    let m = c
        .get_export("memory")
        .and_then(Extern::into_memory)
        .ok_or_else(|| wasmtime::Error::msg("no exported memory"))?;
    m.write(
        &mut *c,
        usize::try_from(p.cast_unsigned())?,
        text.as_bytes(),
    )?;
    Ok((p, len))
}

fn export_fn(c: &mut Caller<'_, Host>, name: &str) -> wasmtime::Result<wasmtime::Func> {
    c.get_export(name)
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg(format!("no export `{name}`")))
}

fn no_host_values(l: &mut Linker<Host>, module: &Module) -> wasmtime::Result<()> {
    for imp in module.imports() {
        let name = imp.name();
        if !name.starts_with("[call-host]") && !name.starts_with("[result][call-host]") {
            continue;
        }
        let Some(ft) = imp.ty().func().cloned() else {
            continue;
        };
        let what = name.to_owned();
        l.func_new(imp.module(), name, ft, move |_, _, _| {
            Err(wasmtime::Error::msg(format!(
                "the test host gives no function values, but `{what}` was called"
            )))
        })?;
    }
    Ok(())
}

pub struct Runner {
    engine: Engine,
    linker: Linker<Host>,
}

pub struct Program {
    store: Store<Host>,
    inst: Instance,
    later: Vec<Outcome>,
    held: Vec<i32>,
    queue: Vec<(usize, Kept)>,
}

impl Runner {
    pub fn new() -> Result<Runner, String> {
        let mut cfg = Config::new();
        cfg.consume_fuel(true);
        cfg.memory_init_cow(false);
        cfg.cranelift_opt_level(OptLevel::None);
        let engine = Engine::new(&cfg).map_err(|e| e.to_string())?;
        let linker = linker(&engine)?;
        Ok(Runner { engine, linker })
    }

    pub fn load(&self, wasm: &[u8]) -> Result<Program, String> {
        self.load_with(wasm, &tsw::Interface::default())
    }

    pub fn load_with(&self, wasm: &[u8], iface: &tsw::Interface) -> Result<Program, String> {
        let module = Module::new(&self.engine, wasm).map_err(|e| format!("module: {e}"))?;
        let mut store = Store::new(&self.engine, Host::default());
        store.set_fuel(FUEL).map_err(|e| format!("fuel: {e}"))?;
        let mut linker = self.linker.clone();
        shaped::link(&mut linker, &module, &std::sync::Arc::new(iface.clone()))
            .map_err(|e| format!("link: {e}"))?;
        no_host_values(&mut linker, &module).map_err(|e| format!("link: {e}"))?;
        let inst = linker
            .instantiate(&mut store, &module)
            .map_err(|e| format!("instantiate: {e}"))?;
        Ok(Program {
            store,
            inst,
            later: vec![],
            held: vec![],
            queue: vec![],
        })
    }
}

#[derive(Debug)]
pub enum CallError {
    OutOfFuel,
    Harness(String),
}

enum Fail {
    Trap(String),
    Thrown(String),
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
        h.pending.clear();
        h.answers.clear();
        h.steps = 0;
        h.misuse = None;
        h.strict = false;
        h.reported.clear();
        h.kept.clear();
        h.said.clear();
        self.later.clear();
        self.held.clear();
        self.queue.clear();
        let mut r = if ex.is_async {
            self.call_async(ex, args)
        } else {
            self.call_sync(ex, args)
        };
        if r.is_ok()
            && let Err(f) = self.run_later()
        {
            r = Err(f);
        }
        if let Err(f) = self.settle_depth()
            && r.is_ok()
        {
            r = Err(f);
        }
        self.store.data_mut().kept.clear();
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
            Err(Fail::Thrown(t)) => Ok(Outcome::Thrown(t)),
            Err(Fail::Fuel) => Err(CallError::OutOfFuel),
            Err(Fail::Harness(m)) => Err(CallError::Harness(m)),
        }
    }

    fn reset_depth(&mut self) -> Result<(), Fail> {
        if let Some(g) = self.inst.get_global(&mut self.store, tsw::DEPTH_GLOBAL) {
            g.set(&mut self.store, Val::I32(0))
                .map_err(|e| Fail::Harness(e.to_string()))?;
        }
        Ok(())
    }

    fn settle_depth(&mut self) -> Result<(), Fail> {
        let Some(g) = self.inst.get_global(&mut self.store, tsw::DEPTH_GLOBAL) else {
            return Ok(());
        };
        let depth = g.get(&mut self.store).i32().unwrap_or(-1);
        g.set(&mut self.store, Val::I32(0))
            .map_err(|e| Fail::Harness(e.to_string()))?;
        if depth == 0 {
            Ok(())
        } else {
            Err(Fail::Harness(format!(
                "the call stack is {depth} deep after the call"
            )))
        }
    }

    pub fn take_said(&mut self) -> Vec<String> {
        std::mem::take(&mut self.store.data_mut().said)
    }

    pub fn take_later(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.later)
    }

    fn run_later(&mut self) -> Result<(), Fail> {
        self.hold()?;
        let mut i = 0;
        while i < self.queue.len() && i < LATER_MAX {
            let (b, kind) = self.queue[i];
            i += 1;
            let r = if kind.is_async() {
                self.run_kept_async((b, kind), i)
            } else {
                self.run_kept(self.held[b], kind, i)
            };
            match r {
                Ok(v) => {
                    self.later.push(Outcome::Value(v));
                    self.hold()?;
                    if i % 3 == 0 {
                        self.compact(i)?;
                    }
                }
                Err(f) => {
                    self.store.data_mut().kept.clear();
                    self.later.push(match f {
                        Fail::Trap(t) => Outcome::Trap(t),
                        Fail::Thrown(t) => Outcome::Thrown(t),
                        _ => return Err(f),
                    });
                    self.reset_depth()?;
                }
            }
        }
        self.compact(self.queue.len())?;
        if self.global("__heap_base")? != self.global("__held_lo")? {
            return Err(Fail::Harness(
                "`__compact` with no roots left held data".into(),
            ));
        }
        Ok(())
    }

    fn hold(&mut self) -> Result<(), Fail> {
        self.hold_with(None).map(|_| ())
    }

    fn hold_with(&mut self, frame: Option<i32>) -> Result<Option<i32>, Fail> {
        let kept = std::mem::take(&mut self.store.data_mut().kept);
        if kept.is_empty() {
            return Ok(frame);
        }
        let mut ptrs: Vec<i32> = frame.into_iter().collect();
        ptrs.extend(kept.iter().map(|(_, f)| *f));
        let n = i32::try_from(ptrs.len()).map_err(|_| Fail::Harness("too many roots".into()))?;
        let p = self.put_words(&ptrs)?;
        self.store.data_mut().strict = true;
        let at = self.one_i32("__hold", &[Val::I32(p), Val::I32(n)])?;
        let mut moved = self.words(at, ptrs.len())?.into_iter();
        let frame = frame.and_then(|_| moved.next());
        for ((kind, _), f) in kept.into_iter().zip(moved) {
            self.held.push(f);
            self.queue.push((self.held.len() - 1, kind));
        }
        match frame {
            Some(fp) => Ok(Some(self.one_i32("__thaw", &[Val::I32(fp)])?)),
            None => Ok(None),
        }
    }

    fn suspend(&mut self, fp: i32) -> Result<(i32, Vec<u8>), Fail> {
        let fp = self.hold_with(Some(fp))?.unwrap_or(fp);
        let off = self.one_i32("__pack", &[Val::I32(fp)])?;
        Ok((off, self.live()?))
    }

    fn put_words(&mut self, words: &[i32]) -> Result<i32, Fail> {
        let n =
            i32::try_from(words.len() * 4).map_err(|_| Fail::Harness("too many roots".into()))?;
        let p = self.one_i32(
            "cabi_realloc",
            &[Val::I32(0), Val::I32(0), Val::I32(4), Val::I32(n)],
        )?;
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let m = self.memory()?;
        m.write(&mut self.store, addr(p), &bytes)
            .map_err(|e| Fail::Harness(e.to_string()))?;
        Ok(p)
    }

    fn words(&mut self, at: i32, n: usize) -> Result<Vec<i32>, Fail> {
        let mut out = vec![0u8; n * 4];
        let m = self.memory()?;
        m.read(&self.store, addr(at), &mut out)
            .map_err(|e| Fail::Harness(e.to_string()))?;
        let (words, _) = out.as_chunks::<4>();
        Ok(words.iter().map(|w| i32::from_le_bytes(*w)).collect())
    }

    fn compact(&mut self, from: usize) -> Result<(), Fail> {
        let mut roots: Vec<usize> = self.queue[from.min(self.queue.len())..]
            .iter()
            .map(|(b, _)| *b)
            .collect();
        roots.sort_unstable();
        roots.dedup();
        let n = i32::try_from(roots.len()).map_err(|_| Fail::Harness("too many roots".into()))?;
        let ptrs: Vec<i32> = roots.iter().map(|b| self.held[*b]).collect();
        let p = self.put_words(&ptrs)?;
        self.store.data_mut().reported.clear();
        self.invoke("__compact", &[Val::I32(p), Val::I32(n)])?;
        let moved = self.words(p, roots.len())?;
        for (b, w) in roots.iter().zip(moved) {
            self.held[*b] = w;
        }
        for (b, p) in self.held.iter_mut().enumerate() {
            if !roots.contains(&b) {
                *p = -1;
            }
        }
        Ok(())
    }

    fn run_kept(&mut self, f: i32, kind: Kept, round: usize) -> Result<Value, Fail> {
        self.reset()?;
        let scramble = u8::try_from(round % 200).unwrap_or(0).wrapping_mul(0x3d);
        let base = self.global("__heap_base")?;
        let m = self.memory()?;
        if let Some(rest) = m.data_mut(&mut self.store).get_mut(base..) {
            rest.fill(scramble);
        }
        let mut args = vec![Val::I32(f)];
        match kind {
            Kept::With => args.push(Val::I64(7)),
            Kept::Sold(left) => args.push(Val::I64(left)),
            Kept::Hear(text) => {
                let (p, len) = self.put_str(text)?;
                args.extend([Val::I32(p), Val::I32(len)]);
            }
            _ => {}
        }
        let out = self.invoke(&kind.export(), &args)?;
        self.value_of(&out, kind.ret())
    }

    fn run_kept_async(&mut self, at: (usize, Kept), round: usize) -> Result<Value, Fail> {
        self.reset()?;
        let h = self.store.data_mut();
        h.pending.clear();
        h.answers.clear();
        let ready = std::mem::replace(&mut h.ready, round.is_multiple_of(2));
        let out = self.drive_kept_async(at, round);
        self.store.data_mut().ready = ready;
        out
    }

    fn drive_kept_async(&mut self, (b, kind): (usize, Kept), round: usize) -> Result<Value, Fail> {
        let mut args = vec![Val::I32(self.held[b])];
        if kind == Kept::AsyncWith {
            args.push(Val::I64(7));
        }
        let start = kind.export();
        let mut fp = self.one_i32(&start, &args)?;
        let mut scramble = u8::try_from(round % 200).unwrap_or(0).wrapping_mul(0x3d);
        loop {
            if self.state(fp)? == -1 {
                let out = self.invoke(&format!("{start}$result"), &[Val::I32(fp)])?;
                return self.value_of(&out, kind.ret());
            }
            let (off, blob) = self.suspend(fp)?;
            self.compact(round.saturating_sub(1))?;
            let place = self.next_answer()?;
            scramble = scramble.wrapping_add(0x5b);
            fp = self.restore(&blob, off, scramble)?;
            self.set_place(place)?;
            self.invoke(&format!("{start}$resume"), &[Val::I32(fp)])?;
        }
    }

    fn put_str(&mut self, text: &str) -> Result<(i32, i32), Fail> {
        let len = i32::try_from(text.len()).map_err(|_| Fail::Harness("text over 2 GiB".into()))?;
        let p = self.one_i32(
            "cabi_realloc",
            &[Val::I32(0), Val::I32(0), Val::I32(1), Val::I32(len)],
        )?;
        let at = addr(p);
        let m = self.memory()?;
        m.write(&mut self.store, at, text.as_bytes())
            .map_err(|e| Fail::Harness(e.to_string()))?;
        Ok((p, len))
    }

    fn vals_of(&mut self, args: &[Value]) -> Result<Vec<Val>, Fail> {
        let mut out = Vec::new();
        for a in args {
            match a {
                Value::I64(x) => out.push(Val::I64(*x)),
                Value::F64(b) => out.push(Val::F64(*b)),
                Value::Bool(b) => out.push(Val::I32(i32::from(*b))),
                Value::Str(text) => {
                    let (p, len) = self.put_str(text)?;
                    out.extend([Val::I32(p), Val::I32(len)]);
                }
                Value::Void => out.push(Val::I32(0)),
            }
        }
        Ok(out)
    }

    fn live(&mut self) -> Result<Vec<u8>, Fail> {
        let lo = self.global("__live_lo")?;
        let hi = self.global("__live_hi")?;
        let m = self.memory()?;
        m.data(&self.store)
            .get(lo..hi)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| Fail::Harness("live block out of memory".into()))
    }

    fn restore(&mut self, blob: &[u8], off: i32, scramble: u8) -> Result<i32, Fail> {
        let len =
            i32::try_from(blob.len()).map_err(|_| Fail::Harness("block over 2 GiB".into()))?;
        let base = addr(self.one_i32("__blob", &[Val::I32(len)])?);
        let m = self.memory()?;
        let d = m.data_mut(&mut self.store);
        let Some(rest) = d.get_mut(base..) else {
            return Err(Fail::Harness("blob base out of memory".into()));
        };
        rest.fill(scramble);
        let Some(dst) = rest.get_mut(..blob.len()) else {
            return Err(Fail::Harness("blob does not fit".into()));
        };
        dst.copy_from_slice(blob);
        self.one_i32("__unpack", &[Val::I32(len), Val::I32(off)])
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
        if let Err(e) = f.call(&mut self.store, args, &mut out) {
            return Err(self
                .take_thrown()
                .map_or_else(|| classify(&e), Fail::Thrown));
        }
        if let Some(t) = self.take_thrown() {
            return Err(Fail::Thrown(t));
        }
        Ok(out)
    }

    fn take_thrown(&mut self) -> Option<String> {
        let at = self
            .inst
            .get_global(&mut self.store, tsw::THROWN_GLOBAL)?
            .get(&mut self.store)
            .i32()
            .filter(|at| *at != 0)?;
        let memory = self.memory().ok()?;
        let e = tsw::thrown(memory.data(&self.store), at.cast_unsigned())?;
        let clear = self.inst.get_func(&mut self.store, tsw::THROW)?;
        clear.call(&mut self.store, &[Val::I32(0)], &mut []).ok()?;
        Some(format!("{}: {}", e.name, e.message))
    }

    fn call_sync(&mut self, ex: &Export, args: &[Value]) -> Result<Value, Fail> {
        self.reset()?;
        let a = self.vals_of(args)?;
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

    fn string(&mut self, area: i32) -> Result<Value, Fail> {
        let m = self.memory()?;
        let d = m.data(&self.store);
        let word = |at: i32| -> Result<usize, Fail> {
            let at = addr(at);
            let w = d
                .get(at..at + 4)
                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                .map(u32::from_le_bytes)
                .ok_or_else(|| Fail::Harness("string out of memory".into()))?;
            usize::try_from(w).map_err(|_| Fail::Harness("string too long".into()))
        };
        let p = word(area)?;
        let len = word(area + 4)?;
        let bytes = d
            .get(p..p + len)
            .ok_or_else(|| Fail::Harness("string out of memory".into()))?;
        String::from_utf8(bytes.to_vec())
            .map(Value::Str)
            .map_err(|e| Fail::Harness(format!("string is not UTF-8: {e}")))
    }

    fn state(&mut self, fp: i32) -> Result<i64, Fail> {
        let m = self.memory()?;
        let at = addr(fp);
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
        Ok(addr(v))
    }

    fn one_i32(&mut self, name: &str, args: &[Val]) -> Result<i32, Fail> {
        let out = self.invoke(name, args)?;
        match out.as_slice() {
            [Val::I32(x)] => Ok(*x),
            _ => Err(Fail::Harness(format!("`{name}` did not return one i32"))),
        }
    }

    fn next_answer(&mut self) -> Result<i64, Fail> {
        let place = self.store.data_mut().answer_one();
        place.ok_or_else(|| Fail::Harness("suspended without a pending host call".into()))
    }

    fn set_place(&mut self, place: i64) -> Result<(), Fail> {
        let g = self.inst.get_global(&mut self.store, tsw::ANSWER_GLOBAL);
        g.map_or(Ok(()), |g| g.set(&mut self.store, Val::I64(place)))
            .map_err(|e| Fail::Harness(e.to_string()))
    }

    fn call_async(&mut self, ex: &Export, args: &[Value]) -> Result<Value, Fail> {
        self.reset()?;
        let a = self.vals_of(args)?;
        let mut fp = self.one_i32(&ex.name, &a)?;
        let mut scramble = 0u8;
        loop {
            if self.state(fp)? == -1 {
                let out = self.invoke(&format!("{}$result", ex.name), &[Val::I32(fp)])?;
                return self.value_of(&out, ex.ret);
            }
            let (off, blob) = self.suspend(fp)?;
            let place = self.next_answer()?;
            scramble = scramble.wrapping_add(0x5b);
            fp = self.restore(&blob, off, scramble)?;
            self.set_place(place)?;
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

fn addr(p: i32) -> usize {
    usize::try_from(p.cast_unsigned()).unwrap_or(usize::MAX)
}
