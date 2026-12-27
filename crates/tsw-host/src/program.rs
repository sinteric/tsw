use std::collections::HashSet;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::abi;
use crate::engine::{Block, Global, Guest, Raw, State, call_named as call, unthrown};
use crate::error::{Error, Thrown};
use crate::host::{
    Async, GuestFn, Kept, Res, Resource, Ticket, Waiting, call_value, check_fn, kept, lower_args,
    lower_call, new_res, res, take_res, value_fits,
};
use crate::scope::{self, Lent, Own, Scope, Slot};
use crate::val::{Args, Ret, fit_all};
use tsw::Wit;

const COMPACT_AFTER: usize = 8;

type Answered = Result<abi::Stash, Thrown>;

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
}

impl<R> Run<R> {
    pub fn done(self) -> Option<R> {
        match self {
            Run::Done(r) => Some(r),
            Run::Waiting(_) => None,
        }
    }
}

pub struct Task<R> {
    prog: u64,
    export: Arc<str>,
    blob: Vec<u8>,
    off: i32,
    waits: Vec<Waiting>,
    holds: Arc<[u32]>,
    _r: PhantomData<fn() -> R>,
}

impl<R> Task<R> {
    pub fn waits(&self) -> &[Waiting] {
        &self.waits
    }

    pub fn holds(&self) -> &[u32] {
        &self.holds
    }
}

impl<R> std::fmt::Debug for Task<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let on: Vec<&str> = self.waits.iter().map(Waiting::import).collect();
        write!(f, "Task({} waits on {})", self.export, on.join(", "))
    }
}

fn one_i32<T>(g: &mut dyn Guest<T>, name: &str, args: &[Raw]) -> Result<i32, Error> {
    let f = g.state().shape.func(name)?;
    match g.invoke(f, args)?.as_slice() {
        [Raw::I32(x)] => Ok(*x),
        _ => Err(Error::engine(format!("`{name}` did not give one i32"))),
    }
}

fn reported<T, X>(
    g: &mut dyn Guest<T>,
    body: impl FnOnce(&mut dyn Guest<T>) -> Result<X, Error>,
) -> Result<(X, Vec<u32>), Error> {
    g.state().rt.reports = Some(Vec::new());
    let out = body(g);
    let reports = g.state().rt.reports.take().unwrap_or_default();
    g.state().rt.seg_held.extend(&reports);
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
    for h in gone {
        if held.contains(&h) || kept.contains(&h) {
            continue;
        }
        if rt.resources.is_fn(h) {
            rt.resources.free(h);
        } else {
            rt.unheld.push(h);
        }
    }
}

fn hold<T>(g: &mut dyn Guest<T>, ptrs: &[u32]) -> Result<(Vec<u32>, Vec<u32>), Error> {
    let n = u32::try_from(ptrs.len()).map_err(|_| Error::engine("too many functions to hold"))?;
    let p = abi::realloc(g, 4, n.saturating_mul(4))?;
    let bytes: Vec<u8> = ptrs.iter().flat_map(|x| x.to_le_bytes()).collect();
    abi::write(g, p, &bytes)?;
    let (at, held) = reported(g, |g| {
        one_i32(
            g,
            "__hold",
            &[Raw::I32(p.cast_signed()), Raw::I32(n.cast_signed())],
        )
    })?;
    let out = abi::read(g, at.cast_unsigned(), n * 4)?;
    let moved = out
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    Ok((moved, held))
}

fn place<T>(g: &mut dyn Guest<T>, blocks: Vec<Arc<Block>>, at: &[u32], held: &[u32]) {
    for (b, p) in blocks.into_iter().zip(at) {
        b.set(*p);
        b.set_res(held.to_vec());
        g.state().rt.blocks.push(b);
    }
}

fn flush<T>(g: &mut dyn Guest<T>) -> Result<(), Error> {
    let pending = std::mem::take(&mut g.state().rt.pending);
    if pending.is_empty() {
        return Ok(());
    }
    let (ptrs, blocks): (Vec<u32>, Vec<Arc<Block>>) = pending.into_iter().unzip();
    let (at, held) = hold(g, &ptrs)?;
    place(g, blocks, &at, &held);
    Ok(())
}

