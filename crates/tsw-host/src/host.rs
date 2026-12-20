use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use tsw::{Interface, TrapSite, Wit, WorldExport, WorldFunc, WorldParam};

use crate::abi;
use crate::abi::{Params, ParamsOut, Reader, Writer};
use crate::engine::{
    Block, Engine, FuncInfo, Global, Guest, Import, Limits, Raw, RawFn, RawTy, Shape, stopped,
};
use crate::error::{Error, Stop};
use crate::program::{Program, Store};
use crate::scope::{self, Lent, Scope, Slot};
use crate::val::{Args, FuncRef, Ret, Val, Value, arity, fit_all, subst, type_args, type_param};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(pub(crate) u64);

pub enum Answer<R> {
    Now(R),
    Later(Ticket),
}

pub(crate) enum Reply {
    Given,
    Later(Ticket),
}

pub(crate) struct Site {
    params: Vec<Wit>,
    result: Option<Wit>,
    spilled: bool,
    funcs: Vec<Option<Arc<str>>>,
    name: String,
    is_async: bool,
    targs: Vec<String>,
}

type ErasedFn<T> =
    Arc<dyn Fn(&mut dyn Guest<T>, &Site, &[Raw], &mut [Raw]) -> Result<Reply, Error> + Send + Sync>;

pub struct HostFn<T> {
    f: ErasedFn<T>,
    params: Vec<Wit>,
    pub(crate) sig: Vec<WorldParam>,
    pub(crate) named: Vec<(String, Wit)>,
    pub(crate) result: Option<Wit>,
    pub(crate) is_async: bool,
}

impl<T> Clone for HostFn<T> {
    fn clone(&self) -> Self {
        HostFn {
            f: Arc::clone(&self.f),
            params: self.params.clone(),
            sig: self.sig.clone(),
            named: self.named.clone(),
            result: self.result.clone(),
            is_async: self.is_async,
        }
    }
}

fn named_of<A: Args, R: Ret>() -> Vec<(String, Wit)> {
    let mut out = Vec::new();
    A::named(&mut out);
    R::named(&mut out);
    out
}

pub trait IntoFunc<T, A, R>: Send + Sync + 'static {
    fn into_host_fn(self) -> HostFn<T>;
}

pub trait IntoAsyncFunc<T, A, R>: Send + Sync + 'static {
    fn into_host_fn(self) -> HostFn<T>;
}

