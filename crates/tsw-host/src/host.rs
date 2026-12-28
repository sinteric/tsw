use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use tsw::{Class, Field, FuncType, Interface, Kind, TrapSite, Tree, Wit, WorldExport, type_args};

use crate::abi;
use crate::abi::{Params, ParamsOut, Reader, Writer};
use crate::engine::{
    Block, Engine, FuncInfo, Global, Guest, HostCall, Import, Limits, Raw, RawFn, RawTy, Shape,
    Signature, stopped, unthrown,
};
use crate::error::{Error, Stop};
use crate::program::{Program, Store};
use crate::scope::{self, Lent, Scope, Slot};
use crate::val::{Args, FnAt, FuncRef, Ret, Val, Value, arity, fit_all, subst, type_param};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(pub(crate) u64);

#[derive(Clone, Debug)]
pub struct Waiting {
    pub(crate) ticket: Ticket,
    pub(crate) import: String,
    pub(crate) place: i64,
}

impl Waiting {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }

    pub fn import(&self) -> &str {
        &self.import
    }
}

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
    skip: usize,
    name: String,
    is_async: bool,
    targs: Vec<String>,
}

type ErasedFn<T> =
    Arc<dyn Fn(&mut dyn Guest<T>, &Site, &[Raw], &mut [Raw]) -> Result<Reply, Error> + Send + Sync>;

pub struct Registered<T> {
    f: ErasedFn<T>,
    params: Vec<Wit>,
    pub(crate) unknown: Vec<bool>,
    pub(crate) sig: Vec<Field>,
    pub(crate) named: Vec<(String, Wit)>,
    pub(crate) result: Option<Wit>,
    pub(crate) is_async: bool,
}

impl<T> Clone for Registered<T> {
    fn clone(&self) -> Self {
        Registered {
            f: Arc::clone(&self.f),
            params: self.params.clone(),
            unknown: self.unknown.clone(),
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
    fn into_registered(self) -> Registered<T>;
}

pub trait IntoAsyncFunc<T, A, R>: Send + Sync + 'static {
    fn into_registered(self) -> Registered<T>;
}

macro_rules! into_func {
    ($($v:ident: $t:ident),*) => {
        impl<T, F, R, $($t: Value + 'static),*> IntoFunc<T, ($($t,)*), R> for F
        where
            F: Fn(&mut Cx<'_, T>, $($t),*) -> Result<R, Error> + Send + Sync + 'static,
            R: Ret + 'static,
        {
            fn into_registered(self) -> Registered<T> {
                Registered {
                    f: Arc::new(move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], results: &mut [Raw]| {
                        let ($($v,)*) = lift_args::<T, ($($t,)*)>(g, site, args)?;
                        let r = self(&mut Cx { g: &mut *g, targs: &site.targs }, $($v),*)?;
                        abi::give(g, site.result.as_ref(), &r, args, results)?;
                        Ok(Reply::Given)
                    }),
                    params: <($($t,)*) as Args>::wits(),
                    unknown: <($($t,)*) as Args>::unknown(),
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
            fn into_registered(self) -> Registered<T> {
                Registered {
                    f: Arc::new(move |g: &mut dyn Guest<T>, site: &Site, args: &[Raw], _: &mut [Raw]| {
                        let ($($v,)*) = lift_args::<T, ($($t,)*)>(g, site, args)?;
                        Ok(match self(&mut Cx { g: &mut *g, targs: &site.targs }, $($v),*)? {
                            Answer::Now(r) => {
                                let s = abi::stash(g, site.result.as_ref(), &r)?;
                                g.state().rt.answer = Some(Ok(s));
                                Reply::Given
                            }
                            Answer::Later(t) => Reply::Later(t),
                        })
                    }),
                    params: <($($t,)*) as Args>::wits(),
                    unknown: <($($t,)*) as Args>::unknown(),
                    sig: <($($t,)*) as Args>::params(),
                    named: named_of::<($($t,)*), R>(),
                    result: R::wit(),
                    is_async: true,
                }
            }
        }
    };
}

struct Naming {
    seen: Vec<Tree>,
    out: Vec<(String, Wit)>,
}

impl Naming {
    fn walk(&mut self, w: &Wit) {
        match w {
            Wit::Tree(t) => {
                if self.seen.iter().any(|s| s.same_table(t)) {
                    return;
                }
                self.seen.push(t.clone());
                for t in t.all() {
                    self.named(t.def(), &Wit::Tree(t.clone()));
                    t.def().parts().into_iter().for_each(|w| self.walk(w));
                }
            }
            w => {
                self.named(w, w);
                w.parts().into_iter().for_each(|w| self.walk(w));
            }
        }
    }

    fn named(&mut self, def: &Wit, whole: &Wit) {
        if let Wit::Enum(Some(n), _) | Wit::Tagged(Some(n), ..) = def {
            crate::val::name_type(&mut self.out, n, whole.clone());
        }
    }
}

fn named_in(params: &[Field], result: Option<&Wit>) -> Vec<(String, Wit)> {
    let mut all = Naming {
        seen: vec![],
        out: vec![],
    };
    let types = params.iter().map(|p| &p.ty).chain(result);
    types.for_each(|w| all.walk(w));
    all.out
}

impl<T: 'static> Registered<T> {
    pub(crate) fn of_vals<F>(params: Vec<Field>, result: Option<Wit>, f: F) -> Registered<T>
    where
        F: Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    {
        Registered {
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
            unknown: vec![],
            named: named_in(&params, result.as_ref()),
            sig: params,
            result,
            is_async: false,
        }
    }

    pub(crate) fn of_vals_async<F>(params: Vec<Field>, result: Option<Wit>, f: F) -> Registered<T>
    where
        F: Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
            + Send
            + Sync
            + 'static,
    {
        Registered {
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
                            g.state().rt.answer = Some(Ok(s));
                            Reply::Given
                        }
                        Answer::Later(t) => Reply::Later(t),
                    })
                },
            ),
            params: params.iter().map(|p| p.ty.clone()).collect(),
            unknown: vec![],
            named: named_in(&params, result.as_ref()),
            sig: params,
            result,
            is_async: true,
        }
    }
}

