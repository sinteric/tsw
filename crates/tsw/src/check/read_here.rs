use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;

use crate::types::{FnSig, Ty};

use super::arrows::Given;
use super::flow::Flow;
use super::infer::Code;
use super::lends::{MAX_HERE, Read, Runs, read_at};
use super::reading::Gives;
use super::rest::takes_rest;
use super::values::Lift;
use super::{C, Check, Fail, Frame, Goal, Name};

const MAX_READS: usize = 256;

#[derive(Default)]
pub(crate) struct Now {
    reads: usize,
    inside: Vec<(Runs, Vec<usize>, Gives)>,
    leans: Option<usize>,
}

pub(crate) struct ReadHere {
    of: Runs,
    which: Vec<usize>,
    read: Read,
}

impl ReadHere {
    pub(crate) fn made_before(&self, fns: usize) -> bool {
        !matches!(self.of, Runs::Local { made, .. } if made >= fns)
    }
}

pub(crate) struct Held<'s> {
    pub(crate) lift: Lift<'s>,
    frame: usize,
    flow: Flow,
}

#[derive(Clone)]
enum Again<'s> {
    Inline(Code<'s>),
    Value(Lift<'s>),
}

impl<'s> Again<'s> {
    fn code(&self) -> Code<'s> {
        match self {
            Again::Inline(code) => *code,
            Again::Value(lift) => lift.code,
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn note_held(&mut self, sym: SymbolId, lift: Lift<'s>) {
        let frame = self.frames.len() - 1;
        self.f().read_here.retain(|r| r.of != Runs::Held(sym));
        let flow = self.fr().flow.clone();
        self.held.insert(sym, Held { lift, frame, flow });
    }

    pub(crate) fn runs_here(&self, made: usize) -> Runs {
        let frame = self.frames.len() - 1;
        Runs::Local { frame, made }
    }

    pub(crate) fn runs_named(&self, callee: &Expression<'s>) -> Runs {
        let Expression::Identifier(id) = callee else {
            return Runs::Unknown;
        };
        self.symbol(id)
            .map_or(Runs::Unknown, |sym| self.runs_of(sym))
    }

    pub(crate) fn runs_of(&self, sym: SymbolId) -> Runs {
        if self.held.contains_key(&sym) {
            return Runs::Held(sym);
        }
        let named = |(frame, f): (usize, &Frame<'s>)| match f.names.get(&sym) {
            Some(Name::Lam(made)) => Some(Runs::Local { frame, made: *made }),
            _ => None,
        };
        let found = self.frames.iter().enumerate().rev().find_map(named);
        found.unwrap_or(Runs::Unknown)
    }

    pub(crate) fn shown_callee(&self, callee: &Expression<'s>, k: usize) -> String {
        match (self.runs_named(callee), callee) {
            (Runs::Held(_) | Runs::Local { .. }, Expression::Identifier(id)) => {
                format!("`{}`", id.name)
            }
            _ => self.name(&Ty::Fn(k)),
        }
    }

    fn frame_of(&self, runs: Runs) -> usize {
        match runs {
            Runs::Held(sym) => self.held[&sym].frame,
            Runs::Local { frame, .. } => frame,
            Runs::Func(_) | Runs::Unknown => unreachable!("only a function made here is read here"),
        }
    }

    pub(crate) fn read_here(&mut self, runs: Runs, which: &[usize]) -> C<Read> {
        let frame = self.frame_of(runs);
        let mut known = self.frames[frame].read_here.iter();
        if let Some(known) = known.find(|r| r.of == runs && r.which == which) {
            return Ok(known.read.clone());
        }
        let mut now = self.readers.here.inside.iter();
        if let Some(at) = now.position(|(of, own, _)| *of == runs && own == which) {
            let leans = self.readers.here.leans.map_or(at, |on| on.min(at));
            self.readers.here.leans = Some(leans);
            return Ok(Read::Only(self.readers.here.inside[at].2.clone()));
        }
        let depth = self.readers.here.inside.len();
        if depth == 0 {
            self.readers.here.reads = 0;
        }
        self.readers.here.reads += 1;
        if depth == MAX_HERE || self.readers.here.reads > MAX_READS {
            return Ok(Read::TooDeep);
        }
        let leaned = self.readers.here.leans.take();
        let above = self.frames.split_off(frame + 1);
        let read = self.read_once_more(runs, which);
        self.frames.extend(above);
        self.readers.here.inside.truncate(depth);
        let leans = self.readers.here.leans.take().filter(|on| *on < depth);
        let first = leaned.into_iter().chain(leans).min();
        self.readers.here.leans = first;
        let read = read?;
        if leans.is_none() {
            self.frames[frame].read_here.push(ReadHere {
                of: runs,
                which: which.to_vec(),
                read: read.clone(),
            });
        }
        Ok(read)
    }

    fn read_once_more(&mut self, runs: Runs, which: &[usize]) -> C<Read> {
        let (again, sig, flow) = match runs {
            Runs::Held(sym) => {
                let held = &self.held[&sym];
                let (lift, flow) = (held.lift.clone(), held.flow.clone());
                let sig = lift.sig.clone();
                (Again::Value(lift), sig, flow)
            }
            Runs::Local { made, .. } => {
                let def = self.fr().fns[made].clone();
                let sig = FnSig {
                    params: def.params,
                    rest: takes_rest(Some(&def.defaults)),
                    ret: def.ret.ty.value(),
                    asy: false,
                };
                (Again::Inline(def.code), sig, def.flow)
            }
            Runs::Func(_) | Runs::Unknown => unreachable!("only a function made here is read here"),
        };
        let own = again.code().span();
        let lent: Vec<&Ty> = which.iter().map(|i| &sig.params[*i]).collect();
        let mut ways = self.ways_to_read(&lent, &sig.ret, own)?;
        let params = read_at(&sig.params, which);
        let depth = self.readers.here.inside.len();
        loop {
            let way = ways.now();
            let sig = FnSig {
                params: params.clone(),
                rest: sig.rest,
                ret: way.ret.clone(),
                asy: sig.asy,
            };
            let now = (runs, which.to_vec(), way.gives.clone());
            self.readers.here.inside.truncate(depth);
            self.readers.here.inside.push(now);
            let widened = std::mem::take(&mut self.widened);
            let (m, around) = (self.mark(), self.readers.reading.len());
            self.readers.reading.extend(ways.reading(own));
            self.f().flow = flow.clone();
            let made = self.made_again(again.clone(), sig);
            self.readers.reading.truncate(around);
            self.widened = widened;
            if !self.needs.is_empty() {
                self.f().flow = m.flow.expect("a function is being checked");
                return Err(Fail::Told);
            }
            let passed = self.told(made).is_some() && self.diags.len() == m.diags;
            let (wrong, at) = self.wrong_in(own, m.diags);
            self.undo(&m);
            if passed {
                return Ok(Read::Only(ways.now().gives.clone()));
            }
            if !ways.failed(wrong, at) {
                return Ok(Read::More(ways.wrong_at()));
            }
        }
    }

    fn made_again(&mut self, again: Again<'s>, sig: FnSig) -> C<()> {
        match again {
            Again::Inline(code) => {
                let goal = match sig.ret {
                    Ty::Void if code.ret().is_none() => Goal::Nothing,
                    _ => Goal::Value,
                };
                let given: Vec<Given<'s>> = sig.params.into_iter().map(Given::bare).collect();
                self.inline(code, &given, Some(sig.ret), goal).map(|_| ())
            }
            Again::Value(lift) => self.lift_in_place(lift.typed(sig)).map(|_| ()),
        }
    }
}