fn free_given<T>(g: &mut dyn Guest<T>, ok: bool) {
    let rt = &mut g.state().rt;
    let given = std::mem::take(&mut rt.given);
    let held: HashSet<u32> = std::mem::take(&mut rt.seg_held).into_iter().collect();
    for h in given {
        if !ok || !held.contains(&h) {
            rt.resources.free(h);
        }
    }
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
    {
        let rt = &mut g.state().rt;
        rt.nested = 0;
        rt.call_gen += 1;
        rt.pending.clear();
        rt.given.clear();
        rt.seg_held.clear();
        rt.keep_lifted = false;
        rt.gave_held = false;
    }
    if dead(g) >= COMPACT_AFTER {
        compact(g)?;
        reset(g)?;
    }
    set_budget(g)?;
    let out = body(g).and_then(|x| {
        g.state().rt.keep_lifted = false;
        flush(g)?;
        Ok(x)
    });
    free_given(g, out.is_ok());
    let rt = &mut g.state().rt;
    rt.keep_lifted = false;
    if out.is_err() {
        rt.pending.clear();
        rt.waiting.clear();
        rt.answer = None;
        rt.answers.clear();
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

fn waited<'t, T, R>(
    g: &mut dyn Guest<T>,
    ticket: Ticket,
    task: &'t Task<R>,
) -> Result<&'t str, Error> {
    g.state().shape.own(task.prog, "this task")?;
    let mut waits = task.waits.iter();
    waits
        .find(|w| w.ticket == ticket)
        .map(Waiting::import)
        .ok_or_else(|| Error::ty("this task does not wait for that ticket"))
}

fn result_wit<T>(g: &mut dyn Guest<T>, export: &str) -> Result<Option<tsw::Wit>, Error> {
    Ok(g.state().shape.export(export)?.result.clone())
}

fn drive<T, R: Ret>(g: &mut dyn Guest<T>, export: &Arc<str>, fp: i32) -> Result<Run<R>, Error> {
    let at = fp.cast_unsigned();
    if abi::read_i64(g, at)? == -1 {
        let w = result_wit(g, export)?;
        let out = call(g, &format!("{export}$result"), &[Raw::I32(fp)])?;
        g.state().rt.keep_lifted = true;
        return abi::take::<R>(g, w.as_ref(), &out).map(Run::Done);
    }
    let waits = std::mem::take(&mut g.state().rt.waiting);
    if waits.is_empty() {
        return Err(Error::engine(
            "the program waited without a pending host call",
        ));
    }
    let fp = thawed(g, fp)?;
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
        waits,
        holds,
        _r: PhantomData,
    }))
}

