use std::sync::Arc;

use wasmi::errors::HostError;
use wasmi::{AsContextMut, Func, FuncType, Val as WVal};

use crate::abi::Memory as GuestMemory;
use crate::engine::{
    Block, FN_NAME, Global, Guest, Handles as AnyHandles, HostCall, Import, Limits, Raw, RawTy,
    Shape, State, guarded, trapped,
};
use crate::engine_glue::engine_glue;
use crate::error::Error;

engine_glue!(wasmi, Wasmi, wasmi_limits, "wasmtime", Wasmtime);

impl HostError for Fail {}

fn fail(e: Error) -> wasmi::Error {
    wasmi::Error::host(Fail(e))
}

fn engine_error(e: wasmi::Error) -> Error {
    Error::engine(e)
}

fn func_type(_: &wasmi::Engine, params: &[RawTy], results: &[RawTy]) -> FuncType {
    FuncType::new(
        params.iter().map(|t| ty(*t)),
        results.iter().map(|t| ty(*t)),
    )
}

fn to_w(r: Raw) -> WVal {
    match r {
        Raw::I32(x) => WVal::I32(x),
        Raw::I64(x) => WVal::I64(x),
        Raw::F32(x) => WVal::F32(wasmi::F32::from_bits(x)),
        Raw::F64(x) => WVal::F64(wasmi::F64::from_bits(x)),
    }
}

fn from_w(v: &WVal) -> Result<Raw, Error> {
    Ok(match v {
        WVal::I32(x) => Raw::I32(*x),
        WVal::I64(x) => Raw::I64(*x),
        WVal::F32(x) => Raw::F32(x.to_bits()),
        WVal::F64(x) => Raw::F64(x.to_bits()),
        v => return Err(Error::engine(format!("unsupported value {v:?}"))),
    })
}

fn fast_call<T: 'static>(
    _: impl AsContextMut<Data = State<T>>,
    _: Func,
    _: usize,
    _: &[Raw],
    _: &mut [Raw],
) -> Option<Result<(), wasmi::Error>> {
    None
}

fn convert<T: 'static>(g: &mut dyn Guest<T>, e: wasmi::Error) -> Error {
    if e.downcast_ref::<Fail>().is_some() {
        return match e.downcast::<Fail>() {
            Some(Fail(e)) => e,
            None => Error::engine("host error lost"),
        };
    }
    if let Some(code) = e.as_trap_code() {
        return trapped(g, code == wasmi::TrapCode::StackOverflow, e.to_string());
    }
    Error::engine(e)
}