fn lift_args<T, A: Args>(g: &mut dyn Guest<T>, site: &Site, args: &[Raw]) -> Result<A, Error> {
    let mut p = Params::new(g, &site.params, site.spilled, args)?;
    for _ in 0..site.skip {
        p.next(|r, w| r.func(w).map(drop))?;
    }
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

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Handle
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

pub trait FnRet: 'static {
    const ASYNC: bool;
    const AT_RUN_TIME: bool;

    fn result() -> Option<Wit>;
    fn named(out: &mut Vec<(String, Wit)>);
}

impl<R: Ret> FnRet for R {
    const ASYNC: bool = false;
    const AT_RUN_TIME: bool = R::AT_RUN_TIME;

    fn result() -> Option<Wit> {
        R::wit()
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        R::named(out);
    }
}

pub struct Async<R>(PhantomData<fn() -> R>);

impl<R: Ret> FnRet for Async<R> {
    const ASYNC: bool = true;
    const AT_RUN_TIME: bool = R::AT_RUN_TIME;

    fn result() -> Option<Wit> {
        R::wit()
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        R::named(out);
    }
}

fn fn_type<A: Args, R: FnRet>() -> FuncType {
    FuncType::new(A::wits(), R::result(), R::ASYNC)
}

pub(crate) fn value_fits<A: Args, R: FnRet>(ft: &FuncType) -> Result<(), Error> {
    let params: Vec<Wit> = ft.param_types();
    if ft.is_async != R::ASYNC {
        return Err(Error::ty(format!(
            "the function is {}async",
            if ft.is_async { "" } else { "not " }
        )));
    }
    let want = if A::AT_RUN_TIME {
        params.clone()
    } else {
        A::wits()
    };
    let ret = if R::AT_RUN_TIME {
        ft.result.clone()
    } else {
        R::result()
    };
    if !fit_all(&want, ret.as_ref(), &params, ft.result.as_ref(), &[]) {
        return Err(Error::ty(format!(
            "the function takes {params:?} and gives {:?}, not {want:?} and {ret:?}",
            ft.result
        )));
    }
    Ok(())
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
        write!(f, "GuestFn({:?})", self.func)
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

impl<A, R> GuestFn<A, R> {
    pub fn func_ref(&self) -> &FuncRef {
        &self.func
    }
}

impl<A: Args, R: FnRet> Value for GuestFn<A, R> {
    const AT_RUN_TIME: bool = A::AT_RUN_TIME || R::AT_RUN_TIME;

    fn wit() -> Wit {
        Wit::Func(Box::new(fn_type::<A, R>()))
    }

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Func
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        A::named(out);
        R::named(out);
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

pub struct HostFn<A, R> {
    call: HostCall,
    _f: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for HostFn<A, R> {
    fn clone(&self) -> Self {
        HostFn {
            call: Arc::clone(&self.call),
            _f: PhantomData,
        }
    }
}

impl<A, R> std::fmt::Debug for HostFn<A, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HostFn")
    }
}

impl<A: Args, R: Ret> HostFn<A, R> {
    pub fn new<T: 'static>(f: impl IntoFunc<T, A, R>) -> Self {
        HostFn {
            call: Arc::new(f.into_registered().f),
            _f: PhantomData,
        }
    }
}

