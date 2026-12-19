use std::collections::HashSet;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::abi;
use crate::engine::{Global, Guest, Raw, State};
use crate::error::Error;
use crate::host::{Kept, Res, Resource, Ticket, check_fn, lower_args, new_res, res, take_res};
use crate::scope::{self, Lent, Own, Scope, Slot};
use crate::val::{Args, Ret, fit_all};
use tsw::Wit;

const COMPACT_AFTER: usize = 8;

pub(crate) enum Store<T: 'static> {
    #[cfg(feature = "wasmi")]
    Wasmi(Box<wasmi::Store<State<T>>>),
    #[cfg(feature = "wasmtime")]
    Wasmtime(Box<wasmtime::Store<State<T>>>),
}

pub struct Program<T: 'static> {
    store: Store<T>,
}

pub struct Export<A, R> {
    prog: u64,
    name: Arc<str>,
    f: usize,
    params: Arc<[Wit]>,
    result: Option<Wit>,
    is_async: bool,
    _f: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for Export<A, R> {
    fn clone(&self) -> Self {
        Export {
            prog: self.prog,
            name: Arc::clone(&self.name),
            f: self.f,
            params: Arc::clone(&self.params),
            result: self.result.clone(),
            is_async: self.is_async,
            _f: PhantomData,
        }
    }
}

impl<A, R> Export<A, R> {
    pub fn name(&self) -> &str {
        &self.name
    }
}

pub enum Run<R> {
    Done(R),
    Waiting(Task<R>),
    Cancelled,
}

impl<R> Run<R> {
    pub fn done(self) -> Option<R> {
        match self {
            Run::Done(r) => Some(r),
            Run::Waiting(_) | Run::Cancelled => None,
        }
    }
}

pub struct Task<R> {
    prog: u64,
    export: Arc<str>,
    blob: Vec<u8>,
    off: i32,
    import: String,
    ticket: Ticket,
    holds: Arc<[u32]>,
    this: Option<u32>,
    _r: PhantomData<fn() -> R>,
}

impl<R> Task<R> {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }

    pub fn this(&self) -> Option<u32> {
        self.this
    }

    pub fn waiting_on(&self) -> &str {
        &self.import
    }

    pub fn holds(&self) -> &[u32] {
        &self.holds
    }
}

impl<R> std::fmt::Debug for Task<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Task({} waits on {})", self.export, self.import)
    }
}

fn one_i32<T>(g: &mut dyn Guest<T>, name: &str, args: &[Raw]) -> Result<i32, Error> {
    let f = g.state().shape.func(name)?;
    match g.invoke(f, args)?.as_slice() {
        [Raw::I32(x)] => Ok(*x),
        _ => Err(Error::engine(format!("`{name}` did not give one i32"))),
    }
}

fn call<T>(g: &mut dyn Guest<T>, name: &str, args: &[Raw]) -> Result<Vec<Raw>, Error> {
    let f = g.state().shape.func(name)?;
    g.invoke(f, args)
}

fn reported<T, X>(
    g: &mut dyn Guest<T>,
    body: impl FnOnce(&mut dyn Guest<T>) -> Result<X, Error>,
) -> Result<(X, Vec<u32>), Error> {
    g.state().rt.reports = Some(Vec::new());
    let out = body(g);
    let reports = g.state().rt.reports.take().unwrap_or_default();
    out.map(|x| (x, reports))
}

fn let_go<T>(g: &mut dyn Guest<T>, gone: HashSet<u32>, held: &HashSet<u32>) {
    let rt = &mut g.state().rt;
    let kept: HashSet<u32> = rt
        .blocks
        .iter()
        .flat_map(|b| b.held_res().iter().copied())
        .chain(rt.tasks.iter().flat_map(|t| t.iter().copied()))
        .collect();
    rt.unheld.extend(
        gone.into_iter()
            .filter(|h| !held.contains(h) && !kept.contains(h)),
    );
}