macro_rules! into_func {
    ($($v:ident: $t:ident),*) => {
        impl<T, F, R, $($t: Value + 'static),*> IntoFunc<T, ($($t,)*), R> for F
        where
            F: Fn(&mut Cx<'_, T>, $($t),*) -> Result<R, Error> + Send + Sync + 'static,
            R: Ret + 'static,
        {
            fn into_host_fn(self) -> HostFn<T> {
                HostFn {
                    f: Arc::new(move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], results: &mut [Raw]| {
                        let ($($v,)*) = lift_args::<T, ($($t,)*)>(g, site, args)?;
                        let r = self(&mut Cx { g: &mut *g, targs: &site.targs }, $($v),*)?;
                        abi::give(g, site.result.as_ref(), &r, args, results)?;
                        Ok(Reply::Given)
                    }),
                    params: <($($t,)*) as Args>::wits(),
                    sig: <($($t,)*) as Args>::params(),
                    named: named_of::<($($t,)*), R>(),
                    result: R::wit(),
                    is_async: false,
                }
            }
        }

        impl<T, F, R, $($t: Value + 'static),*> IntoAsyncFunc<T, ($($t,)*), R> for F
        where
            F: Fn(&mut Cx<'_, T>, $($t),*) -> Result<Answer<R>, Error> + Send + Sync + 'static,
            R: Ret + 'static,
        {
            fn into_host_fn(self) -> HostFn<T> {
                HostFn {
                    f: Arc::new(move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], _: &mut [Raw]| {
                        let ($($v,)*) = lift_args::<T, ($($t,)*)>(g, site, args)?;
                        Ok(match self(&mut Cx { g: &mut *g, targs: &site.targs }, $($v),*)? {
                            Answer::Now(r) => {
                                let s = abi::stash(g, site.result.as_ref(), &r)?;
                                g.state().rt.answer = Some(s);
                                Reply::Given
                            }
                            Answer::Later(t) => Reply::Later(t),
                        })
                    }),
                    params: <($($t,)*) as Args>::wits(),
                    sig: <($($t,)*) as Args>::params(),
                    named: named_of::<($($t,)*), R>(),
                    result: R::wit(),
                    is_async: true,
                }
            }
        }
    };
}

fn named_in(params: &[WorldParam], result: Option<&Wit>) -> Vec<(String, Wit)> {
    fn walk(w: &Wit, out: &mut Vec<(String, Wit)>) {
        match w {
            Wit::Enum(n, _) => crate::val::name_type(out, n, w.clone()),
            Wit::Tagged(n, cs) => {
                crate::val::name_type(out, n, w.clone());
                cs.iter()
                    .flat_map(|(_, fs)| fs)
                    .for_each(|(_, t)| walk(t, out));
            }
            Wit::List(t) | Wit::Option(t) => walk(t, out),
            Wit::Record(fs) => fs.iter().for_each(|(_, t)| walk(t, out)),
            Wit::Variant(cs) => cs.iter().for_each(|t| walk(t, out)),
            _ => {}
        }
    }
    fn sig(ps: &[WorldParam], r: Option<&Wit>, out: &mut Vec<(String, Wit)>) {
        for p in ps {
            walk(&p.ty, out);
            if let Some(f) = &p.func {
                sig(&f.params, f.result.as_ref(), out);
            }
        }
        if let Some(r) = r {
            walk(r, out);
        }
    }
    let mut out = Vec::new();
    sig(params, result, &mut out);
    out
}

impl<T: 'static> HostFn<T> {
    pub(crate) fn of_vals<F>(params: Vec<WorldParam>, result: Option<Wit>, f: F) -> HostFn<T>
    where
        F: Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    {
        HostFn {
            f: Arc::new(
                move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], results: &mut [Raw]| {
                    let vals = lift_args::<T, Vec<Val>>(g, site, args)?;
                    let r = f(
                        &mut Cx {
                            g: &mut *g,
                            targs: &site.targs,
                        },
                        vals,
                    )?;
                    abi::give(g, site.result.as_ref(), &r, args, results)?;
                    Ok(Reply::Given)
                },
            ),
            params: params.iter().map(|p| p.ty.clone()).collect(),
            named: named_in(&params, result.as_ref()),
            sig: params,
            result,
            is_async: false,
        }
    }

    pub(crate) fn of_vals_async<F>(params: Vec<WorldParam>, result: Option<Wit>, f: F) -> HostFn<T>
    where
        F: Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
            + Send
            + Sync
            + 'static,
    {
        HostFn {
            f: Arc::new(
                move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], _: &mut [Raw]| {
                    let vals = lift_args::<T, Vec<Val>>(g, site, args)?;
                    let cx = &mut Cx {
                        g: &mut *g,
                        targs: &site.targs,
                    };
                    Ok(match f(cx, vals)? {
                        Answer::Now(r) => {
                            let s = abi::stash(g, site.result.as_ref(), &r)?;
                            g.state().rt.answer = Some(s);
                            Reply::Given
                        }
                        Answer::Later(t) => Reply::Later(t),
                    })
                },
            ),
            params: params.iter().map(|p| p.ty.clone()).collect(),
            named: named_in(&params, result.as_ref()),
            sig: params,
            result,
            is_async: true,
        }
    }
}

fn lift_args<T, A: Args>(g: &mut dyn Guest<T>, site: &Site, args: &[Raw]) -> Result<A, Error> {
    let mut p = Params::new(g, &site.params, site.spilled, &site.funcs, args)?;
    let a = A::lift(&mut p)?;
    p.finish()?;
    Ok(a)
}

into_func!();
into_func!(a: A);
into_func!(a: A, b: B);
into_func!(a: A, b: B, c: C);
into_func!(a: A, b: B, c: C, d: D);
into_func!(a: A, b: B, c: C, d: D, e: E);
into_func!(a: A, b: B, c: C, d: D, e: E, f: G);
into_func!(a: A, b: B, c: C, d: D, e: E, f: G, g: H);

pub trait Resource: Send + 'static {
    fn name() -> String;
}

pub struct Res<R> {
    pub(crate) h: u32,
    _r: PhantomData<fn() -> R>,
}

impl<R> Res<R> {
    pub fn handle(&self) -> u32 {
        self.h
    }
}

impl<R> From<u32> for Res<R> {
    fn from(h: u32) -> Self {
        Res { h, _r: PhantomData }
    }
}

impl<R> Clone for Res<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Res<R> {}

impl<R> PartialEq for Res<R> {
    fn eq(&self, o: &Self) -> bool {
        self.h == o.h
    }
}

impl<R> Eq for Res<R> {}

impl<R> std::fmt::Debug for Res<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Res({})", self.h)
    }
}

impl<R: Resource> Value for Res<R> {
    fn wit() -> Wit {
        Wit::Handle(R::name())
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        Ok(Res {
            h: r.handle(w)?,
            _r: PhantomData,
        })
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.handle(w, self.h)
    }
}