impl<A: Args, R: Ret> HostFn<A, Async<R>> {
    pub fn new_async<T: 'static>(f: impl IntoAsyncFunc<T, A, R>) -> Self {
        HostFn {
            call: Arc::new(f.into_registered().f),
            _f: PhantomData,
        }
    }
}

impl<A: Args, R: FnRet> From<HostFn<A, R>> for FuncRef {
    fn from(f: HostFn<A, R>) -> FuncRef {
        FuncRef {
            ty: Arc::new(fn_type::<A, R>()),
            at: FnAt::Host(f.call),
        }
    }
}

impl<A: Args, R: FnRet> Value for HostFn<A, R> {
    fn wit() -> Wit {
        Wit::Func(Box::new(fn_type::<A, R>()))
    }

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Func
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        A::named(out);
        R::named(out);
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        match r.func(w)?.at {
            FnAt::Host(call) => Ok(HostFn {
                call,
                _f: PhantomData,
            }),
            FnAt::Guest { .. } => Err(Error::ty(
                "the program gave a function of its own where a `HostFn` goes: take a `GuestFn`",
            )),
        }
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        if !matches!(w, Wit::Func(_)) {
            return Err(Error::ty(format!("a function where {w:?} goes")));
        }
        wr.func_at(&FnAt::Host(Arc::clone(&self.call)))
    }
}

pub struct Kept<A, R> {
    pub(crate) func: FuncRef,
    _f: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for Kept<A, R> {
    fn clone(&self) -> Self {
        Kept {
            func: self.func.clone(),
            _f: PhantomData,
        }
    }
}

impl<A, R> Kept<A, R> {
    pub fn holds(&self) -> &[u32] {
        self.func.block().map_or(&[], |b| b.held_res())
    }

    pub fn func_ref(&self) -> &FuncRef {
        &self.func
    }

    pub fn guest_fn(&self) -> GuestFn<A, R> {
        GuestFn::from(self.func.clone())
    }
}

impl<A, R> std::fmt::Debug for Kept<A, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kept({:?})", self.func)
    }
}

impl<A: Args, R: FnRet> Value for Kept<A, R> {
    const AT_RUN_TIME: bool = A::AT_RUN_TIME || R::AT_RUN_TIME;

    fn wit() -> Wit {
        Wit::Func(Box::new(fn_type::<A, R>()))
    }

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Func
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        A::named(out);
        R::named(out);
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        let func = r.func(w)?;
        if let FnAt::Guest { block: None, .. } = func.at {
            return Err(Error::ty(
                "a function the program gave in a call is a `GuestFn`: keep it with `cx.keep`",
            ));
        }
        Ok(Kept {
            func,
            _f: PhantomData,
        })
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.func(w, &self.func)
    }
}