fn reset<T>(g: &mut dyn Guest<T>) -> Result<(), Error> {
    g.reset()
}

fn compact<T>(g: &mut dyn Guest<T>) -> Result<(), Error> {
    let rt = &mut g.state().rt;
    let mut gone = HashSet::new();
    rt.blocks.retain(|b| {
        let live = Arc::strong_count(b) > 1 && b.get().is_some();
        if !live {
            gone.extend(b.held_res().iter().copied());
        }
        live
    });
    rt.tasks.retain(|t| {
        let live = Arc::strong_count(t) > 1;
        if !live {
            gone.extend(t.iter().copied());
        }
        live
    });
    let roots: Vec<_> = rt.blocks.iter().map(Arc::clone).collect();
    if roots.is_empty() {
        let ((), held) = reported(g, |g| {
            call(g, "__compact", &[Raw::I32(0), Raw::I32(0)]).map(drop)
        })?;
        let_go(g, gone, &held.into_iter().collect());
        return Ok(());
    }
    let n = u32::try_from(roots.len()).map_err(|_| Error::engine("too many held blocks"))?;
    let p = abi::realloc(g, 4, n * 4)?;
    let bytes: Vec<u8> = roots
        .iter()
        .flat_map(|b| b.get().unwrap_or(0).to_le_bytes())
        .collect();
    abi::write(g, p, &bytes)?;
    let ((), held) = reported(g, |g| {
        call(
            g,
            "__compact",
            &[Raw::I32(p.cast_signed()), Raw::I32(n.cast_signed())],
        )
        .map(drop)
    })?;
    let out = abi::read(g, p, n * 4)?;
    for (b, w) in roots.iter().zip(out.as_chunks::<4>().0) {
        b.set(u32::from_le_bytes(*w));
    }
    let_go(g, gone, &held.into_iter().collect());
    Ok(())
}

fn dead<T>(g: &mut dyn Guest<T>) -> usize {
    let rt = &g.state().rt;
    rt.blocks
        .iter()
        .filter(|b| Arc::strong_count(b) == 1)
        .count()
        + rt.tasks
            .iter()
            .filter(|t| Arc::strong_count(t) == 1)
            .count()
}

fn segment<T, X>(
    g: &mut dyn Guest<T>,
    body: impl FnOnce(&mut dyn Guest<T>) -> Result<X, Error>,
) -> Result<X, Error> {
    reset(g)?;
    g.state().rt.nested = 0;
    g.state().rt.call_gen += 1;
    if dead(g) >= COMPACT_AFTER {
        compact(g)?;
        reset(g)?;
    }
    set_budget(g)?;
    let out = body(g).and_then(|x| {
        if let Some(b) = g.state().rt.current.take() {
            let fns = g.global(Global::Fns)?;
            let (p, held) = reported(g, |g| one_i32(g, "__hold", &[Raw::I32(fns)]))?;
            b.set(p.cast_unsigned());
            b.set_res(held);
            g.state().rt.blocks.push(b);
        }
        Ok(x)
    });
    if out.is_err() {
        let rt = &mut g.state().rt;
        rt.current = None;
        rt.waiting = None;
        rt.answer = None;
    }
    out
}

fn set_budget<T>(g: &mut dyn Guest<T>) -> Result<(), Error> {
    let rt = &mut g.state().rt;
    let n = match rt.budget {
        Some(n) => n,
        None if rt.budget_set => -1,
        None => return Ok(()),
    };
    rt.budget_set = n >= 0;
    g.set_global_i64(Global::Budget, n)
}

fn result_wit<T>(g: &mut dyn Guest<T>, export: &str) -> Result<Option<tsw::Wit>, Error> {
    Ok(g.state()
        .shape
        .export(&format!("{export}$result"))?
        .result
        .clone())
}

