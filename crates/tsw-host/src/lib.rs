#![deny(unsafe_code)]

pub mod abi;
mod collections;
mod dates;
mod engine;
mod engine_glue;
mod error;
mod host;
mod own_wit;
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
pub use own_wit::{own_name, own_wit, ts_name};
pub use program::{Export, Program, Run, Task};
pub use rust_decimal::Decimal;
pub use scope::Scope;
pub use tsw::{
    ABI_VERSION, Choices, Class, DateKind, Field, FuncType, Hole, Kind, Kinds, MAX_DEEP, MapKind,
    Tag, TextForm, TextForms, TrapKind, Tree, Wit, WorldFunc,
};
pub use tsw_host_derive::{Enum, Record, Tagged, Union};
pub use val::{
    Args, FuncRef, Generic, MAX_PLACES, Places, Ret, Val, Value, name_type, optional_field,
};
pub use world::{Methods, Space};
