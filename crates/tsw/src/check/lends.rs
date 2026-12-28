use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::Span;

use crate::CompileError;
use crate::ir::{Expr, FuncId, Shape, Target};
use crate::types::{FnSig, Ro, Ty};

use super::decl::{Job, Work};
use super::read_here::Now;
use super::reading::{Gives, Reading, Ways};
use super::rigid::{ELSEWHERE, holds};
use super::{C, Check, Defaults, Fail, fail};

pub(crate) const READONLY: &str = "readonly-value";
pub(crate) const KEPT: &str = "kept-reads-only";
pub(crate) const SHALLOW: &str = "copy-is-shallow";
pub(crate) const MAX_HERE: usize = 16;
pub(crate) const THIS: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Runs {
    Func(FuncId),
    Local { frame: usize, made: usize },
    Held(SymbolId),
    Unknown,
}

pub(crate) struct Callee<'c, 's> {
    pub(crate) shown: &'c str,
    pub(crate) fills: Option<&'c Defaults<'s>>,
    pub(crate) ps: &'c [Ty],
    pub(crate) runs: Runs,
    pub(crate) on: Option<&'c Ty>,
}

impl Runs {
    pub(crate) fn of(target: Target) -> Runs {
        match target {
            Target::Func(f) => Runs::Func(f),
            Target::Host(_) => Runs::Unknown,
        }
    }
}

impl<'c, 's> Callee<'c, 's> {
    pub(crate) fn value(
        shown: &'c str,
        fills: Option<&'c Defaults<'s>>,
        ps: &'c [Ty],
    ) -> Callee<'c, 's> {
        Callee {
            shown,
            fills,
            ps,
            runs: Runs::Unknown,
            on: None,
        }
    }

    pub(crate) fn on(self, on: &'c Ty) -> Callee<'c, 's> {
        let on = Some(on).filter(|t| t.readonly());
        Callee { on, ..self }
    }

    pub(crate) fn of(self, target: Target) -> Callee<'c, 's> {
        let runs = Runs::of(target);
        Callee { runs, ..self }
    }
}

pub(crate) struct Passed {
    pub(crate) values: Vec<Expr>,
    pub(crate) gives: Gives,
}

pub(crate) struct Lent<'s> {
    param: usize,
    value: &'s Expression<'s>,
    as_type: Ty,
}

impl<'s> Lent<'s> {
    pub(crate) fn new(param: usize, value: &'s Expression<'s>, as_type: &Ty) -> Lent<'s> {
        Lent {
            param,
            value,
            as_type: as_type.clone(),
        }
    }
}

#[derive(Clone)]
pub(crate) enum Read {
    Only(Gives),
    More(Span),
    TooDeep,
    Unseen,
}

pub(crate) type LendKey = (u32, Vec<String>, Vec<usize>);
pub(crate) type Refused = HashMap<LendKey, Span>;

struct Reader {
    key: LendKey,
    ways: Ways,
    assumed: bool,
    more: Option<Span>,
}

#[derive(Default)]
pub(crate) struct Readers {
    made: HashMap<(FuncId, Vec<usize>), FuncId>,
    all: HashMap<FuncId, Reader>,
    refused: Refused,
    faults: HashMap<usize, (FuncId, Option<usize>)>,
    pub(crate) here: Now,
    pub(crate) reading: Reading,
    why: Option<String>,
}

impl Readers {
    pub(crate) fn new(refused: Refused) -> Readers {
        Readers {
            refused,
            ..Readers::default()
        }
    }

    pub(crate) fn refused(self) -> Refused {
        self.refused
    }

    pub(crate) fn forget_from(&mut self, funcs: usize) {
        self.made.retain(|(of, _), f| *of < funcs && *f < funcs);
        self.all.retain(|f, _| *f < funcs);
        self.faults.retain(|_, (of, _)| *of < funcs);
    }

    pub(crate) fn has(&self, f: FuncId) -> bool {
        self.all.contains_key(&f)
    }

    pub(crate) fn ways_of(&self, f: FuncId) -> Option<&Ways> {
        self.all.get(&f).map(|r| &r.ways)
    }

    pub(crate) fn reads_object(&self, f: FuncId) -> bool {
        let reader = self.all.get(&f);
        reader.is_some_and(|r| r.key.2.contains(&THIS))
    }

    pub(crate) fn why(&self) -> Option<&str> {
        self.why.as_deref()
    }
}

pub(crate) fn read_at(ps: &[Ty], which: &[usize]) -> Vec<Ty> {
    let read = |(i, t): (usize, &Ty)| {
        if which.contains(&i) {
            t.deep()
        } else {
            t.clone()
        }
    };
    ps.iter().enumerate().map(read).collect()
}