pub(crate) fn new_res<T, R: Resource>(
    g: &mut dyn Guest<T>,
    name: String,
    r: R,
) -> Result<Res<R>, Error> {
    let h = g.state().rt.resources.insert(name, Box::new(r))?;
    Ok(Res { h, _r: PhantomData })
}

pub(crate) fn res<'g, T, R: Resource>(
    g: &'g mut dyn Guest<T>,
    name: &str,
    r: Res<R>,
) -> Result<&'g mut R, Error> {
    g.state()
        .rt
        .resources
        .get_mut(r.h, name)?
        .downcast_mut::<R>()
        .ok_or_else(|| Error::ty(format!("handle {} holds another type", r.h)))
}

pub(crate) fn take_res<T, R: Resource>(g: &mut dyn Guest<T>, name: &str, r: Res<R>) -> Option<R> {
    let rs = &mut g.state().rt.resources;
    rs.get_mut(r.h, name).ok()?.downcast_mut::<R>()?;
    rs.remove(r.h, name).ok()?.downcast::<R>().ok().map(|b| *b)
}

pub(crate) fn freed<T>(g: &mut dyn Guest<T>, name: &str, h: u32) -> Error {
    stopped(
        g,
        Stop::Freed,
        format!("the program used {name} handle {h}, which was freed or never given to it"),
    )
}

pub struct GuestFn<A, R> {
    pub(crate) func: FuncRef,
    _f: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for GuestFn<A, R> {
    fn clone(&self) -> Self {
        GuestFn {
            func: self.func.clone(),
            _f: PhantomData,
        }
    }
}

impl<A, R> std::fmt::Debug for GuestFn<A, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GuestFn({}, {})", self.func.export, self.func.h)
    }
}

impl<A, R> From<FuncRef> for GuestFn<A, R> {
    fn from(func: FuncRef) -> Self {
        GuestFn {
            func,
            _f: PhantomData,
        }
    }
}

impl<A: Args, R: Ret> Value for GuestFn<A, R> {
    fn wit() -> Wit {
        Wit::Func
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        A::named(out);
        R::named(out);
    }

    fn callback() -> Option<WorldFunc> {
        if A::AT_RUN_TIME || R::AT_RUN_TIME {
            return None;
        }
        Some(WorldFunc {
            name: String::new(),
            type_params: vec![],
            params: A::params(),
            result: R::wit(),
            is_async: false,
        })
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        Ok(GuestFn {
            func: r.func(w)?,
            _f: PhantomData,
        })
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.func(w, &self.func)
    }
}

pub struct Kept<A, R> {
    pub(crate) block: Arc<Block>,
    pub(crate) func: FuncRef,
    _f: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for Kept<A, R> {
    fn clone(&self) -> Self {
        Kept {
            block: Arc::clone(&self.block),
            func: self.func.clone(),
            _f: PhantomData,
        }
    }
}

impl<A, R> Kept<A, R> {
    pub fn holds(&self) -> &[u32] {
        self.block.held_res()
    }
}

impl<A, R> std::fmt::Debug for Kept<A, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kept({}, {})", self.func.export, self.func.h)
    }
}

pub(crate) fn check_fn<A: Args, R: Ret>(
    shape: &Shape,
    export: &str,
    is_async: bool,
) -> Result<(), Error> {
    let item = shape.export(export)?;
    let done = format!("{export}$result");
    let got_async = shape.iface.export(&done).is_some();
    if got_async != is_async {
        return Err(Error::ty(format!(
            "`{export}` is {}async",
            if got_async { "" } else { "not " }
        )));
    }
    let result = if is_async {
        shape.export(&done)?.result.as_ref()
    } else {
        item.result.as_ref()
    };
    let params = if A::AT_RUN_TIME {
        item.params.clone()
    } else {
        A::wits()
    };
    let ret = if R::AT_RUN_TIME {
        result.cloned()
    } else {
        R::wit()
    };
    if !fit_all(&params, ret.as_ref(), &item.params, result, &[]) {
        return Err(Error::ty(format!(
            "`{export}` takes {:?} and gives {result:?}, not {params:?} and {ret:?}",
            item.params,
        )));
    }
    Ok(())
}

pub(crate) fn lower_args<A: Args>(
    g: &mut dyn abi::Memory,
    params: &[Wit],
    args: &A,
    out: &mut Vec<Raw>,
) -> Result<(), Error> {
    args.fits(params)?;
    let mut p = ParamsOut::new(g, params, out)?;
    args.lower(&mut p)?;
    p.finish()
}

pub const DEFAULT_NESTED: u32 = 16;