fn drive<T, R: Ret>(g: &mut dyn Guest<T>, export: &Arc<str>, fp: i32) -> Result<Run<R>, Error> {
    let at = fp.cast_unsigned();
    if abi::read_i64(g, at)? == -1 {
        let w = result_wit(g, export)?;
        let out = call(g, &format!("{export}$result"), &[Raw::I32(fp)])?;
        return abi::take::<R>(g, w.as_ref(), &out).map(Run::Done);
    }
    let Some((import, ticket, this)) = g.state().rt.waiting.take() else {
        return Err(Error::engine(
            "the program waited without a pending host call",
        ));
    };
    let (off, held) = reported(g, |g| one_i32(g, "__pack", &[Raw::I32(fp)]))?;
    let holds = Arc::<[u32]>::from(held);
    g.state().rt.tasks.push(Arc::clone(&holds));
    let lo = g.global(Global::LiveLo)?.cast_unsigned();
    let hi = g.global(Global::LiveHi)?.cast_unsigned();
    let blob = abi::read(g, lo, hi.saturating_sub(lo))?;
    Ok(Run::Waiting(Task {
        prog: g.state().shape.id,
        export: Arc::clone(export),
        blob,
        off,
        import,
        ticket: Ticket(ticket),
        holds,
        this,
        _r: PhantomData,
    }))
}

fn first_i32(out: &[Raw]) -> Result<i32, Error> {
    match out {
        [Raw::I32(x)] => Ok(*x),
        _ => Err(Error::engine("an async start did not give a frame")),
    }
}

impl<T: 'static> Slot for Program<T> {
    fn slot(&mut self) -> &mut Option<Lent> {
        &mut self.g().state().rt.lent
    }
}