impl<'s> Check<'s> {
    pub(crate) fn argument(
        &mut self,
        a: &'s Expression<'s>,
        (p, runs): (&Ty, Runs),
        early: Option<Expr>,
    ) -> C<(Expr, bool)> {
        if let Some(x) = early.filter(|x| self.t.assignable(&x.ty, p)) {
            return Ok((self.convert(x, p), false));
        }
        let (told, failed, made) = (self.diags.len(), self.failed, self.done.len());
        let why = match self.expr_as(a, p) {
            Ok(x) => return Ok((x, false)),
            Err(why) => why,
        };
        let read = p.deep();
        if runs == Runs::Unknown || read == *p || !self.only_readonly(&why, told) {
            return Err(why);
        }
        let diags = self.diags.split_off(told);
        let failures = std::mem::replace(&mut self.failed, failed);
        self.drop_values(made);
        match self.expr_as(a, &read) {
            Ok(x) if self.failed == failed => {
                return Ok((Expr { ty: p.clone(), ..x }, true));
            }
            _ if !self.needs.is_empty() => return Err(Fail::Told),
            _ => {}
        }
        self.diags.truncate(told);
        self.diags.extend(diags);
        self.failed = failures;
        Err(why)
    }

    pub(crate) fn only_read_as(&self, given: &Ty, written: &Ty) -> Option<Ty> {
        let read = written.deep();
        (read != *written && !self.t.taken_as(given, written) && self.t.taken_as(given, &read))
            .then_some(read)
    }

    fn only_readonly(&self, why: &Fail, told: usize) -> bool {
        let known = [READONLY, KEPT, SHALLOW, ELSEWHERE];
        let readonly = |e: &CompileError| e.rule.is_some_and(|rule| known.contains(&rule));
        let told = &self.diags[told..];
        self.needs.is_empty()
            && match why {
                Fail::At(e) => readonly(e) && told.iter().all(readonly),
                Fail::Told => !told.is_empty() && told.iter().all(readonly),
                Fail::Computed(_) => false,
            }
    }

