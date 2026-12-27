use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use tsw::{Item, TrapKind, TrapSite, Wit};

use crate::abi::{self, Memory};
use crate::error::{Error, LiveError, Stop, Thrown, Trap};
use crate::host::Waiting;
use crate::scope::Lent;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Raw {
    I32(i32),
    I64(i64),
    F32(u32),
    F64(u64),
}

impl Raw {
    fn zeroed(self) -> Raw {
        match self {
            Raw::I32(_) => Raw::I32(0),
            Raw::I64(_) => Raw::I64(0),
            Raw::F32(_) => Raw::F32(0),
            Raw::F64(_) => Raw::F64(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawTy {
    I32,
    I64,
    F32,
    F64,
}

impl RawTy {
    pub fn zero(self) -> Raw {
        match self {
            RawTy::I32 => Raw::I32(0),
            RawTy::I64 => Raw::I64(0),
            RawTy::F32 => Raw::F32(0),
            RawTy::F64 => Raw::F64(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Global {
    Site,
    LiveLo,
    LiveHi,
    Budget,
    Depth,
    Stack,
    Thrown,
    Answer,
}

impl Global {
    pub(crate) const ALL: [Global; 8] = [
        Global::Site,
        Global::LiveLo,
        Global::LiveHi,
        Global::Budget,
        Global::Depth,
        Global::Stack,
        Global::Thrown,
        Global::Answer,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Global::Site => tsw::SITE_GLOBAL,
            Global::LiveLo => "__live_lo",
            Global::LiveHi => "__live_hi",
            Global::Budget => tsw::BUDGET_GLOBAL,
            Global::Depth => tsw::DEPTH_GLOBAL,
            Global::Stack => tsw::STACK_GLOBAL,
            Global::Thrown => tsw::THROWN_GLOBAL,
            Global::Answer => tsw::ANSWER_GLOBAL,
        }
    }
}

pub(crate) trait Guest<T>: Memory {
    fn state(&mut self) -> &mut State<T>;
    fn has_global(&mut self, g: Global) -> bool;
    fn global(&mut self, g: Global) -> Result<i32, Error>;
    fn set_global(&mut self, g: Global, v: i32) -> Result<(), Error>;
    fn global_i64(&mut self, g: Global) -> Result<i64, Error>;
    fn set_global_i64(&mut self, g: Global, v: i64) -> Result<(), Error>;
    fn call_raw(&mut self, f: usize, args: &[Raw], out: &mut [Raw]) -> Result<(), Error>;
    fn reset(&mut self) -> Result<(), Error>;

    fn invoke(&mut self, f: usize, args: &[Raw]) -> Result<Vec<Raw>, Error> {
        let shape = Arc::clone(&self.state().shape);
        let ex = shape
            .funcs
            .get(f)
            .ok_or_else(|| Error::engine("no such export"))?;
        let mut out: Vec<Raw> = ex.results.iter().map(|t| t.zero()).collect();
        self.call_raw(f, args, &mut out)?;
        Ok(out)
    }
}

pub(crate) struct FuncInfo {
    pub(crate) name: String,
    pub(crate) params: Vec<RawTy>,
    pub(crate) results: Vec<RawTy>,
}

static NEXT_PROGRAM: AtomicU64 = AtomicU64::new(1);
static NEXT_HANDLE: AtomicU32 = AtomicU32::new(1);

pub(crate) fn program_id() -> u64 {
    NEXT_PROGRAM.fetch_add(1, Ordering::Relaxed)
}

pub(crate) struct Signature {
    pub(crate) params: Vec<Wit>,
    pub(crate) result: Option<Wit>,
    pub(crate) is_async: bool,
}

impl Signature {
    pub(crate) fn by_name(items: Vec<Item>) -> HashMap<String, Signature> {
        let one = |i: Item| {
            let sig = Signature {
                params: i.func.param_types(),
                result: i.func.result,
                is_async: i.func.is_async,
            };
            (i.name, sig)
        };
        items.into_iter().map(one).collect()
    }
}

pub(crate) struct Shape {
    pub(crate) id: u64,
    pub(crate) imports: HashMap<String, Signature>,
    pub(crate) exports: HashMap<String, Signature>,
    pub(crate) sites: Vec<TrapSite>,
    pub(crate) funcs: Vec<FuncInfo>,
    pub(crate) by_name: HashMap<String, usize>,
    pub(crate) reset: usize,
}

impl Shape {
    pub(crate) fn func(&self, name: &str) -> Result<usize, Error> {
        self.by_name
            .get(name)
            .copied()
            .ok_or_else(|| Error::Link(format!("the program exports no function `{name}`")))
    }

    pub(crate) fn realloc(&self) -> Result<usize, Error> {
        self.func("cabi_realloc")
    }

    pub(crate) fn export(&self, name: &str) -> Result<&Signature, Error> {
        self.exports
            .get(name)
            .ok_or_else(|| Error::Link(format!("the program exports no function `{name}`")))
    }

    pub(crate) fn import(&self, name: &str) -> Result<&Signature, Error> {
        self.imports
            .get(name)
            .ok_or_else(|| Error::Link(format!("the program imports no function `{name}`")))
    }

    pub(crate) fn own_fn(&self, f: &crate::val::FuncRef) -> Result<(), Error> {
        match &f.at {
            crate::val::FnAt::Guest { prog, .. } => self.own(*prog, "this function"),
            crate::val::FnAt::Host(_) => Ok(()),
        }
    }

    pub(crate) fn own(&self, prog: u64, what: &str) -> Result<(), Error> {
        if prog == self.id {
            Ok(())
        } else {
            Err(Error::ty(format!("{what} belongs to another program")))
        }
    }

    fn site(&self, site: u32) -> Option<TrapSite> {
        tsw::lookup_site(&self.sites, site)
    }
}

pub(crate) fn trapped<T>(g: &mut dyn Guest<T>, overflow: bool, text: String) -> Error {
    let site = g.global(Global::Site).unwrap_or(0).cast_unsigned();
    if !overflow && let Some(t) = thrown(g) {
        return t.into();
    }
    let stop = if overflow {
        Stop::Stack
    } else {
        match tsw::site_kind(site) {
            Some(TrapKind::Budget) => Stop::Budget,
            Some(TrapKind::Memory) => Stop::Memory,
            Some(k) => Stop::Guest(k),
            None => Stop::Engine,
        }
    };
    let message = if stop == Stop::Engine {
        text
    } else {
        stop.message()
    };
    stopped(g, stop, message)
}

fn thrown<T>(g: &mut dyn Guest<T>) -> Option<Thrown> {
    if !g.has_global(Global::Thrown) {
        return None;
    }
    let at = g.global(Global::Thrown).ok().filter(|at| *at != 0)?;
    let t = tsw::thrown(g.memory(), at.cast_unsigned())?;
    let site = g.state().shape.site(t.site);
    let stack = calls(g, t.depth);
    let live = Some(LiveError {
        prog: g.state().shape.id,
        call_gen: g.state().rt.call_gen,
        at: t.error,
    });
    Some(Thrown {
        name: t.name,
        message: t.message,
        site,
        stack,
        live,
    })
}

pub(crate) fn unthrown<T>(g: &mut dyn Guest<T>) -> Result<(), Error> {
    let Some(t) = thrown(g) else {
        return Ok(());
    };
    call_named(g, tsw::THROW, &[Raw::I32(0)])?;
    Err(t.into())
}

fn throw_into<T>(g: &mut dyn Guest<T>, t: &Thrown) -> Result<(), Error> {
    let here = (g.state().shape.id, g.state().rt.call_gen);
    let live = t.live.filter(|l| (l.prog, l.call_gen) == here);
    let at = if let Some(live) = live {
        Raw::I32(live.at.cast_signed())
    } else {
        let mut args = Vec::with_capacity(4);
        for text in [&t.name, &t.message] {
            let bytes = text.as_bytes();
            let len = u32::try_from(bytes.len()).map_err(|_| Error::ty("a text over 4 GiB"))?;
            let p = abi::realloc(g, 1, len)?;
            abi::write(g, p, bytes)?;
            args.extend([Raw::I32(p.cast_signed()), Raw::I32(len.cast_signed())]);
        }
        let made = call_named(g, tsw::NEW_ERROR, &args)?;
        made.first()
            .copied()
            .ok_or_else(|| Error::engine("`__new_error` gave nothing"))?
    };
    call_named(g, tsw::THROW, &[at]).map(drop)
}

pub(crate) fn call_named<T>(
    g: &mut dyn Guest<T>,
    name: &str,
    args: &[Raw],
) -> Result<Vec<Raw>, Error> {
    let f = g.state().shape.func(name)?;
    g.invoke(f, args)
}

fn calls<T>(g: &mut dyn Guest<T>, depth: u32) -> Vec<TrapSite> {
    if !g.has_global(Global::Stack) {
        return Vec::new();
    }
    let shape = Arc::clone(&g.state().shape);
    g.global(Global::Stack).map_or_else(
        |_| Vec::new(),
        |at| tsw::stack_sites(&shape.sites, g.memory(), at.cast_unsigned(), 0, depth),
    )
}

fn place<T>(g: &mut dyn Guest<T>) -> (Option<TrapSite>, Vec<TrapSite>) {
    let site = g.global(Global::Site).unwrap_or(0).cast_unsigned();
    let site = g.state().shape.site(site);
    let depth = g.global(Global::Depth).unwrap_or(0).cast_unsigned();
    (site, calls(g, depth))
}

pub(crate) fn stopped<T>(g: &mut dyn Guest<T>, stop: Stop, message: String) -> Error {
    let (site, stack) = place(g);
    Error::Trap(Box::new(Trap {
        stop,
        message,
        site,
        stack,
    }))
}

pub(crate) struct Block {
    ptr: AtomicU64,
    res: OnceLock<Vec<u32>>,
}

impl Block {
    pub(crate) fn pending() -> Self {
        Self {
            ptr: AtomicU64::new(u64::MAX),
            res: OnceLock::new(),
        }
    }

    pub(crate) fn held_res(&self) -> &[u32] {
        self.res.get().map_or(&[], Vec::as_slice)
    }

    pub(crate) fn set_res(&self, res: Vec<u32>) {
        self.res.get_or_init(|| res);
    }

    pub(crate) fn get(&self) -> Option<u32> {
        u32::try_from(self.ptr.load(Ordering::Relaxed)).ok()
    }

    pub(crate) fn set(&self, p: u32) {
        self.ptr.store(u64::from(p), Ordering::Relaxed);
    }
}

pub(crate) const FN_NAME: &str = "(function)";

pub(crate) type HostCall = Arc<dyn Any + Send + Sync>;

pub(crate) struct Resources {
    table: HashMap<u32, (String, Box<dyn Any + Send>)>,
}

impl Resources {
    pub(crate) fn insert(&mut self, name: String, v: Box<dyn Any + Send>) -> Result<u32, Error> {
        let h = NEXT_HANDLE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |h| {
                h.checked_add(1).filter(|n| i32::try_from(*n).is_ok())
            })
            .map_err(|_| Error::engine("resource handles ran out"))?;
        self.table.insert(h, (name, v));
        Ok(h)
    }

    pub(crate) fn get_mut(&mut self, h: u32, name: &str) -> Result<&mut (dyn Any + Send), Error> {
        match self.table.get_mut(&h) {
            Some((n, v)) if n == name => Ok(v.as_mut()),
            Some((n, _)) => Err(Error::ty(format!("handle {h} is a {n}, not a {name}"))),
            None => Err(Error::ty(format!("no live {name} with handle {h}"))),
        }
    }

    pub(crate) fn remove(&mut self, h: u32, name: &str) -> Result<Box<dyn Any + Send>, Error> {
        self.get_mut(h, name)?;
        self.table
            .remove(&h)
            .map(|(_, v)| v)
            .ok_or_else(|| Error::ty(format!("no live {name} with handle {h}")))
    }

    pub(crate) fn is_live(&self, h: u32) -> bool {
        self.table.contains_key(&h)
    }

    pub(crate) fn free(&mut self, h: u32) -> bool {
        self.table.remove(&h).is_some()
    }

    pub(crate) fn sorted_live(&self, hs: impl IntoIterator<Item = u32>) -> Vec<u32> {
        let mut v: Vec<u32> = hs.into_iter().filter(|h| self.is_live(*h)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub(crate) fn len(&self) -> usize {
        self.table.len()
    }

    pub(crate) fn host_fn(&self, h: u32) -> Option<HostCall> {
        match self.table.get(&h) {
            Some((n, v)) if n == FN_NAME => v.downcast_ref::<HostCall>().cloned(),
            _ => None,
        }
    }

    pub(crate) fn is_fn(&self, h: u32) -> bool {
        self.table.get(&h).is_some_and(|(n, _)| n == FN_NAME)
    }
}

pub(crate) struct Rt {
    pub(crate) answer: Option<Result<crate::abi::Stash, Thrown>>,
    pub(crate) answers: HashMap<i64, Result<crate::abi::Stash, Thrown>>,
    pub(crate) waiting: Vec<Waiting>,
    pub(crate) next_ticket: u64,
    pub(crate) pending: Vec<(u32, Arc<Block>)>,
    pub(crate) keep_lifted: bool,
    pub(crate) gave_held: bool,
    pub(crate) given: Vec<u32>,
    pub(crate) seg_held: Vec<u32>,
    pub(crate) blocks: Vec<Arc<Block>>,
    pub(crate) tasks: Vec<Arc<[u32]>>,
    pub(crate) reports: Option<Vec<u32>>,
    pub(crate) unheld: Vec<u32>,
    pub(crate) resources: Resources,
    pub(crate) budget: Option<i64>,
    pub(crate) budget_set: bool,
    pub(crate) nested: u32,
    pub(crate) max_nested: u32,
    pub(crate) call_gen: u64,
    pub(crate) lent: Option<Lent>,
}

impl Rt {
    fn new(max_nested: u32) -> Rt {
        Rt {
            answer: None,
            answers: HashMap::new(),
            waiting: Vec::new(),
            next_ticket: 0,
            pending: Vec::new(),
            keep_lifted: false,
            gave_held: false,
            given: Vec::new(),
            seg_held: Vec::new(),
            blocks: Vec::new(),
            tasks: Vec::new(),
            reports: None,
            unheld: Vec::new(),
            resources: Resources {
                table: HashMap::new(),
            },
            budget: None,
            budget_set: false,
            nested: 0,
            max_nested,
            call_gen: 0,
            lent: None,
        }
    }
}

pub(crate) struct State<T> {
    pub(crate) data: T,
    pub(crate) shape: Arc<Shape>,
    pub(crate) rt: Rt,
    pub(crate) handles: Handles,
    #[cfg(feature = "wasmi")]
    pub(crate) wasmi_limits: wasmi::StoreLimits,
    #[cfg(feature = "wasmtime")]
    pub(crate) wasmtime_limits: wasmtime::StoreLimits,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub(crate) memory: Option<usize>,
    pub(crate) nested: u32,
}

impl<T> State<T> {
    pub(crate) fn new(data: T, shape: Arc<Shape>, handles: Handles, limits: Limits) -> State<T> {
        let max_memory = limits.memory;
        State {
            data,
            shape,
            rt: Rt::new(limits.nested),
            handles,
            #[cfg(feature = "wasmi")]
            wasmi_limits: max_memory
                .map_or_else(wasmi::StoreLimitsBuilder::new, |m| {
                    wasmi::StoreLimitsBuilder::new().memory_size(m)
                })
                .build(),
            #[cfg(feature = "wasmtime")]
            wasmtime_limits: max_memory
                .map_or_else(wasmtime::StoreLimitsBuilder::new, |m| {
                    wasmtime::StoreLimitsBuilder::new().memory_size(m)
                })
                .build(),
        }
    }
}

pub(crate) enum Handles {
    #[cfg(feature = "wasmi")]
    Wasmi(crate::wasmi_engine::Handles),
    #[cfg(feature = "wasmtime")]
    Wasmtime(crate::wasmtime_engine::Handles),
}

pub(crate) type RawFn<T> =
    Arc<dyn Fn(&mut dyn Guest<T>, &[Raw], &mut [Raw]) -> Result<(), Error> + Send + Sync>;

pub(crate) fn guarded<T>(
    f: &RawFn<T>,
    g: &mut dyn Guest<T>,
    args: &[Raw],
    out: &mut [Raw],
) -> Result<(), Error> {
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(g, args, out)));
    let done = ran.unwrap_or_else(|p| {
        let m = p
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "no message".to_owned());
        Err(Error::host(format!("the host function panicked: {m}")))
    });
    match done {
        Err(Error::Thrown(t)) => {
            throw_into(g, &t)?;
            for r in out {
                *r = r.zeroed();
            }
            Ok(())
        }
        Err(Error::Host(mut h)) if h.site.is_none() => {
            (h.site, h.stack) = place(g);
            Err(Error::Host(h))
        }
        done => done,
    }
}

pub(crate) struct Import<T> {
    pub(crate) params: Vec<RawTy>,
    pub(crate) results: Vec<RawTy>,
    pub(crate) f: RawFn<T>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    #[cfg(feature = "wasmi")]
    Wasmi,
    #[cfg(feature = "wasmtime")]
    Wasmtime,
}

impl Engine {
    pub const ALL: &[Engine] = &[
        #[cfg(feature = "wasmi")]
        Engine::Wasmi,
        #[cfg(feature = "wasmtime")]
        Engine::Wasmtime,
    ];
}