pub struct Cx<'a, T> {
    pub(crate) g: &'a mut dyn Guest<T>,
    pub(crate) targs: &'a [String],
}

fn no_scope<S>() -> Error {
    Error::host(format!(
        "this host function needs a `{}` scope, and the call has none",
        std::any::type_name::<S>()
    ))
}

impl<T> Slot for Cx<'_, T> {
    fn slot(&mut self) -> &mut Option<Lent> {
        &mut self.g.state().rt.lent
    }
}

impl<T> Cx<'_, T> {
    pub fn data(&mut self) -> &T {
        &self.g.state().data
    }

    pub fn data_mut(&mut self) -> &mut T {
        &mut self.g.state().data
    }

    pub fn call<A: Args, R: Ret>(&mut self, f: &GuestFn<A, R>, args: A) -> Result<R, Error> {
        let shape = Arc::clone(&self.g.state().shape);
        shape.own(f.func.prog, "this function")?;
        self.this_call(&f.func)?;
        let name = &*f.func.export;
        check_fn::<A, R>(&shape, name, false)?;
        let item = shape.export(name)?;
        let fns = self.g.global(Global::Fns)?;
        let mut raw = vec![Raw::I32(fns), Raw::I32(f.func.h)];
        lower_args(self.g, &item.params, &args, &mut raw)?;
        let func = shape.func(name)?;
        let out = self.enter(func, &raw)?;
        abi::take::<R>(self.g, item.result.as_ref(), &out)
    }

    pub fn run<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, args: A) -> Result<R, Error> {
        let shape = Arc::clone(&self.g.state().shape);
        shape.own(k.func.prog, "this kept function")?;
        let name = &*k.func.export;
        check_fn::<A, R>(&shape, name, false)?;
        let ptr = k
            .block
            .get()
            .ok_or_else(|| Error::ty("the call that kept this function did not finish"))?;
        let item = shape.export(name)?;
        let mut raw = vec![Raw::I32(ptr.cast_signed()), Raw::I32(k.func.h)];
        lower_args(self.g, &item.params, &args, &mut raw)?;
        let func = shape.func(name)?;
        let out = self.enter(func, &raw)?;
        abi::take::<R>(self.g, item.result.as_ref(), &out)
    }

    pub fn scope<S: 'static>(&mut self) -> Result<&mut S, Error> {
        scope::owned::<_, S>(self).ok_or_else(|| no_scope::<S>())
    }

    pub fn lent<S: Scope, R>(
        &mut self,
        f: impl FnOnce(&mut S::Cx<'_>, &mut Self) -> R,
    ) -> Result<R, Error> {
        scope::lent::<_, S, _>(self, f).ok_or_else(|| no_scope::<S>())
    }

    pub fn lend<S: Scope, X>(&mut self, v: &mut S::Cx<'_>, body: impl FnOnce(&mut Self) -> X) -> X {
        scope::lend::<_, S, _>(self, v, body)
    }

    fn enter(&mut self, func: usize, raw: &[Raw]) -> Result<Vec<Raw>, Error> {
        let max = self.g.state().rt.max_nested;
        if self.g.state().rt.nested >= max {
            return Err(stopped(
                self.g,
                Stop::Nested,
                format!("the host called back into the program more than {max} levels deep"),
            ));
        }
        self.g.state().rt.nested += 1;
        let out = self.g.invoke(func, raw);
        self.g.state().rt.nested -= 1;
        out
    }

    pub fn keep<A, R>(&mut self, f: &GuestFn<A, R>) -> Result<Kept<A, R>, Error> {
        self.this_call(&f.func)?;
        let rt = &mut self.g.state().rt;
        let block = Arc::clone(rt.current.get_or_insert_with(|| Arc::new(Block::pending())));
        Ok(Kept {
            block,
            func: f.func.clone(),
            _f: PhantomData,
        })
    }

    fn this_call(&mut self, f: &FuncRef) -> Result<(), Error> {
        if f.call_gen == self.g.state().rt.call_gen {
            return Ok(());
        }
        Err(Error::ty(
            "this function belonged to an earlier call: keep it with `cx.keep` while that call runs",
        ))
    }

    pub fn defer(&mut self) -> Ticket {
        let rt = &mut self.g.state().rt;
        rt.next_ticket += 1;
        Ticket(rt.next_ticket)
    }

    pub fn type_args(&self) -> &[String] {
        self.targs
    }

    pub fn res_name<R: Resource>(&self) -> String {
        subst(&R::name(), self.targs)
    }

    pub fn new_res<R: Resource>(&mut self, r: R) -> Result<Res<R>, Error> {
        let name = self.res_name::<R>();
        new_res(self.g, name, r)
    }

    pub fn res<R: Resource>(&mut self, r: Res<R>) -> Result<&mut R, Error> {
        let name = self.res_name::<R>();
        if !self.g.state().rt.resources.is_live(r.h) {
            return Err(freed(self.g, &name, r.h));
        }
        res(self.g, &name, r)
    }

    pub fn take_res<R: Resource>(&mut self, r: Res<R>) -> Option<R> {
        let name = self.res_name::<R>();
        take_res(self.g, &name, r)
    }

    pub fn drop_res<R: Resource>(&mut self, r: Res<R>) -> bool {
        self.take_res(r).is_some()
    }
}