    pub(crate) fn lend(&mut self, to: &Callee<'_, 's>, lent: &[Lent<'s>], span: Span) -> C<Gives> {
        let mut which: Vec<usize> = lent.iter().map(|l| l.param).collect();
        which.dedup();
        which.extend(to.on.map(|_| THIS));
        if which.is_empty() {
            return Ok(Gives::Written);
        }
        let whole = self.read_by(to.runs, &which)?;
        if let Read::Only(gives) = whole {
            return Ok(gives);
        }
        if let Some(more) = self.and_beside(to.runs, &which)
            && let Read::Only(gives) = self.read_by(to.runs, &more)?
        {
            return Ok(gives);
        }
        let (mut at, mut read) = (which[0], whole);
        for i in which {
            let own = self.read_by(to.runs, &[i])?;
            if !matches!(own, Read::Only(_)) {
                (at, read) = (i, own);
                break;
            }
        }
        self.refused_as((to.runs, to.shown), read, span, |s| {
            let Some(l) = lent.iter().find(|l| l.param == at) else {
                return s.changes_it(to, span);
            };
            let refused = s.expr_as(l.value, &l.as_type);
            Err(refused.err().unwrap_or(Fail::Told))
        })
    }

    fn changes_it<T>(&self, to: &Callee<'_, 's>, span: Span) -> C<T> {
        let on = to.on.expect("the object of the call is readonly");
        fail(
            span,
            "readonly-no-change",
            format!(
                "{} is readonly, and {} may change it: call it on a value that is not readonly{}",
                self.name(on),
                to.shown,
                self.read_hint()
            ),
        )
    }

    pub(crate) fn read_method(
        &mut self,
        (func, shown): (FuncId, &str),
        on: &Ty,
        span: Span,
    ) -> C<Gives> {
        let to = Callee::value(shown, None, &[]).of(Target::Func(func));
        self.lend(&to.on(on), &[], span)
    }

    fn and_beside(&self, runs: Runs, which: &[usize]) -> Option<Vec<usize>> {
        let params = self.params_of(runs);
        let mut parts = HashSet::new();
        for i in which {
            let on = || self.method_on(runs);
            let t = params.get(*i).cloned().or_else(on);
            self.parts_of(&t.expect("a parameter or the object"), &mut parts);
        }
        let beside = |i: &usize| {
            let p = &params[*i];
            which.contains(i) || p.deep() != *p && self.holds_parts(p, &parts)
        };
        let on = which.iter().copied().filter(|i| *i == THIS);
        let all: Vec<usize> = (0..params.len()).filter(beside).chain(on).collect();
        (all.len() > which.len()).then_some(all)
    }

    fn method_on(&self, runs: Runs) -> Option<Ty> {
        let Runs::Func(f) = runs else {
            return None;
        };
        let job = self.jobs.iter().find(|j| j.func == f)?;
        match job.work {
            Work::Body { this: Some(c), .. } => Some(Ty::Struct(self.t.classes[c].st, Ro::Mut)),
            _ => None,
        }
    }

    fn params_of(&self, runs: Runs) -> &[Ty] {
        match runs {
            Runs::Func(f) => &self.sigs[f].params,
            Runs::Local { frame, made } => &self.frames[frame].fns[made].params,
            Runs::Held(sym) => &self.held[&sym].lift.sig.params,
            Runs::Unknown => unreachable!("a value is lent only to a known function"),
        }
    }

    fn read_by(&mut self, runs: Runs, which: &[usize]) -> C<Read> {
        match runs {
            Runs::Func(f) => self.read_by_func(f, which),
            Runs::Local { .. } | Runs::Held(_) => self.read_here(runs, which),
            Runs::Unknown => unreachable!("a value is lent only to a known function"),
        }
    }

    fn read_by_func(&mut self, of: FuncId, which: &[usize]) -> C<Read> {
        let made = self.readers.made.get(&(of, which.to_vec())).copied();
        let func = match made {
            Some(func) => func,
            None => match self.new_reader(of, which)? {
                Some(func) => func,
                None => return Ok(Read::Unseen),
            },
        };
        self.settled(Target::Func(func))?;
        let r = &self.readers.all[&func];
        Ok(match r.more {
            Some(at) => Read::More(at),
            None => Read::Only(r.ways.now().gives.clone()),
        })
    }

    fn new_reader(&mut self, of: FuncId, which: &[usize]) -> C<Option<FuncId>> {
        let job = self.jobs.iter().find(|j| j.func == of);
        let takes = |j: &&Job<'_>| matches!(j.work, Work::Body { .. } | Work::Ctor { .. });
        let Some(job) = job.filter(takes) else {
            return Ok(None);
        };
        let (gcx, work) = (job.gcx.clone(), job.work.clone());
        let types = gcx.subst.iter().map(|(_, t)| self.name(t)).collect();
        let body = job.code_span().expect("a function has a body");
        let key = (body.start, types, which.to_vec());
        let sig = Rc::clone(&self.sigs[of]);
        let on = self.method_on(Runs::Func(of));
        let lent = which.iter().map(|i| sig.params.get(*i).or(on.as_ref()));
        let lent: Vec<&Ty> = lent.flatten().collect();
        let ways = self.ways_to_read(&lent, &sig.ret, body)?;
        let sig = FnSig {
            params: read_at(&sig.params, which),
            ..(*sig).clone()
        };
        let func = self.reserve(Rc::new(sig));
        let more = self.readers.refused.get(&key).copied();
        if more.is_none() {
            self.open.insert(func, self.jobs.len());
            let ran = false;
            self.jobs.push(Job {
                func,
                gcx,
                work,
                ran,
            });
        }
        let reader = Reader {
            key,
            ways,
            assumed: false,
            more,
        };
        self.readers.all.insert(func, reader);
        self.readers.made.insert((of, which.to_vec()), func);
        Ok(Some(func))
    }

    fn gives_as_now(&mut self, func: FuncId) {
        let ret = self.reader_of(func).ways.now().ret.clone();
        let sig = &self.sigs[func];
        self.sigs[func] = Rc::new(FnSig {
            ret,
            ..(**sig).clone()
        });
    }

    fn reader_of(&mut self, func: FuncId) -> &mut Reader {
        let all = &mut self.readers.all;
        all.get_mut(&func).expect("the function is a reader")
    }

    pub(crate) fn assume_reads(&mut self, func: FuncId) {
        let r = self.reader_of(func);
        r.assumed = true;
        r.ways.only_deep();
        self.gives_as_now(func);
        self.open.remove(&func);
    }

    pub(crate) fn reader_done(&mut self, job: usize, passed: bool, told: usize) -> bool {
        let func = self.jobs[job].func;
        let own = self.jobs[job].code_span().expect("a reader has a body");
        let (wrong, at) = self.wrong_in(own, told);
        self.forget_told(job, told);
        if !passed && self.reader_of(func).ways.failed(wrong, at) {
            self.gives_as_now(func);
            return false;
        }
        self.jobs[job].ran = true;
        self.open.remove(&func);
        if passed {
            return true;
        }
        let r = self.reader_of(func);
        let at = r.ways.wrong_at();
        r.more = Some(at);
        let known = r.assumed.then(|| r.key.clone());
        if let Some(key) = known {
            self.readers.refused.insert(key, at);
            self.again = true;
        }
        true
    }

    pub(crate) fn wrong_in(&self, own: Span, told: usize) -> (usize, Span) {
        let inside = self.diags[told..].iter().filter(|e| holds(own, e));
        let all: Vec<u32> = inside.map(|e| e.col as u32 - 1).collect();
        let first = all.iter().min();
        (all.len(), first.map_or(own, |at| Span::empty(*at)))
    }

    pub(crate) fn held_as_reader(
        &mut self,
        id: &'s IdentifierReference<'s>,
        x: Expr,
        given: &[Ty],
        refused: impl FnOnce(&mut Self, &str, &FnSig) -> C<()>,
    ) -> C<Expr> {
        let runs = self.symbol(id).map(|sym| self.runs_of(sym));
        let (Some(runs), Ty::Fn(k)) = (runs, &x.ty) else {
            return Ok(x);
        };
        let own = FnSig::clone(&self.t.fns[*k]);
        let shown = format!("`{}`", id.name);
        let read = self.as_reader((runs, &shown), &own, given, id.span, |s| {
            refused(s, &shown, &own).map(|()| own.clone())
        })?;
        let ty = Ty::Fn(self.t.fn_index(read));
        Ok(Expr { ty, ..x })
    }

    fn more_than_reads(&self, shown: &str, read: &Read, span: Span) -> Option<String> {
        match read {
            Read::More(at) => Some(format!(
                "{shown} does more than read it, at {}",
                self.at(*at, span.start)
            )),
            Read::TooDeep => Some(format!(
                "{shown} passes it on through more than {MAX_HERE} functions inside this one, and it is followed no further"
            )),
            Read::Unseen | Read::Only(_) => None,
        }
    }

    fn refused_as<T>(
        &mut self,
        (runs, shown): (Runs, &str),
        read: Read,
        span: Span,
        refused: impl FnOnce(&mut Self) -> C<T>,
    ) -> C<T> {
        self.readers.why = self.more_than_reads(shown, &read, span);
        let r = refused(self);
        self.readers.why = None;
        if let (Runs::Func(f), Err(Fail::At(e))) = (runs, &r) {
            let within = match read {
                Read::More(at) => Some(at.start as usize + 1),
                _ => None,
            };
            self.readers.faults.insert(e.col, (f, within));
        }
        r
    }

    pub(crate) fn made_for_readers(&self) -> HashSet<FuncId> {
        if self.readers.all.is_empty() {
            return HashSet::new();
        }
        let of_generic = self.jobs.iter().filter(|j| !j.gcx.from.is_empty());
        let own = of_generic.filter(|j| j.code_span().is_some_and(|s| !self.in_library(s)));
        let values = self.done.iter().enumerate().filter(|(_, f)| {
            let shape = f.as_ref().map(|f| &f.shape);
            matches!(shape, Some(Shape::Value { .. } | Shape::Named { .. }))
        });
        own.map(|j| j.func).chain(values.map(|(f, _)| f)).collect()
    }

    pub(crate) fn read_hint(&self) -> String {
        let why = self.readers.why.as_deref();
        why.map_or(String::new(), |why| format!(": {why}"))
    }

    pub(crate) fn lent_to_faulty(&self, e: &CompileError) -> bool {
        let mut left = self.readers.faults.len();
        let mut at = self.readers.faults.get(&e.col);
        while let Some((f, within)) = at.filter(|_| left > 0) {
            if self.done[*f].is_none() {
                return true;
            }
            left -= 1;
            at = within.and_then(|col| self.readers.faults.get(&col));
        }
        false
    }

    fn lent_params(&self, ps: &[Ty], given: &[Ty]) -> Option<Vec<usize>> {
        let mut lent = vec![];
        for (i, (g, p)) in given.iter().zip(ps).enumerate() {
            if self.t.passed_as(g, p) {
                continue;
            }
            if !self.t.passed_as(g, &p.deep()) {
                return None;
            }
            lent.push(i);
        }
        Some(lent).filter(|l| !l.is_empty())
    }

    pub(crate) fn as_reader(
        &mut self,
        (runs, shown): (Runs, &str),
        sig: &FnSig,
        given: &[Ty],
        span: Span,
        refused: impl FnOnce(&mut Self) -> C<FnSig>,
    ) -> C<FnSig> {
        let which = self.lent_params(&sig.params, given);
        let Some(which) = which.filter(|_| runs != Runs::Unknown) else {
            return Ok(sig.clone());
        };
        match self.read_by(runs, &which)? {
            Read::Only(gives) => Ok(FnSig {
                params: read_at(&sig.params, &which),
                rest: sig.rest,
                ret: self.lent_result(&gives, sig.ret.clone()),
                asy: sig.asy,
            }),
            more => self.refused_as((runs, shown), more, span, refused),
        }
    }
}
