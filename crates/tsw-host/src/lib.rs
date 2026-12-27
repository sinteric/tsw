#![deny(unsafe_code)]

pub mod abi;
mod collections;
mod dates;
mod engine;
mod engine_glue;
mod error;
mod host;
mod program;
mod scope;
mod val;
#[cfg(feature = "wasmi")]
mod wasmi_engine;
#[cfg(feature = "wasmtime")]
mod wasmtime_engine;
mod world;

pub use collections::{Dict, Entries, PartialDict};
pub use engine::Engine;
pub use error::{Error, HostError, Stop, Thrown, Trap};
pub use host::{
    Answer, Async, Cx, DEFAULT_NESTED, FnRet, GuestFn, Host, HostFn, IntoAsyncFunc, IntoFunc, Kept,
    Res, Resource, Ticket, Waiting,
};
pub use indexmap;
pub use jiff;
pub use program::{Export, Program, Run, Task};
pub use rust_decimal::Decimal;
pub use scope::Scope;
pub use tsw::{
    ABI_VERSION, Choices, DateKind, Field, FuncType, MapKind, Tag, TrapKind, Wit, WorldFunc,
};
pub use tsw_host_derive::{Enum, Record, Tagged};
pub use val::{
    Args, FuncRef, Generic, MAX_PLACES, Places, Ret, Val, Value, name_type, optional_field, ts_name,
};
pub use world::{Methods, Space};