enum EngineImpl {
    #[cfg(feature = "wasmi")]
    Wasmi(wasmi::Engine),
    #[cfg(feature = "wasmtime")]
    Wasmtime(wasmtime::Engine),
}

pub struct Host<T> {
    engine: EngineImpl,
    pub(crate) fns: HashMap<String, HostFn<T>>,
    pub(crate) resources: Vec<String>,
    pub(crate) exports: Vec<WorldExport>,
    pub(crate) types: Vec<(String, Wit)>,
    pub(crate) last: Option<String>,
    pub(crate) misnamed: Vec<String>,
    limits: Limits,
    unbuilt: Option<String>,
}

const HOST_MODULE: &str = "host";

fn interface_name(module: &str, name: &str) -> String {
    if module == HOST_MODULE {
        return name.to_owned();
    }
    match name.strip_prefix("[result]") {
        Some(rest) => format!("[result]{module}.{rest}"),
        None => format!("{module}.{name}"),
    }
}

impl<T: 'static> Host<T> {
    pub fn new(engine: Engine) -> Host<T> {
        let engine = match engine {
            #[cfg(feature = "wasmi")]
            Engine::Wasmi => EngineImpl::Wasmi(wasmi::Engine::default()),
            #[cfg(feature = "wasmtime")]
            Engine::Wasmtime => EngineImpl::Wasmtime(wasmtime::Engine::default()),
        };
        Host {
            engine,
            fns: HashMap::new(),
            resources: Vec::new(),
            exports: Vec::new(),
            types: Vec::new(),
            last: None,
            misnamed: Vec::new(),
            limits: Limits {
                memory: None,
                nested: DEFAULT_NESTED,
            },
            unbuilt: None,
        }
    }

    pub fn max_memory(&mut self, bytes: usize) -> &mut Self {
        self.limits.memory = Some(bytes);
        self
    }

    pub fn max_nested(&mut self, levels: u32) -> &mut Self {
        self.limits.nested = levels;
        match &mut self.engine {
            #[cfg(feature = "wasmi")]
            EngineImpl::Wasmi(_) => {}
            #[cfg(feature = "wasmtime")]
            EngineImpl::Wasmtime(e) => match crate::wasmtime_engine::engine_for(levels, e) {
                Ok(built) => {
                    *e = built;
                    self.unbuilt = None;
                }
                Err(m) => self.unbuilt = Some(m),
            },
        }
        self
    }

    pub fn func<A, R>(&mut self, name: &str, f: impl IntoFunc<T, A, R>) -> &mut Self {
        self.add(name.to_owned(), f.into_host_fn());
        self
    }

    pub fn func_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        self.add(name.to_owned(), f.into_host_fn());
        self
    }

    pub fn func_dyn(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add(name.to_owned(), HostFn::of_vals(params, result, f));
        self
    }

    pub fn func_dyn_async(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        self.add(name.to_owned(), HostFn::of_vals_async(params, result, f));
        self
    }

    pub(crate) fn add(&mut self, name: String, f: HostFn<T>) {
        self.fns.insert(name.clone(), f);
        self.last = Some(name);
    }

    #[cfg(feature = "compile")]
    pub fn instantiate(&self, out: &tsw::Output, data: T) -> Result<Program<T>, Error> {
        self.instantiate_wasm(&out.wasm, data)
    }

    pub fn instantiate_wasm(&self, wasm: &[u8], data: T) -> Result<Program<T>, Error> {
        let got = tsw::abi_version(wasm);
        if got != Some(tsw::ABI_VERSION) {
            return Err(Error::Abi {
                want: tsw::ABI_VERSION,
                got,
            });
        }
        let iface = tsw::read_interface(wasm).ok_or_else(|| {
            Error::Link(format!(
                "the wasm has no `tsw.interface` section in format {}",
                tsw::INTERFACE_FORMAT
            ))
        })?;
        let (shape, wanted) = read_module(wasm, &iface, &tsw::trap_sites(wasm))?;
        check_sigs(&shape, &wanted)?;
        let shape = Arc::new(shape);
        let imports = self.link(&shape, wanted)?;
        if let Some(m) = &self.unbuilt {
            return Err(Error::engine(m));
        }
        let store = match &self.engine {
            #[cfg(feature = "wasmi")]
            EngineImpl::Wasmi(e) => Store::Wasmi(Box::new(crate::wasmi_engine::instantiate(
                e,
                wasm,
                shape,
                imports,
                data,
                self.limits,
            )?)),
            #[cfg(feature = "wasmtime")]
            EngineImpl::Wasmtime(e) => Store::Wasmtime(Box::new(
                crate::wasmtime_engine::instantiate(e, wasm, shape, imports, data, self.limits)?,
            )),
        };
        Ok(Program::new(store))
    }

    fn link(&self, shape: &Arc<Shape>, wanted: Vec<Wanted>) -> Result<Vec<Import<T>>, Error> {
        let mut out = Vec::new();
        let mut missing = Vec::new();
        for w in wanted {
            let name = interface_name(&w.module, &w.name);
            let f = match self.fns.get(&name) {
                Some(hf) => adapter(
                    shape,
                    &name,
                    hf.clone(),
                    instance(&name).map_or_default(|(_, a)| a),
                )?,
                None => match builtin::<T>(shape, &name)? {
                    Some(f) => f,
                    None => match self.generic(&name) {
                        Some((hf, targs)) => adapter(shape, &name, hf.clone(), targs)?,
                        None => {
                            missing.push(format!("`{name}`"));
                            continue;
                        }
                    },
                },
            };
            out.push(Import {
                params: w.params,
                results: w.results,
                f,
            });
        }
        if !missing.is_empty() {
            return Err(Error::Link(format!(
                "the host gives no {}",
                missing.join(", ")
            )));
        }
        Ok(out)
    }
}