pub(crate) fn keep_ref(g: &mut dyn abi::Memory, f: &FuncRef) -> Result<FuncRef, Error> {
    match &f.at {
        FnAt::Host(_) | FnAt::Guest { block: Some(_), .. } => Ok(f.clone()),
        FnAt::Guest {
            prog,
            call_gen,
            ptr,
            block: None,
        } => {
            if g.program() != Some(*prog) {
                return Err(Error::ty("this function belongs to another program"));
            }
            if g.call_gen() != *call_gen {
                return Err(Error::ty(
                    "this function belonged to an earlier call: keep it with `cx.keep` while that call runs",
                ));
            }
            let block = g
                .keep_fn(*ptr)?
                .downcast::<Block>()
                .map_err(|_| Error::engine("a kept function's block is not a block"))?;
            Ok(FuncRef {
                ty: Arc::clone(&f.ty),
                at: FnAt::Guest {
                    prog: *prog,
                    call_gen: *call_gen,
                    ptr: *ptr,
                    block: Some(block),
                },
            })
        }
    }
}

pub(crate) fn kept<A, R>(func: FuncRef) -> Kept<A, R> {
    Kept {
        func,
        _f: PhantomData,
    }
}

pub(crate) fn lower_call<T, A: Args>(
    g: &mut dyn Guest<T>,
    params: &[Wit],
    f: &FuncRef,
    args: &A,
    out: &mut Vec<Raw>,
) -> Result<(), Error> {
    args.fits(params.get(1..).unwrap_or_default())?;
    let gave_held = g.state().rt.gave_held;
    let mut p = ParamsOut::new(g, params, out)?;
    p.put(|w, wr| wr.func(w, f))?;
    p.memory().held_given(gave_held);
    args.lower(&mut p)?;
    p.finish()
}

pub(crate) fn call_value<T, A: Args, R: Ret>(
    g: &mut dyn Guest<T>,
    f: &FuncRef,
    args: &A,
    enter: impl FnOnce(&mut dyn Guest<T>, usize, &[Raw]) -> Result<Vec<Raw>, Error>,
) -> Result<R, Error> {
    value_fits::<A, R>(&f.ty)?;
    let shape = Arc::clone(&g.state().shape);
    let name = tsw::call_export_name(&f.ty);
    let item = shape.export(&name)?;
    let func = shape.func(&name)?;
    let mut raw = Vec::with_capacity(abi::MAX_FLAT_PARAMS);
    lower_call(g, &item.params, f, args, &mut raw)?;
    let out = enter(g, func, &raw)?;
    abi::take::<R>(g, item.result.as_ref(), &out)
}

