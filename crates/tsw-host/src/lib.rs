#![deny(unsafe_code)]

pub mod abi;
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

pub use engine::Engine;
pub use error::{Error, Stop, Trap};
pub use host::{
    Answer, Cx, DEFAULT_NESTED, GuestFn, Host, IntoAsyncFunc, IntoFunc, Kept, Res, Resource, Ticket,
};
pub use program::{Export, Program, Run, Task};
pub use rust_decimal::Decimal;
pub use scope::Scope;
pub use tsw::{ABI_VERSION, TrapKind, Wit, WorldFunc, WorldParam};
pub use tsw_host_derive::{Enum, Record, Tagged, Variant};
pub use val::{Args, FuncRef, Generic, MAX_PLACES, Places, Ret, Val, Value, name_type, ts_name};
pub use world::{Methods, Space};