impl<T> Host<T> {
    fn generic(&self, name: &str) -> Option<(&HostFn<T>, Vec<String>)> {
        let (key, targs) = instance(name)?;
        let hf = self.fns.get(&key)?;
        let mut ws: Vec<&Wit> = hf.params.iter().collect();
        ws.extend(hf.result.as_ref());
        (arity(&ws) == targs.len()).then_some((hf, targs))
    }
}

fn instance(name: &str) -> Option<(String, Vec<String>)> {
    match name.strip_prefix("[method]") {
        Some(rest) => {
            let (res, m) = rest.rsplit_once('.')?;
            let (base, targs) = type_args(res)?;
            Some((
                format!("[method]{base}<{}>.{m}", params_of(targs.len())),
                targs,
            ))
        }
        None => {
            let (base, targs) = type_args(name)?;
            Some((base.to_owned(), targs))
        }
    }
}

fn params_of(n: usize) -> String {
    (0..n).map(type_param).collect::<Vec<_>>().join(", ")
}

struct Wanted {
    module: String,
    name: String,
    params: Vec<RawTy>,
    results: Vec<RawTy>,
}

fn raw_ty(t: wasmparser::ValType) -> Result<RawTy, Error> {
    Ok(match t {
        wasmparser::ValType::I32 => RawTy::I32,
        wasmparser::ValType::I64 => RawTy::I64,
        wasmparser::ValType::F32 => RawTy::F32,
        wasmparser::ValType::F64 => RawTy::F64,
        t => return Err(Error::Link(format!("unsupported value type {t:?}"))),
    })
}

fn sig(t: &wasmparser::FuncType) -> Result<(Vec<RawTy>, Vec<RawTy>), Error> {
    let p = t
        .params()
        .iter()
        .map(|t| raw_ty(*t))
        .collect::<Result<_, _>>()?;
    let r = t
        .results()
        .iter()
        .map(|t| raw_ty(*t))
        .collect::<Result<_, _>>()?;
    Ok((p, r))
}

