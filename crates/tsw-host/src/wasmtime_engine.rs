use std::fmt;
use std::sync::Arc;

use wasmtime::{
    AsContextMut, Caller, Extern, Func, FuncType, Instance, Memory, Module, Store, TypedFunc,
    Val as WVal, ValRaw, ValType,
};

use crate::abi::Memory as GuestMemory;
use crate::engine::{
    Global, Guest, Handles as AnyHandles, Import, Raw, RawTy, Shape, State, guarded, trapped,
};
use crate::error::Error;

const BUF: usize = 20;

type Realloc = TypedFunc<(i32, i32, i32, i32), i32>;

pub(crate) struct Handles {
    funcs: Vec<Func>,
    reset: Option<TypedFunc<(), ()>>,
    realloc: Option<Realloc>,
    memory: Option<Memory>,
    globals: Vec<Option<wasmtime::Global>>,
}

#[derive(Debug)]
struct Fail(Error);

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Fail {}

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

fn ty(t: RawTy) -> ValType {
    match t {
        RawTy::I32 => ValType::I32,
        RawTy::I64 => ValType::I64,
        RawTy::F32 => ValType::F32,
        RawTy::F64 => ValType::F64,
    }
}

#[cfg_attr(
    not(feature = "wasmi"),
    expect(clippy::unnecessary_wraps, reason = "the other engine is compiled out")
)]
fn handles<T>(s: &State<T>) -> Result<&Handles, Error> {
    match &s.handles {
        AnyHandles::Wasmtime(h) => Ok(h),
        #[cfg(feature = "wasmi")]
        AnyHandles::Wasmi(_) => Err(Error::engine("a wasmtime call on a wasmi program")),
    }
}

macro_rules! guest {
    ($t:ty) => {
        impl<T: 'static> GuestMemory for $t {
            fn memory(&mut self) -> &mut [u8] {
                match handles(self.data()).ok().and_then(|h| h.memory) {
                    Some(m) => m.data_mut(self),
                    None => &mut [],
                }
            }

            fn realloc(&mut self, align: i32, size: i32) -> Result<i32, Error> {
                let f = handles(self.data())?
                    .realloc
                    .clone()
                    .ok_or_else(|| Error::Link("the program exports no `cabi_realloc`".into()))?;
                f.call(&mut *self, (0, 0, align, size))
                    .map_err(|e| convert(self, e))
            }

            fn program(&mut self) -> Option<u64> {
                Some(self.data().shape.id)
            }
        }

        impl<T: 'static> Guest<T> for $t {
            fn state(&mut self) -> &mut State<T> {
                self.data_mut()
            }

            fn global(&mut self, g: Global) -> Result<i32, Error> {
                let h = handles(self.data())?;
                let gl = h
                    .globals
                    .get(g as usize)
                    .copied()
                    .flatten()
                    .ok_or_else(|| Error::Link(format!("the program exports no `{}`", g.name())))?;
                match gl.get(&mut *self) {
                    WVal::I32(x) => Ok(x),
                    v => Err(Error::Link(format!("`{}` is {v:?}, not i32", g.name()))),
                }
            }

            fn global_i64(&mut self, g: Global) -> Result<i64, Error> {
                let h = handles(self.data())?;
                let gl = h
                    .globals
                    .get(g as usize)
                    .copied()
                    .flatten()
                    .ok_or_else(|| Error::Link(format!("the program exports no `{}`", g.name())))?;
                match gl.get(&mut *self) {
                    WVal::I64(x) => Ok(x),
                    v => Err(Error::Link(format!("`{}` is {v:?}, not i64", g.name()))),
                }
            }

            fn set_global_i64(&mut self, g: Global, v: i64) -> Result<(), Error> {
                let h = handles(self.data())?;
                let gl = h
                    .globals
                    .get(g as usize)
                    .copied()
                    .flatten()
                    .ok_or_else(|| Error::Link(format!("the program exports no `{}`", g.name())))?;
                gl.set(&mut *self, WVal::I64(v)).map_err(Error::engine)
            }

            fn reset(&mut self) -> Result<(), Error> {
                let f = handles(self.data())?
                    .reset
                    .clone()
                    .ok_or_else(|| Error::Link("the program exports no `__reset`".into()))?;
                f.call(&mut *self, ()).map_err(|e| convert(self, e))
            }

            fn call_raw(&mut self, f: usize, args: &[Raw], out: &mut [Raw]) -> Result<(), Error> {
                let func = handles(self.data())?
                    .funcs
                    .get(f)
                    .copied()
                    .ok_or_else(|| Error::engine("no such export"))?;
                if let Some(fast) = fast_call(&mut *self, func, f, args, out) {
                    return fast.map_err(|e| convert(self, e));
                }
                if args.len() > BUF || out.len() > BUF {
                    let a: Vec<WVal> = args.iter().map(|r| to_w(*r)).collect();
                    let mut o: Vec<WVal> = out.iter().map(|r| to_w(*r)).collect();
                    if let Err(e) = func.call(&mut *self, &a, &mut o) {
                        return Err(convert(self, e));
                    }
                    for (d, v) in out.iter_mut().zip(&o) {
                        *d = from_w(v)?;
                    }
                    return Ok(());
                }
                let mut a: [WVal; BUF] = std::array::from_fn(|_| WVal::I32(0));
                let mut o: [WVal; BUF] = std::array::from_fn(|_| WVal::I32(0));
                for (d, r) in a.iter_mut().zip(args) {
                    *d = to_w(*r);
                }
                for (d, r) in o.iter_mut().zip(out.iter()) {
                    *d = to_w(*r);
                }
                if let Err(e) = func.call(&mut *self, &a[..args.len()], &mut o[..out.len()]) {
                    return Err(convert(self, e));
                }
                for (d, v) in out.iter_mut().zip(&o) {
                    *d = from_w(v)?;
                }
                Ok(())
            }
        }
    };
}

