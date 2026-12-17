use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use tsw::{Interface, Item, TrapSite};

use crate::error::{Error, Trap};
use crate::val::Val;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Raw {
    I32(i32),
    I64(i64),
    F32(u32),
    F64(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RawTy {
    I32,
    I64,
    F32,
    F64,
}

impl RawTy {
    pub(crate) fn zero(self) -> Raw {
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
    Fns,
    Site,
    LiveLo,
    LiveHi,
    Budget,
}

impl Global {
    pub(crate) const ALL: [Global; 5] = [
        Global::Fns,
        Global::Site,
        Global::LiveLo,
        Global::LiveHi,
        Global::Budget,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Global::Fns => "__fns",
            Global::Site => tsw::SITE_GLOBAL,
            Global::LiveLo => "__live_lo",
            Global::LiveHi => "__live_hi",
            Global::Budget => tsw::BUDGET_GLOBAL,
        }
    }
}

pub(crate) trait Guest<T> {
    fn state(&mut self) -> &mut State<T>;
    fn memory(&mut self) -> &mut [u8];
    fn global(&mut self, g: Global) -> Result<i32, Error>;
    fn global_i64(&mut self, g: Global) -> Result<i64, Error>;
    fn set_global_i64(&mut self, g: Global, v: i64) -> Result<(), Error>;
    fn call_raw(&mut self, f: usize, args: &[Raw], out: &mut [Raw]) -> Result<(), Error>;
    fn reset(&mut self) -> Result<(), Error>;
    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, Error>;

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
    #[cfg_attr(
        not(feature = "wasmtime"),
        expect(dead_code, reason = "only the wasmtime engine reads parameter types")
    )]
    pub(crate) params: Vec<RawTy>,
    pub(crate) results: Vec<RawTy>,
}

pub(crate) struct Shape {
    pub(crate) iface: Interface,
    pub(crate) sites: Vec<TrapSite>,
    pub(crate) funcs: Vec<FuncInfo>,
    pub(crate) by_name: HashMap<String, usize>,
    pub(crate) fn_params: HashMap<String, Vec<Option<Arc<str>>>>,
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

    pub(crate) fn export(&self, name: &str) -> Result<&Item, Error> {
        self.iface
            .export(name)
            .ok_or_else(|| Error::Link(format!("the program exports no function `{name}`")))
    }

    pub(crate) fn import(&self, name: &str) -> Result<&Item, Error> {
        self.iface
            .import(name)
            .ok_or_else(|| Error::Link(format!("the program imports no function `{name}`")))
    }

    pub(crate) fn trap(&self, message: String, site: i32) -> Error {
        let site = usize::try_from(site)
            .ok()
            .and_then(|s| s.checked_sub(1))
            .and_then(|s| self.sites.get(s))
            .cloned();
        Error::Trap(Trap { message, site })
    }
}

pub(crate) struct Block {
    pub(crate) ptr: AtomicI32,
}

impl Block {
    pub(crate) fn get(&self) -> i32 {
        self.ptr.load(Ordering::Relaxed)
    }

    pub(crate) fn set(&self, p: i32) {
        self.ptr.store(p, Ordering::Relaxed);
    }
}

pub(crate) struct Resources {
    next: u32,
    table: HashMap<u32, (String, Box<dyn Any + Send>)>,
}

impl Resources {
    pub(crate) fn insert(&mut self, name: String, v: Box<dyn Any + Send>) -> Result<u32, Error> {
        self.next = self
            .next
            .checked_add(1)
            .filter(|h| i32::try_from(*h).is_ok())
            .ok_or_else(|| Error::engine("resource handles ran out"))?;
        self.table.insert(self.next, (name, v));
        Ok(self.next)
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

    pub(crate) fn len(&self) -> usize {
        self.table.len()
    }
}

pub(crate) struct Rt {
    pub(crate) answer: Option<Val>,
    pub(crate) waiting: Option<(String, u64)>,
    pub(crate) next_ticket: u64,
    pub(crate) current: Option<Arc<Block>>,
    pub(crate) blocks: Vec<Arc<Block>>,
    pub(crate) resources: Resources,
    pub(crate) budget: Option<i64>,
    pub(crate) budget_set: bool,
}

impl Rt {
    fn new() -> Rt {
        Rt {
            answer: None,
            waiting: None,
            next_ticket: 0,
            current: None,
            blocks: Vec::new(),
            resources: Resources {
                next: 0,
                table: HashMap::new(),
            },
            budget: None,
            budget_set: false,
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

impl<T> State<T> {
    pub(crate) fn new(
        data: T,
        shape: Arc<Shape>,
        handles: Handles,
        max_memory: Option<usize>,
    ) -> State<T> {
        State {
            data,
            shape,
            rt: Rt::new(),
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