impl<T: 'static> Program<T> {
    pub(crate) fn new(store: Store<T>) -> Program<T> {
        Program { store }
    }

    fn g(&mut self) -> &mut dyn Guest<T> {
        match &mut self.store {
            #[cfg(feature = "wasmi")]
            Store::Wasmi(s) => &mut **s,
            #[cfg(feature = "wasmtime")]
            Store::Wasmtime(s) => &mut **s,
        }
    }

    pub fn data(&mut self) -> &T {
        &self.g().state().data
    }

    pub fn data_mut(&mut self) -> &mut T {
        &mut self.g().state().data
    }

    pub fn new_res<R: Resource>(&mut self, r: R) -> Result<Res<R>, Error> {
        new_res(self.g(), R::name(), r)
    }

    pub fn res<R: Resource>(&mut self, r: Res<R>) -> Result<&mut R, Error> {
        res(self.g(), &R::name(), r)
    }

    pub fn take_res<R: Resource>(&mut self, r: Res<R>) -> Option<R> {
        take_res(self.g(), &R::name(), r)
    }

    pub fn drop_res<R: Resource>(&mut self, r: Res<R>) -> bool {
        take_res(self.g(), &R::name(), r).is_some()
    }

    pub fn drop_handle(&mut self, h: u32) -> bool {
        self.g().state().rt.resources.free(h)
    }

    pub fn unheld(&mut self) -> Vec<u32> {
        let rt = &mut self.g().state().rt;
        let hs = std::mem::take(&mut rt.unheld);
        rt.resources.sorted_live(hs)
    }

    pub fn resources(&mut self) -> usize {
        self.g().state().rt.resources.len()
    }

    pub fn held(&mut self) -> usize {
        self.g().state().rt.blocks.len()
    }

    pub fn compact(&mut self) -> Result<(), Error> {
        let g = self.g();
        reset(g)?;
        compact(g)
    }

    pub fn set_budget(&mut self, budget: Option<u64>) {
        self.g().state().rt.budget = budget.map(|n| i64::try_from(n).unwrap_or(i64::MAX));
    }

    pub fn budget(&mut self) -> Option<u64> {
        self.g()
            .state()
            .rt
            .budget
            .and_then(|n| u64::try_from(n).ok())
    }

    pub fn budget_left(&mut self) -> Result<Option<u64>, Error> {
        Ok(u64::try_from(self.g().global_i64(Global::Budget)?).ok())
    }

    pub fn func<A: Args, R: Ret>(&mut self, name: &str) -> Result<Export<A, R>, Error> {
        self.export(name, false)
    }

    pub fn func_async<A: Args, R: Ret>(&mut self, name: &str) -> Result<Export<A, R>, Error> {
        self.export(name, true)
    }

    fn export<A: Args, R: Ret>(
        &mut self,
        name: &str,
        is_async: bool,
    ) -> Result<Export<A, R>, Error> {
        let shape = Arc::clone(&self.g().state().shape);
        check_fn::<A, R>(&shape, name, is_async)?;
        let item = shape.export(name)?;
        Ok(Export {
            prog: shape.id,
            name: Arc::from(name),
            f: shape.func(name)?,
            params: Arc::from(item.params.as_slice()),
            result: item.result.clone(),
            is_async,
            _f: PhantomData,
        })
    }

    pub fn call<A: Args, R: Ret>(&mut self, name: &str, args: A) -> Result<R, Error> {
        let f = self.func::<A, R>(name)?;
        self.invoke(&f, args)
    }

    pub fn call_async<A: Args, R: Ret>(&mut self, name: &str, args: A) -> Result<Run<R>, Error> {
        let f = self.func_async::<A, R>(name)?;
        self.start_export(&f, args)
    }

    pub fn invoke<A: Args, R: Ret>(&mut self, f: &Export<A, R>, args: A) -> Result<R, Error> {
        self.g().state().shape.own(f.prog, "this export")?;
        if f.is_async {
            return Err(Error::ty(format!("`{}` is async; start it", f.name)));
        }
        segment(self.g(), |g| {
            let mut raw = Vec::with_capacity(abi::MAX_FLAT_PARAMS);
            lower_args(g, &f.params, &args, &mut raw)?;
            let out = g.invoke(f.f, &raw)?;
            abi::take::<R>(g, f.result.as_ref(), &out)
        })
    }

    pub fn start_export<A: Args, R: Ret>(
        &mut self,
        f: &Export<A, R>,
        args: A,
    ) -> Result<Run<R>, Error> {
        self.g().state().shape.own(f.prog, "this export")?;
        if !f.is_async {
            return Err(Error::ty(format!("`{}` is not async; invoke it", f.name)));
        }
        segment(self.g(), |g| {
            let mut raw = Vec::with_capacity(abi::MAX_FLAT_PARAMS);
            lower_args(g, &f.params, &args, &mut raw)?;
            let fp = first_i32(&g.invoke(f.f, &raw)?)?;
            drive(g, &f.name, fp)
        })
    }

    pub fn complete<R: Ret, V: Ret>(&mut self, task: Task<R>, value: V) -> Result<Run<R>, Error> {
        let g = self.g();
        g.state().shape.own(task.prog, "this task")?;
        let want = g
            .state()
            .shape
            .import(&format!("[result]{}", task.import))?
            .result
            .clone();
        if !V::AT_RUN_TIME && !fit_all(&[], V::wit().as_ref(), &[], want.as_ref(), &[]) {
            return Err(Error::ty(format!(
                "`{}` answers with {want:?}, not {:?}",
                task.import,
                V::wit()
            )));
        }
        value.fits(want.as_ref())?;
        if let Some(h) = task.this
            && !g.state().rt.resources.is_live(h)
        {
            return Ok(Run::Cancelled);
        }
        segment(g, |g| {
            let len =
                u32::try_from(task.blob.len()).map_err(|_| Error::engine("frame over 4 GiB"))?;
            let base = one_i32(g, "__blob", &[Raw::I32(len.cast_signed())])?;
            abi::write(g, base.cast_unsigned(), &task.blob)?;
            let fp = one_i32(
                g,
                "__unpack",
                &[Raw::I32(len.cast_signed()), Raw::I32(task.off)],
            )?;
            let s = abi::stash(g, want.as_ref(), &value)?;
            g.state().rt.answer = Some(s);
            call(g, &format!("{}$resume", task.export), &[Raw::I32(fp)])?;
            drive(g, &task.export, fp)
        })
    }

    pub fn run<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, args: A) -> Result<R, Error> {
        let name = Arc::clone(&k.func.export);
        self.check_kept(k, false)?;
        segment(self.g(), |g| {
            let ptr = kept_block(k)?;
            let item = g.state().shape.export(&name)?.clone();
            let f = g.state().shape.func(&name)?;
            let mut raw = vec![Raw::I32(ptr), Raw::I32(k.func.h)];
            lower_args(g, &item.params, &args, &mut raw)?;
            let out = g.invoke(f, &raw)?;
            abi::take::<R>(g, item.result.as_ref(), &out)
        })
    }

    fn scoped<S: 'static, X>(&mut self, mut scope: S, body: impl FnOnce(&mut Self) -> X) -> (X, S) {
        let x = scope::lend::<_, Own<S>, _>(self, &mut scope, body);
        (x, scope)
    }

    pub fn call_with<S: 'static, A: Args, R: Ret>(
        &mut self,
        scope: S,
        name: &str,
        args: A,
    ) -> (Result<R, Error>, S) {
        self.scoped(scope, |p| p.call(name, args))
    }

    pub fn run_with<S: 'static, A: Args, R: Ret>(
        &mut self,
        scope: S,
        k: &Kept<A, R>,
        args: A,
    ) -> (Result<R, Error>, S) {
        self.scoped(scope, |p| p.run(k, args))
    }

    pub fn call_async_with<S: 'static, A: Args, R: Ret>(
        &mut self,
        scope: S,
        name: &str,
        args: A,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.call_async(name, args))
    }

    pub fn start_with<S: 'static, A: Args, R: Ret>(
        &mut self,
        scope: S,
        k: &Kept<A, R>,
        args: A,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.start(k, args))
    }

    pub fn complete_with<S: 'static, R: Ret, V: Ret>(
        &mut self,
        scope: S,
        task: Task<R>,
        value: V,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.complete(task, value))
    }

    pub fn call_in<S: Scope, A: Args, R: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        name: &str,
        args: A,
    ) -> Result<R, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.call(name, args))
    }

    pub fn run_in<S: Scope, A: Args, R: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        k: &Kept<A, R>,
        args: A,
    ) -> Result<R, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.run(k, args))
    }

    pub fn call_async_in<S: Scope, A: Args, R: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        name: &str,
        args: A,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.call_async(name, args))
    }

    pub fn start_in<S: Scope, A: Args, R: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        k: &Kept<A, R>,
        args: A,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.start(k, args))
    }

    pub fn complete_in<S: Scope, R: Ret, V: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        task: Task<R>,
        value: V,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.complete(task, value))
    }

    pub fn start<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, args: A) -> Result<Run<R>, Error> {
        let name = Arc::clone(&k.func.export);
        self.check_kept(k, true)?;
        segment(self.g(), |g| {
            let ptr = kept_block(k)?;
            let item = g.state().shape.export(&name)?.clone();
            let f = g.state().shape.func(&name)?;
            let mut raw = vec![Raw::I32(ptr), Raw::I32(k.func.h)];
            lower_args(g, &item.params, &args, &mut raw)?;
            let fp = first_i32(&g.invoke(f, &raw)?)?;
            drive(g, &name, fp)
        })
    }

    fn check_kept<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, is_async: bool) -> Result<(), Error> {
        let shape = Arc::clone(&self.g().state().shape);
        shape.own(k.func.prog, "this kept function")?;
        check_fn::<A, R>(&shape, &k.func.export, is_async)?;
        kept_block(k)?;
        Ok(())
    }
}

fn kept_block<A, R>(k: &Kept<A, R>) -> Result<i32, Error> {
    let ptr = k
        .block
        .get()
        .ok_or_else(|| Error::ty("the call that kept this function did not finish"))?;
    Ok(ptr.cast_signed())
}
