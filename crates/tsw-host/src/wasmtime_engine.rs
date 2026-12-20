use std::sync::Arc;

use wasmtime::{AsContextMut, Func, FuncType, Val as WVal, ValRaw};

use crate::abi::Memory as GuestMemory;
use crate::engine::{
    Block, FN_NAME, Global, Guest, Handles as AnyHandles, HostCall, Import, Limits, Raw, RawTy,
    Shape, State, guarded, trapped,
};
use crate::engine_glue::engine_glue;
use crate::error::Error;

engine_glue!(wasmtime, Wasmtime, wasmtime_limits, "wasmi", Wasmi);

impl std::error::Error for Fail {}

fn fail(e: Error) -> wasmtime::Error {
    wasmtime::Error::new(Fail(e))
}

const STACK_PER_LEVEL: usize = 32 * 1024;

const DEFAULT_WASM_STACK: usize = 512 * 1024;

pub(crate) fn engine_for(levels: u32, was: &wasmtime::Engine) -> Result<wasmtime::Engine, String> {
    let stack = usize::try_from(levels)
        .unwrap_or(usize::MAX)
        .saturating_mul(STACK_PER_LEVEL)
        .max(DEFAULT_WASM_STACK);
    let mut config = wasmtime::Config::new();
    config
        .max_wasm_stack(stack)
        .async_stack_size(stack.max(was.get_async_stack_size()));
    wasmtime::Engine::new(&config)
        .map_err(|err| format!("wasmtime cannot run {levels} nested levels: {err}"))
}

fn engine_error(e: wasmtime::Error) -> Error {
    Error::engine(format!("{e:#}"))
}

fn func_type(engine: &wasmtime::Engine, params: &[RawTy], results: &[RawTy]) -> FuncType {
    FuncType::new(
        engine,
        params.iter().map(|t| ty(*t)),
        results.iter().map(|t| ty(*t)),
    )
}

fn to_w(r: Raw) -> WVal {
    match r {
        Raw::I32(x) => WVal::I32(x),
        Raw::I64(x) => WVal::I64(x),
        Raw::F32(x) => WVal::F32(x),
        Raw::F64(x) => WVal::F64(x),
    }
}

fn from_w(v: &WVal) -> Result<Raw, Error> {
    Ok(match v {
        WVal::I32(x) => Raw::I32(*x),
        WVal::I64(x) => Raw::I64(*x),
        WVal::F32(x) => Raw::F32(*x),
        WVal::F64(x) => Raw::F64(*x),
        v => return Err(Error::engine(format!("unsupported value {v:?}"))),
    })
}

fn fits(r: Raw, t: RawTy) -> bool {
    matches!(
        (r, t),
        (Raw::I32(_), RawTy::I32)
            | (Raw::I64(_), RawTy::I64)
            | (Raw::F32(_), RawTy::F32)
            | (Raw::F64(_), RawTy::F64)
    )
}

fn to_raw(r: Raw) -> ValRaw {
    match r {
        Raw::I32(v) => ValRaw::i32(v),
        Raw::I64(v) => ValRaw::i64(v),
        Raw::F32(v) => ValRaw::f32(v),
        Raw::F64(v) => ValRaw::f64(v),
    }
}

fn from_raw(v: ValRaw, t: RawTy) -> Raw {
    match t {
        RawTy::I32 => Raw::I32(v.get_i32()),
        RawTy::I64 => Raw::I64(v.get_i64()),
        RawTy::F32 => Raw::F32(v.get_f32()),
        RawTy::F64 => Raw::F64(v.get_f64()),
    }
}

#[expect(
    unsafe_code,
    reason = "the checked call path looks up each export's type on every call"
)]
fn fast_call<T: 'static>(
    mut cx: impl AsContextMut<Data = State<T>>,
    func: Func,
    f: usize,
    args: &[Raw],
    out: &mut [Raw],
) -> Option<Result<(), wasmtime::Error>> {
    let shape = Arc::clone(&cx.as_context().data().shape);
    let info = shape.funcs.get(f)?;
    let n = info.params.len().max(info.results.len());
    if n > BUF
        || args.len() != info.params.len()
        || out.len() != info.results.len()
        || !args.iter().zip(&info.params).all(|(a, t)| fits(*a, *t))
    {
        return None;
    }
    let mut buf = [ValRaw::i32(0); BUF];
    for (d, r) in buf.iter_mut().zip(args) {
        *d = to_raw(*r);
    }
    // SAFETY: `func` is an export of the instance in this store, and
    // `shape.funcs[f]` holds its type as read from the same module, so every
    // parameter written above has the type the function declares, `buf[..n]`
    // has room for all parameters and all results, and no value is a
    // reference.
    let done = unsafe { func.call_unchecked(&mut cx, &raw mut buf[..n]) };
    if let Err(e) = done {
        return Some(Err(e));
    }
    for ((d, t), v) in out.iter_mut().zip(&info.results).zip(buf) {
        *d = from_raw(v, *t);
    }
    Some(Ok(()))
}

fn convert<T: 'static>(g: &mut dyn Guest<T>, e: wasmtime::Error) -> Error {
    let e = match e.downcast::<Fail>() {
        Ok(Fail(e)) => return e,
        Err(e) => e,
    };
    if let Some(&code) = e.downcast_ref::<wasmtime::Trap>() {
        return trapped(g, code == wasmtime::Trap::StackOverflow, format!("{e:#}"));
    }
    Error::engine(format!("{e:#}"))
}