fn read_module(
    wasm: &[u8],
    iface: &Interface,
    sites: &[TrapSite],
) -> Result<(Shape, Vec<Wanted>), Error> {
    use wasmparser::{ExternalKind, Parser, Payload, TypeRef};
    let bad = |e: wasmparser::BinaryReaderError| Error::Link(e.to_string());
    let mut types = Vec::new();
    let mut func_types: Vec<u32> = Vec::new();
    let mut wanted = Vec::new();
    let mut exports = Vec::new();
    for p in Parser::new(0).parse_all(wasm) {
        match p.map_err(bad)? {
            Payload::TypeSection(r) => {
                for t in r.into_iter_err_on_gc_types() {
                    types.push(t.map_err(bad)?);
                }
            }
            Payload::ImportSection(r) => {
                for imp in r.into_imports() {
                    let imp = imp.map_err(bad)?;
                    let TypeRef::Func(ti) = imp.ty else {
                        return Err(Error::Link(format!(
                            "import `{}` is not a function",
                            imp.name
                        )));
                    };
                    let t = types
                        .get(ti as usize)
                        .ok_or_else(|| Error::Link("bad import type".into()))?;
                    let (params, results) = sig(t)?;
                    func_types.push(ti);
                    wanted.push(Wanted {
                        module: imp.module.to_owned(),
                        name: imp.name.to_owned(),
                        params,
                        results,
                    });
                }
            }
            Payload::FunctionSection(r) => {
                for t in r {
                    func_types.push(t.map_err(bad)?);
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e.map_err(bad)?;
                    if e.kind == ExternalKind::Func {
                        exports.push((e.name.to_owned(), e.index));
                    }
                }
            }
            _ => {}
        }
    }
    let mut funcs = Vec::new();
    let mut by_name = HashMap::new();
    for (name, idx) in exports {
        let t = func_types
            .get(idx as usize)
            .and_then(|ti| types.get(*ti as usize))
            .ok_or_else(|| Error::Link(format!("bad type for export `{name}`")))?;
        let (params, results) = sig(t)?;
        by_name.insert(name.clone(), funcs.len());
        funcs.push(FuncInfo {
            name,
            params,
            results,
        });
    }
    let mut fn_params: HashMap<String, Vec<Option<Arc<str>>>> = HashMap::new();
    for fp in &iface.fn_params {
        let v = fn_params.entry(fp.import.clone()).or_default();
        if v.len() <= fp.index {
            v.resize(fp.index + 1, None);
        }
        v[fp.index] = Some(Arc::from(fp.export.as_str()));
    }
    let reset = by_name
        .get("__reset")
        .copied()
        .ok_or_else(|| Error::Link("the program exports no `__reset`".into()))?;
    Ok((
        Shape {
            id: crate::engine::program_id(),
            iface: iface.clone(),
            sites: sites.to_vec(),
            funcs,
            by_name,
            fn_params,
            reset,
        },
        wanted,
    ))
}

fn lowered(params: &[Wit]) -> Vec<RawTy> {
    if abi::spills(params) {
        return vec![RawTy::I32];
    }
    let mut out = Vec::new();
    for p in params {
        abi::flat(p, &mut out);
    }
    out
}

fn returned(result: Option<&Wit>) -> (Vec<RawTy>, Vec<RawTy>) {
    let mut out = Vec::new();
    match result {
        Some(w) if abi::flat_len(w) > 1 => (vec![RawTy::I32], out),
        Some(w) => {
            abi::flat(w, &mut out);
            (vec![], out)
        }
        None => (vec![], out),
    }
}

fn import_sig(iface: &Interface, name: &str) -> Option<(Vec<RawTy>, Vec<RawTy>)> {
    if name == "__keep" || name.starts_with("[resource-drop]") {
        return None;
    }
    let item = iface.import(name)?;
    let (ptr, results) = returned(item.result.as_ref());
    if name.starts_with("[result]") {
        return Some((ptr, results));
    }
    let mut params = lowered(&item.params);
    if iface.import(&format!("[result]{name}")).is_some() {
        return Some((params, vec![RawTy::I32]));
    }
    params.extend(ptr);
    Some((params, results))
}

fn export_sig(iface: &Interface, name: &str) -> Option<(Vec<RawTy>, Vec<RawTy>)> {
    let item = iface.export(name)?;
    let results = |w: Option<&Wit>| match w {
        Some(w) if abi::flat_len(w) > 1 => vec![RawTy::I32],
        w => returned(w).1,
    };
    if let Some(base) = name.strip_suffix("$result")
        && iface.export(base).is_some()
    {
        return Some((vec![RawTy::I32], results(item.result.as_ref())));
    }
    let mut params = Vec::new();
    if iface.fn_params.iter().any(|f| f.export == name) {
        params.extend([RawTy::I32, RawTy::I32]);
    }
    params.extend(lowered(&item.params));
    if iface.export(&format!("{name}$result")).is_some() {
        return Some((params, vec![RawTy::I32]));
    }
    Some((params, results(item.result.as_ref())))
}