fn thawed<T>(g: &mut dyn Guest<T>, fp: i32) -> Result<i32, Error> {
    let rt = &mut g.state().rt;
    if rt.pending.is_empty() && !rt.gave_held {
        return Ok(fp);
    }
    rt.gave_held = false;
    let pending = std::mem::take(&mut rt.pending);
    let (ptrs, blocks): (Vec<u32>, Vec<Arc<Block>>) = pending.into_iter().unzip();
    let mut roots = vec![fp.cast_unsigned()];
    roots.extend(ptrs);
    let (at, held) = hold(g, &roots)?;
    place(g, blocks, &at[1..], &held);
    one_i32(g, "__thaw", &[Raw::I32(at[0].cast_signed())])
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
            g.state().rt.keep_lifted = true;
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

    pub fn complete<R: Ret, V: Ret>(
        &mut self,
        ticket: Ticket,
        task: Task<R>,
        value: V,
    ) -> Result<Run<R>, Error> {
        let g = self.g();
        let import = waited(g, ticket, &task)?;
        let want = g.state().shape.import(import)?.result.clone();
        if !V::AT_RUN_TIME && !fit_all(&[], V::wit().as_ref(), &[], want.as_ref(), &[]) {
            return Err(Error::ty(format!(
                "`{import}` answers with {want:?}, not {:?}",
                V::wit()
            )));
        }
        value.fits(want.as_ref())?;
        self.go_on(ticket, task, |g| {
            abi::stash(g, want.as_ref(), &value).map(Ok)
        })
    }

    pub fn refuse<R: Ret>(
        &mut self,
        ticket: Ticket,
        task: Task<R>,
        error: Thrown,
    ) -> Result<Run<R>, Error> {
        waited(self.g(), ticket, &task)?;
        self.go_on(ticket, task, |_| Ok(Err(error)))
    }

    fn go_on<R: Ret>(
        &mut self,
        ticket: Ticket,
        mut task: Task<R>,
        answer: impl FnOnce(&mut dyn Guest<T>) -> Result<Answered, Error>,
    ) -> Result<Run<R>, Error> {
        segment(self.g(), |g| {
            let len =
                u32::try_from(task.blob.len()).map_err(|_| Error::engine("frame over 4 GiB"))?;
            let base = one_i32(g, "__blob", &[Raw::I32(len.cast_signed())])?;
            abi::write(g, base.cast_unsigned(), &task.blob)?;
            let fp = one_i32(
                g,
                "__unpack",
                &[Raw::I32(len.cast_signed()), Raw::I32(task.off)],
            )?;
            let s = answer(g)?;
            let done = task.waits.extract_if(.., |w| w.ticket == ticket);
            let place = done.map(|w| w.place).next().unwrap_or_default();
            if g.has_global(Global::Answer) {
                g.set_global_i64(Global::Answer, place)?;
            }
            let rt = &mut g.state().rt;
            rt.answers.insert(place, s);
            rt.waiting = std::mem::take(&mut task.waits);
            call(g, &format!("{}$resume", task.export), &[Raw::I32(fp)])?;
            drive(g, &task.export, fp)
        })
    }

    pub fn run<A: Args, R: Ret>(&mut self, k: &Kept<A, R>, args: A) -> Result<R, Error> {
        self.g().state().shape.own_fn(&k.func)?;
        segment(self.g(), |g| {
            call_value(g, &k.func, &args, |g, f, raw| {
                let out = g.invoke(f, raw)?;
                unthrown(g)?;
                g.state().rt.keep_lifted = true;
                Ok(out)
            })
        })
    }

    pub fn keep<A, R>(&mut self, f: &GuestFn<A, R>) -> Result<Kept<A, R>, Error> {
        let func = f.func_ref();
        self.g().state().shape.own_fn(func)?;
        if func.is_host() || func.block().is_some() {
            return Ok(kept(func.clone()));
        }
        Err(Error::ty(
            "a function the program gave a host function is good only in that call: keep it there with `cx.keep`",
        ))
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
        k: &Kept<A, Async<R>>,
        args: A,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.start(k, args))
    }

    pub fn complete_with<S: 'static, R: Ret, V: Ret>(
        &mut self,
        scope: S,
        ticket: Ticket,
        task: Task<R>,
        value: V,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.complete(ticket, task, value))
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
        k: &Kept<A, Async<R>>,
        args: A,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.start(k, args))
    }

    pub fn complete_in<S: Scope, R: Ret, V: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        ticket: Ticket,
        task: Task<R>,
        value: V,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.complete(ticket, task, value))
    }

    pub fn refuse_with<S: 'static, R: Ret>(
        &mut self,
        scope: S,
        ticket: Ticket,
        task: Task<R>,
        error: Thrown,
    ) -> (Result<Run<R>, Error>, S) {
        self.scoped(scope, |p| p.refuse(ticket, task, error))
    }

    pub fn refuse_in<S: Scope, R: Ret>(
        &mut self,
        v: &mut S::Cx<'_>,
        ticket: Ticket,
        task: Task<R>,
        error: Thrown,
    ) -> Result<Run<R>, Error> {
        scope::lend::<_, S, _>(self, v, |p| p.refuse(ticket, task, error))
    }

    pub fn start<A: Args, R: Ret>(
        &mut self,
        k: &Kept<A, Async<R>>,
        args: A,
    ) -> Result<Run<R>, Error> {
        let func = &k.func;
        self.g().state().shape.own_fn(func)?;
        if func.is_host() {
            return Err(Error::ty(
                "an async function the host made runs in the host, not through the program",
            ));
        }
        value_fits::<A, Async<R>>(func.func_type())?;
        segment(self.g(), |g| {
            let name: Arc<str> = Arc::from(tsw::call_export_name(func.func_type()));
            let shape = Arc::clone(&g.state().shape);
            let item = shape.export(&name)?;
            let f = shape.func(&name)?;
            let mut raw = Vec::with_capacity(abi::MAX_FLAT_PARAMS);
            lower_call(g, &item.params, func, &args, &mut raw)?;
            let fp = first_i32(&g.invoke(f, &raw)?)?;
            drive(g, &name, fp)
        })
    }
}