pub(crate) fn check_fn<A: Args, R: Ret>(
    shape: &Shape,
    export: &str,
    is_async: bool,
) -> Result<(), Error> {
    let item = shape.export(export)?;
    if item.is_async != is_async {
        return Err(Error::ty(format!(
            "`{export}` is {}async",
            if item.is_async { "" } else { "not " }
        )));
    }
    let result = item.result.as_ref();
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

fn enter<T>(g: &mut dyn Guest<T>, func: usize, raw: &[Raw]) -> Result<Vec<Raw>, Error> {
    let max = g.state().rt.max_nested;
    if g.state().rt.nested >= max {
        return Err(stopped(
            g,
            Stop::Nested,
            format!("the host called back into the program more than {max} levels deep"),
        ));
    }
    let site = g.global(Global::Site)?;
    let depth = if g.has_global(Global::Depth) {
        Some(g.global(Global::Depth)?)
    } else {
        None
    };
    g.state().rt.nested += 1;
    let out = g.invoke(func, raw);
    let out = out.and_then(|out| unthrown(g).map(|()| out));
    g.state().rt.nested -= 1;
    g.set_global(Global::Site, site)?;
    if let Some(d) = depth {
        g.set_global(Global::Depth, d)?;
    }
    out
}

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
        self.call_ref(&f.func, &args)
    }

    pub fn run<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, args: A) -> Result<R, Error> {
        self.call_ref(&k.func, &args)
    }

    fn call_ref<A: Args, R: Ret>(&mut self, f: &FuncRef, args: &A) -> Result<R, Error> {
        call_value(self.g, f, args, |g, func, raw| enter(g, func, raw))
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

    pub fn keep<A, R>(&mut self, f: &GuestFn<A, R>) -> Result<Kept<A, R>, Error> {
        keep_ref(self.g, &f.func).map(kept)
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
    pub(crate) fns: HashMap<String, Registered<T>>,
    pub(crate) resources: Vec<String>,
    pub(crate) exports: Vec<WorldExport>,
    pub(crate) open_exports: bool,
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
            open_exports: false,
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
        self.add(name.to_owned(), f.into_registered());
        self
    }

    pub fn func_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        self.add(name.to_owned(), f.into_registered());
        self
    }

    pub fn func_dyn(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add(name.to_owned(), Registered::of_vals(params, result, f));
        self
    }

    pub fn func_dyn_async(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        self.add(
            name.to_owned(),
            Registered::of_vals_async(params, result, f),
        );
        self
    }

    pub(crate) fn add(&mut self, name: String, f: Registered<T>) {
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
        let (shape, wanted) = read_module(wasm, iface, &tsw::trap_sites(wasm))?;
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
    fn generic(&self, name: &str) -> Option<(&Registered<T>, Vec<String>)> {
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

type RawSig = (Vec<RawTy>, Vec<RawTy>);

fn raw_ty(t: wasmparser::ValType) -> Result<RawTy, Error> {
    Ok(match t {
        wasmparser::ValType::I32 => RawTy::I32,
        wasmparser::ValType::I64 => RawTy::I64,
        wasmparser::ValType::F32 => RawTy::F32,
        wasmparser::ValType::F64 => RawTy::F64,
        t => return Err(Error::Link(format!("unsupported value type {t:?}"))),
    })
}

fn sig(t: &wasmparser::FuncType) -> Result<RawSig, Error> {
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
    iface: Interface,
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
    let reset = by_name
        .get("__reset")
        .copied()
        .ok_or_else(|| Error::Link("the program exports no `__reset`".into()))?;
    Ok((
        Shape {
            id: crate::engine::program_id(),
            imports: Signature::by_name(iface.imports),
            exports: Signature::by_name(iface.exports),
            sites: sites.to_vec(),
            funcs,
            by_name,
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

fn returned(result: Option<&Wit>) -> RawSig {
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

fn import_sig(shape: &Shape, name: &str) -> Option<RawSig> {
    if name.starts_with("[resource-drop]") {
        return None;
    }
    if let Some(base) = name.strip_prefix("[result]") {
        return Some(returned(shape.imports.get(base)?.result.as_ref()));
    }
    let of = shape.imports.get(name)?;
    let mut params = lowered(&of.params);
    if of.is_async {
        return Some((params, vec![RawTy::I32]));
    }
    let (ptr, results) = returned(of.result.as_ref());
    params.extend(ptr);
    Some((params, results))
}

fn export_sigs(name: &str, of: &Signature) -> Vec<(String, RawSig)> {
    let results = match of.result.as_ref() {
        Some(w) if abi::flat_len(w) > 1 => vec![RawTy::I32],
        w => returned(w).1,
    };
    let params = lowered(&of.params);
    if of.is_async {
        vec![
            (name.to_owned(), (params, vec![RawTy::I32])),
            (format!("{name}$result"), (vec![RawTy::I32], results)),
        ]
    } else {
        vec![(name.to_owned(), (params, results))]
    }
}

fn check_sigs(shape: &Shape, wanted: &[Wanted]) -> Result<(), Error> {
    let differs = |what: &str, name: &str, want: RawSig, p: &[RawTy], r: &[RawTy]| {
        Error::Link(format!(
            "the interface says {what} `{name}` takes {:?} and gives {:?}; the wasm takes {p:?} and gives {r:?}",
            want.0, want.1
        ))
    };
    for w in wanted {
        let name = interface_name(&w.module, &w.name);
        if let Some(want) = import_sig(shape, &name)
            && (want.0 != w.params || want.1 != w.results)
        {
            return Err(differs("import", &name, want, &w.params, &w.results));
        }
    }
    let exports = shape.exports.iter();
    for (name, want) in exports.flat_map(|(n, of)| export_sigs(n, of)) {
        let f = shape
            .funcs
            .get(shape.func(&name)?)
            .ok_or_else(|| Error::Link(format!("no export `{name}`")))?;
        if want.0 != f.params || want.1 != f.results {
            return Err(differs("export", &name, want, &f.params, &f.results));
        }
    }
    Ok(())
}

fn adapter<T: 'static>(
    shape: &Shape,
    name: &str,
    hf: Registered<T>,
    targs: Vec<String>,
) -> Result<RawFn<T>, Error> {
    let item = shape.import(name)?;
    if hf.is_async != item.is_async {
        return Err(Error::Link(format!(
            "the program imports `{name}` as {}async, and the host gives it {}async",
            if item.is_async { "" } else { "not " },
            if hf.is_async { "" } else { "not " },
        )));
    }
    let result = item.result.as_ref();
    if !fit_all(&hf.params, hf.result.as_ref(), &item.params, result, &targs) {
        return Err(Error::Link(format!(
            "the program imports `{name}` taking {:?} and giving {result:?}; the host gives {:?} and {:?}",
            item.params, hf.params, hf.result
        )));
    }
    let site = Site {
        spilled: abi::spills(&item.params),
        skip: 0,
        result: item.result.clone(),
        params: item.params.clone(),
        name: name.to_owned(),
        is_async: hf.is_async,
        targs,
    };
    Ok(Arc::new(
        move |g: &mut dyn Guest<T>, args: &[Raw], results: &mut [Raw]| {
            let reply = (hf.f)(g, &site, args, results);
            answered(g, &site, reply, results)
        },
    ))
}

fn answered<T>(
    g: &mut dyn Guest<T>,
    site: &Site,
    reply: Result<Reply, Error>,
    results: &mut [Raw],
) -> Result<(), Error> {
    let reply = match reply {
        Err(Error::Thrown(t)) if site.is_async => {
            g.state().rt.answer = Some(Err(*t));
            Reply::Given
        }
        reply => reply?,
    };
    match (reply, site.is_async) {
        (Reply::Given, false) => Ok(()),
        (Reply::Given, true) => {
            let place = answer_place(g)?;
            let rt = &mut g.state().rt;
            if let Some(answer) = rt.answer.take() {
                rt.answers.insert(place, answer);
            }
            set_ready(results, 1)
        }
        (Reply::Later(ticket), true) => {
            let place = answer_place(g)?;
            g.state().rt.waiting.push(Waiting {
                ticket,
                import: site.name.clone(),
                place,
            });
            set_ready(results, 0)
        }
        (Reply::Later(_), false) => Err(Error::ty("a function that is not async answered later")),
    }
}

pub(crate) fn answer_place<T>(g: &mut dyn Guest<T>) -> Result<i64, Error> {
    if g.has_global(Global::Answer) {
        g.global_i64(Global::Answer)
    } else {
        Ok(0)
    }
}

fn host_value<T: 'static>(shape: &Shape, name: &str) -> Result<RawFn<T>, Error> {
    let item = shape.import(name)?;
    let site = Site {
        spilled: abi::spills(&item.params),
        skip: 1,
        result: item.result.clone(),
        params: item.params.clone(),
        name: name.to_owned(),
        is_async: item.is_async,
        targs: vec![],
    };
    Ok(Arc::new(
        move |g: &mut dyn Guest<T>, args: &[Raw], results: &mut [Raw]| {
            let mut p = Params::new(g, &site.params, site.spilled, args)?;
            let Val::Func(FuncRef {
                at: FnAt::Host(call),
                ..
            }) = p.next(Val::lift)?
            else {
                return Err(Error::ty(
                    "the program called its own function through the host",
                ));
            };
            let f = call
                .downcast_ref::<ErasedFn<T>>()
                .cloned()
                .ok_or_else(|| Error::ty("a function made for a host of another type"))?;
            let reply = f(g, &site, args, results);
            answered(g, &site, reply, results)
        },
    ))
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
    if name.starts_with("[call-host]") {
        return host_value(shape, name).map(Some);
    }
    if let Some(base) = name.strip_prefix("[result]") {
        let nothing = shape.import(base)?.result.is_none();
        let name = base.to_owned();
        return Ok(Some(Arc::new(
            move |g: &mut dyn Guest<T>, args: &[Raw], results: &mut [Raw]| {
                let place = answer_place(g)?;
                match g.state().rt.answers.remove(&place) {
                    Some(Ok(s)) => abi::unstash(g, s, args, results),
                    Some(Err(t)) => Err(t.into()),
                    None if nothing => Ok(()),
                    None => Err(Error::ty(format!("`{name}` has no answer yet"))),
                }
            },
        )));
    }
    Ok(None)
}