guest!(Caller<'_, State<T>>);
guest!(Store<State<T>>);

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
    if e.downcast_ref::<wasmtime::Trap>().is_some() {
        return trapped(g, format!("{e:#}"));
    }
    Error::engine(format!("{e:#}"))
}

pub(crate) fn instantiate<T: 'static>(
    engine: &wasmtime::Engine,
    wasm: &[u8],
    shape: Arc<Shape>,
    imports: Vec<Import<T>>,
    data: T,
    max_memory: Option<usize>,
) -> Result<Store<State<T>>, Error> {
    let module = Module::new(engine, wasm).map_err(|e| Error::engine(format!("{e:#}")))?;
    let handles = Handles {
        funcs: Vec::new(),
        reset: None,
        realloc: None,
        memory: None,
        globals: Vec::new(),
    };
    let mut store = Store::new(
        engine,
        State::new(
            data,
            Arc::clone(&shape),
            AnyHandles::Wasmtime(handles),
            max_memory,
        ),
    );
    store.limiter(|s| &mut s.wasmtime_limits);
    let mut externs = Vec::new();
    for imp in imports {
        let fty = FuncType::new(
            engine,
            imp.params.iter().map(|t| ty(*t)),
            imp.results.iter().map(|t| ty(*t)),
        );
        let f = imp.f;
        let zeros = imp.results.clone();
        let func = Func::new(
            &mut store,
            fty,
            move |mut c: Caller<'_, State<T>>, params: &[WVal], results: &mut [WVal]| {
                let mut a = [Raw::I32(0); BUF];
                let mut o = [Raw::I32(0); BUF];
                if params.len() > BUF || zeros.len() > BUF {
                    return Err(wasmtime::Error::new(Fail(Error::engine(
                        "a host function with over 20 flat values",
                    ))));
                }
                for (d, v) in a.iter_mut().zip(params) {
                    *d = from_w(v).map_err(|e| wasmtime::Error::new(Fail(e)))?;
                }
                for (d, t) in o.iter_mut().zip(zeros.iter()) {
                    *d = t.zero();
                }
                let out = &mut o[..zeros.len()];
                guarded(&f, &mut c, &a[..params.len()], out)
                    .map_err(|e| wasmtime::Error::new(Fail(e)))?;
                for (d, v) in results.iter_mut().zip(out.iter()) {
                    *d = to_w(*v);
                }
                Ok(())
            },
        );
        externs.push(Extern::Func(func));
    }
    let inst = Instance::new(&mut store, &module, &externs)
        .map_err(|e| Error::engine(format!("{e:#}")))?;
    let funcs = shape
        .funcs
        .iter()
        .map(|f| {
            inst.get_func(&mut store, &f.name)
                .ok_or_else(|| Error::Link(format!("no export `{}`", f.name)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let memory = inst.get_memory(&mut store, "memory");
    let globals = Global::ALL
        .iter()
        .map(|g| inst.get_global(&mut store, g.name()))
        .collect();
    let reset = funcs
        .get(shape.reset)
        .map(|f| f.typed::<(), ()>(&mut store))
        .transpose()
        .map_err(|e| Error::Link(format!("`__reset`: {e}")))?;
    let realloc = shape
        .realloc()
        .ok()
        .and_then(|i| funcs.get(i))
        .map(|f| f.typed::<(i32, i32, i32, i32), i32>(&mut store))
        .transpose()
        .map_err(|e| Error::Link(format!("`cabi_realloc`: {e}")))?;
    store.data_mut().handles = AnyHandles::Wasmtime(Handles {
        funcs,
        reset,
        realloc,
        memory,
        globals,
    });
    Ok(store)
}
