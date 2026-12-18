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

pub use engine::Engine;
pub use error::{Error, Stop, Trap};
pub use host::{
    Answer, Cx, GuestFn, Host, IntoAsyncFunc, IntoFunc, Kept, MAX_NESTED, Res, Resource, Ticket,
};
pub use program::{Export, Program, Run, Task};
pub use scope::Scope;
pub use tsw::{ABI_VERSION, TrapKind, Wit};
pub use tsw_host_derive::{Enum, Record, Variant};
pub use val::{Args, FuncRef, Ret, Val, Value, take_field};