fn check_sigs(shape: &Shape, wanted: &[Wanted]) -> Result<(), Error> {
    let differs = |what: &str,
                   name: &str,
                   want: (Vec<RawTy>, Vec<RawTy>),
                   p: &[RawTy],
                   r: &[RawTy]| {
        Error::Link(format!(
            "the interface says {what} `{name}` takes {:?} and gives {:?}; the wasm takes {p:?} and gives {r:?}",
            want.0, want.1
        ))
    };
    for w in wanted {
        let name = interface_name(&w.module, &w.name);
        if let Some(want) = import_sig(&shape.iface, &name)
            && (want.0 != w.params || want.1 != w.results)
        {
            return Err(differs("import", &name, want, &w.params, &w.results));
        }
    }
    for item in &shape.iface.exports {
        let Some(want) = export_sig(&shape.iface, &item.name) else {
            continue;
        };
        let f = shape
            .funcs
            .get(shape.func(&item.name)?)
            .ok_or_else(|| Error::Link(format!("no export `{}`", item.name)))?;
        if want.0 != f.params || want.1 != f.results {
            return Err(differs("export", &item.name, want, &f.params, &f.results));
        }
    }
    Ok(())
}

fn adapter<T: 'static>(
    shape: &Shape,
    name: &str,
    hf: HostFn<T>,
    targs: Vec<String>,
) -> Result<RawFn<T>, Error> {
    let item = shape.import(name)?.clone();
    let done = shape.iface.import(&format!("[result]{name}"));
    if hf.is_async != done.is_some() {
        return Err(Error::Link(format!(
            "the program imports `{name}` as {}async, and the host gives it {}async",
            if done.is_some() { "" } else { "not " },
            if hf.is_async { "" } else { "not " },
        )));
    }
    let result = match done {
        Some(d) => d.result.as_ref(),
        None => item.result.as_ref(),
    };
    if !fit_all(&hf.params, hf.result.as_ref(), &item.params, result, &targs) {
        return Err(Error::Link(format!(
            "the program imports `{name}` taking {:?} and giving {result:?}; the host gives {:?} and {:?}",
            item.params, hf.params, hf.result
        )));
    }
    let site = Site {
        funcs: shape.fn_params.get(name).cloned().unwrap_or_default(),
        spilled: abi::spills(&item.params),
        result: result.cloned(),
        params: item.params,
        name: name.to_owned(),
        is_async: hf.is_async,
        targs,
    };
    let method =
        site.name.starts_with("[method]") && matches!(site.params.first(), Some(Wit::Handle(_)));
    Ok(Arc::new(
        move |g: &mut dyn Guest<T>, args: &[Raw], results: &mut [Raw]| match (
            (hf.f)(g, &site, args, results)?,
            site.is_async,
        ) {
            (Reply::Given, false) => Ok(()),
            (Reply::Given, true) => set_ready(results, 1),
            (Reply::Later(t), true) => {
                let this = if method {
                    let mut p = Params::new(g, &site.params, site.spilled, &site.funcs, args)?;
                    Some(p.next(handle_of)?)
                } else {
                    None
                };
                g.state().rt.waiting = Some((site.name.clone(), t.0, this));
                set_ready(results, 0)
            }
            (Reply::Later(_), false) => {
                Err(Error::ty("a function that is not async answered later"))
            }
        },
    ))
}

fn handle_of(r: &mut Reader<'_, '_>, w: &Wit) -> Result<u32, Error> {
    r.handle(w)
}

fn set_ready(results: &mut [Raw], v: i32) -> Result<(), Error> {
    let r = results
        .first_mut()
        .ok_or_else(|| Error::Link("an async import with no ready flag".into()))?;
    *r = Raw::I32(v);
    Ok(())
}

fn builtin<T: 'static>(shape: &Shape, name: &str) -> Result<Option<RawFn<T>>, Error> {
    if name == "__keep" {
        return Ok(Some(Arc::new(
            |g: &mut dyn Guest<T>, args: &[Raw], _: &mut [Raw]| {
                let h = abi::u32_of(args.first())?;
                if h != 0
                    && let Some(r) = &mut g.state().rt.reports
                {
                    r.push(h);
                }
                Ok(())
            },
        )));
    }
    if let Some(r) = name.strip_prefix("[resource-drop]") {
        let r = r.to_owned();
        return Ok(Some(Arc::new(
            move |g: &mut dyn Guest<T>, args: &[Raw], _: &mut [Raw]| {
                let h = abi::u32_of(args.first())?;
                if !g.state().rt.resources.is_live(h) {
                    return Err(freed(g, &r, h));
                }
                g.state().rt.resources.remove(h, &r).map(drop)
            },
        )));
    }
    if name.strip_prefix("[result]").is_some() {
        let item = shape.import(name)?.clone();
        return Ok(Some(Arc::new(
            move |g: &mut dyn Guest<T>, args: &[Raw], results: &mut [Raw]| match g
                .state()
                .rt
                .answer
                .take()
            {
                Some(s) => abi::unstash(g, s, args, results),
                None if item.result.is_none() => Ok(()),
                None => Err(Error::ty(format!("`{}` has no answer yet", item.name))),
            },
        )));
    }
    Ok(None)
}
