use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use oxc_span::Span;

use crate::fits::is_object;
use crate::ir::{Expr, Kind, LocalId};
use crate::known::{Known, Value};
use crate::mixes::unfolded;
use crate::types::{Nil, Ty};

use super::widen::number_of;
use super::{Check, Name};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fact {
    pub(crate) ty: Ty,
    pub(crate) known: Option<Known>,
}

impl Fact {
    pub(crate) fn of(x: &Expr) -> Fact {
        Fact::new(x.ty.clone(), x.known.clone())
    }

    pub(crate) fn there(x: &Expr) -> Fact {
        match &x.kind {
            Kind::NotNull(x) => Fact::of(x),
            _ => Fact::of(x),
        }
    }

    pub(crate) fn new(ty: Ty, known: Option<Known>) -> Fact {
        let none = known.as_ref().is_some_and(|k| k.vals.is_empty());
        match ty {
            ty if none && ty.may_be_missing() => Fact::bare(ty),
            Ty::Null(..) | Ty::NullLit if none => Fact::bare(Ty::NullLit),
            _ if none => Fact::bare(Ty::Never),
            ty => Fact { ty, known },
        }
    }

    pub(crate) fn bare(ty: Ty) -> Fact {
        Fact { ty, known: None }
    }

    pub(crate) fn element(t: &Ty) -> Fact {
        match t {
            Ty::Array(el, ..) => Fact {
                ty: (**el).clone(),
                known: t.elem_known().cloned(),
            },
            _ => unreachable!("elements belong to an array"),
        }
    }

    pub(crate) fn list(self) -> Ty {
        Ty::list(self.ty, self.known)
    }

    pub(crate) fn opened(self) -> Fact {
        let (ty, own) = self.ty.opened();
        Fact {
            ty,
            known: self.known.or(own),
        }
    }

    pub(crate) fn held(self) -> Ty {
        self.ty.held_to(self.known.as_ref())
    }

    pub(crate) fn or_null(self) -> Fact {
        Fact {
            ty: self.ty.or_null(),
            ..self
        }
    }

    pub(crate) fn given(self) -> Fact {
        if self.known.as_ref().is_some_and(Known::is_empty) {
            return Fact::bare(self.ty);
        }
        let one = self.known.as_ref().is_some_and(|k| k.vals.len() == 1);
        if one && self.is_new() && !matches!(self.ty, Ty::Null(..)) {
            return Fact::bare(self.ty);
        }
        self
    }

    pub(crate) fn is_new(&self) -> bool {
        self.known.as_ref().is_some_and(|k| k.fresh)
    }

    pub(crate) fn not_null(self) -> Fact {
        match unfolded(&self.ty) {
            Ty::Null(t, _) => Fact { ty: *t, ..self },
            Ty::NullLit => Fact::bare(Ty::Never),
            ty => Fact { ty, ..self },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Root {
    Local(LocalId),
    Const(usize),
}

impl Root {
    fn is_in(self, locals: &[LocalId]) -> bool {
        matches!(self, Root::Local(id) if locals.contains(&id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Path<'s> {
    pub(crate) root: Root,
    pub(crate) names: Vec<&'s str>,
}

type Facts = BTreeMap<Root, Vec<(Vec<String>, Fact)>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Flow {
    pub(crate) live: bool,
    facts: Facts,
    told: BTreeSet<Root>,
    unset: Vec<String>,
    filled: BTreeSet<LocalId>,
}

impl Flow {
    pub(crate) fn start() -> Flow {
        Flow {
            live: true,
            ..Flow::default()
        }
    }

    pub(crate) fn dead() -> Flow {
        Flow::default()
    }

    pub(crate) fn get(&self, p: &Path<'_>) -> Option<&Fact> {
        self.facts
            .get(&p.root)?
            .iter()
            .find(|(n, _)| same(n, &p.names))
            .map(|(_, t)| t)
    }

    pub(crate) fn ruled_out(&self, p: &Path<'_>) -> bool {
        let known = self.facts.get(&p.root).into_iter().flatten();
        let mut around = known.filter(|(n, _)| {
            n.len() <= p.names.len() && n.iter().zip(&p.names).all(|(a, b)| a == b)
        });
        around.any(|(_, f)| f.ty == Ty::Never)
    }

    pub(crate) fn learn(&mut self, p: &Path<'_>, f: Fact) {
        if !self.live {
            return;
        }
        let at = self.facts.entry(p.root).or_default();
        at.retain(|(n, _)| !same(n, &p.names));
        let names = p.names.iter().map(|n| (*n).to_owned());
        at.push((names.collect(), f.opened()));
    }

    pub(crate) fn told(&mut self, root: Root) {
        self.told.insert(root);
    }

    pub(crate) fn is_told(&self, root: Root) -> bool {
        self.told.contains(&root)
    }

    pub(crate) fn forget(&mut self, p: &Path<'_>) {
        if p.names.is_empty() {
            self.told.remove(&p.root);
            self.facts.remove(&p.root);
            return;
        }
        if let Some(at) = self.facts.get_mut(&p.root) {
            at.retain(|(n, _)| !starts(n, &p.names));
            if at.is_empty() {
                self.facts.remove(&p.root);
            }
        }
    }

    pub(crate) fn forget_root(&mut self, root: LocalId) {
        self.told.remove(&Root::Local(root));
        self.facts.remove(&Root::Local(root));
    }

    pub(crate) fn without(&self, changed: &[LocalId], fields: bool) -> Flow {
        let mut left = self.clone();
        left.facts.retain(|root, at| {
            let kept = matches!(root, Root::Const(_));
            at.retain(|(names, _)| kept || !root.is_in(changed) && (names.is_empty() || !fields));
            !at.is_empty()
        });
        left
    }

    pub(crate) fn closed(&self, lets: &[(LocalId, u32)], start: u32) -> Flow {
        let mut facts = Facts::new();
        for (root, at) in &self.facts {
            if lets
                .iter()
                .any(|(id, last)| Root::Local(*id) == *root && *last > start)
            {
                continue;
            }
            if let Some(whole) = at.iter().find(|(n, _)| n.is_empty()) {
                facts.insert(*root, vec![whole.clone()]);
            }
        }
        Flow {
            live: true,
            facts,
            told: self.told.clone(),
            unset: self.unset.clone(),
            filled: self.filled.clone(),
        }
    }

    pub(crate) fn if_reached(&self, set: impl Iterator<Item = LocalId>) -> Flow {
        if self.live {
            return self.clone();
        }
        Flow {
            filled: set.collect(),
            ..Flow::start()
        }
    }

    pub(crate) fn knows_nothing(&self) -> bool {
        self.facts.is_empty()
    }

    pub(crate) fn of_constants(&self) -> Flow {
        let all = self.facts.iter();
        let mut facts: Facts = all
            .filter(|(root, _)| matches!(root, Root::Const(_)))
            .map(|(root, at)| (*root, at.clone()))
            .collect();
        for at in facts.values_mut() {
            at.retain(|(names, _)| names.is_empty());
        }
        facts.retain(|_, at| !at.is_empty());
        Flow {
            facts,
            told: self.told.clone(),
            ..Flow::start()
        }
    }

    pub(crate) fn kept(mut self, after: &Flow, touched: &[LocalId]) -> Flow {
        self.facts.retain(|root, _| !root.is_in(touched));
        for (root, at) in &after.facts {
            let own = self.facts.entry(*root).or_default();
            for (n, f) in at {
                if !own.iter().any(|(m, _)| m == n) {
                    own.push((n.clone(), f.clone()));
                }
            }
        }
        self.told.extend(&after.told);
        self.unset.retain(|n| after.unset.contains(n));
        self.filled.extend(&after.filled);
        self
    }

    pub(crate) fn only_values(self) -> Flow {
        Flow {
            filled: self.filled,
            ..Flow::start()
        }
    }

    pub(crate) fn fill(&mut self, id: LocalId) {
        self.filled.insert(id);
    }

    pub(crate) fn with_filled(mut self, other: &Flow) -> Flow {
        self.filled.extend(&other.filled);
        self
    }

    pub(crate) fn is_filled(&self, id: LocalId) -> bool {
        !self.live || self.filled.contains(&id)
    }

    pub(crate) fn unset(&mut self, names: Vec<String>) {
        self.unset = names;
    }

    pub(crate) fn set_field(&mut self, name: &str) {
        self.unset.retain(|n| n != name);
    }

    pub(crate) fn first_unset(&self) -> Option<&str> {
        self.unset.first().map(String::as_str)
    }

    pub(crate) fn is_unset(&self, name: &str) -> bool {
        self.unset.iter().any(|n| n == name)
    }
}

fn numeric(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => numeric(t),
        t => *t == Ty::F64,
    }
}

fn same(a: &[String], b: &[&str]) -> bool {
    a.len() == b.len() && starts(a, b)
}

fn starts(a: &[String], b: &[&str]) -> bool {
    a.len() >= b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

#[derive(Clone)]
pub(crate) struct Owner {
    ty: Ty,
    maybe: bool,
}

pub(crate) fn owner(x: &Expr) -> Option<Owner> {
    match &x.kind {
        Kind::Narrow(x, _) | Kind::Fit(x) | Kind::NotNull(x) => owner(x),
        Kind::Safe(s) => owner(&s.rest),
        Kind::Field(on, _) if is_object(&on.ty) => Some(Owner {
            ty: on.ty.clone(),
            maybe: matches!(on.kind, Kind::NotNull(_)),
        }),
        _ => None,
    }
}

impl Check<'_> {
    fn with_part(&self, on: &Ty, name: &str, may_be: &dyn Fn(&Value) -> bool) -> Ty {
        let (u, vs, r) = match on {
            Ty::Union(u, r) => (*u, self.t.all_cases(*u), *r),
            Ty::Cases(u, vs, r) => (*u, vs.to_vec(), *r),
            Ty::Struct(st, _) if !self.may_hold(*st, name, may_be) => return Ty::Never,
            _ => return on.clone(),
        };
        let can = |v: &usize| self.may_hold(self.t.unions[u].variants[*v], name, may_be);
        let kept: Vec<usize> = vs.into_iter().filter(can).collect();
        self.t.of_cases(u, &kept, r)
    }

    fn may_hold(&self, st: usize, name: &str, may_be: &dyn Fn(&Value) -> bool) -> bool {
        let ty = self.t.type_of_field(st, name).cloned();
        let own = ty.and_then(|t| self.values(&Fact::bare(t)));
        own.is_none_or(|k| k.vals.iter().any(may_be))
    }

    fn tells(&self, st: usize, name: &str) -> bool {
        let ty = self.t.type_of_field(st, name);
        ty.is_some_and(|t| self.t.only_value(t).is_some())
    }

    pub(crate) fn learn_part(&self, flow: &mut Flow, p: &Path<'_>, owner: Option<&Owner>, f: Fact) {
        self.learn_from(flow, p, owner, (None, f));
    }

    pub(crate) fn learn_from(
        &self,
        flow: &mut Flow,
        p: &Path<'_>,
        owner: Option<&Owner>,
        (ruled_out_of, f): (Option<&Fact>, Fact),
    ) {
        if let Some(o) = owner
            && let Some((name, rest)) = p.names.split_last()
            && let Some(holds) = self.values(&f)
        {
            let was = ruled_out_of.and_then(|was| self.values(was));
            let on = self.with_part(&o.ty, name, &|v| match &was {
                Some(was) => holds.may_be(v) || !was.may_be(v),
                None => holds.may_be(v),
            });
            if on != o.ty {
                let one = match self.t.members(&on)[..] {
                    [] => true,
                    [st] => self.tells(st, name),
                    _ => false,
                };
                let on = if o.maybe { on.or_null() } else { on };
                let whole = Path {
                    root: p.root,
                    names: rest.to_vec(),
                };
                self.end_at_never(flow, &on);
                flow.learn(&whole, Fact::bare(on));
                flow.forget(p);
                if one {
                    return;
                }
            }
        }
        self.end_at_never(flow, &f.ty);
        flow.learn(p, f);
    }

    pub(crate) fn end_at_never(&self, flow: &mut Flow, t: &Ty) {
        if *t == Ty::Never && self.in_instance() {
            *flow = Flow::dead();
        }
    }

    pub(crate) fn flow_if_reached(&self) -> Flow {
        let fr = self.fr();
        let set = fr.names.values().filter_map(|n| match n {
            Name::Var(v) if v.last > 0 => Some(v.id),
            _ => None,
        });
        fr.flow.if_reached(set)
    }

    pub(crate) fn in_instance(&self) -> bool {
        !self.gcx.from.is_empty()
    }

    pub(crate) fn holds_nothing(&self, t: &Ty) -> bool {
        *t == Ty::Void && !self.in_instance()
    }

    pub(crate) fn never_runs(&self) -> bool {
        self.in_instance() && !self.live()
    }

    pub(crate) fn never_here(span: Span) -> Expr {
        let x = Expr::new(Kind::Bool(false), Ty::Bool, span);
        Expr::new(Kind::Narrow(Box::new(x), true), Ty::Never, span)
    }

    pub(crate) fn join(&self, a: Flow, b: Flow) -> Flow {
        if !a.live {
            return b;
        }
        if !b.live || a == b {
            return a;
        }
        let mut facts = Facts::new();
        for (root, at) in &a.facts {
            let Some(other) = b.facts.get(root) else {
                continue;
            };
            let mut kept = vec![];
            for (n, t) in at {
                let Some((_, u)) = other.iter().find(|(m, _)| m == n) else {
                    continue;
                };
                if let Some(j) = self.wider(t, u) {
                    kept.push((n.clone(), j));
                }
            }
            if !kept.is_empty() {
                facts.insert(*root, kept);
            }
        }
        let mut unset = a.unset;
        for n in b.unset {
            if !unset.contains(&n) {
                unset.push(n);
            }
        }
        Flow {
            live: true,
            facts,
            told: &a.told | &b.told,
            unset,
            filled: &a.filled & &b.filled,
        }
    }

    fn wider(&self, a: &Fact, b: &Fact) -> Option<Fact> {
        let whole = |f: &Fact| f.clone().opened().held();
        let of_kinds = self.wider_ty(&whole(a), &whole(b));
        if let Some(ty) = of_kinds.filter(|t| matches!(t.there(), Ty::Mix(..))) {
            return Some(Fact::bare(ty));
        }
        let (a, b) = (&a.clone().opened(), &b.clone().opened());
        let known = match (&a.ty, &b.ty) {
            (Ty::Never | Ty::NullLit, _) => b.known.clone(),
            (_, Ty::Never | Ty::NullLit) => a.known.clone(),
            _ => match (&a.known, &b.known) {
                (Some(x), Some(y)) => Some(x.or(y)),
                _ => None,
            },
        };
        let ty = self.wider_ty(&a.ty, &b.ty)?;
        let known = known.filter(|k| !self.every_value(&ty, k));
        Some(Fact { ty, known })
    }

    pub(crate) fn wider_ty(&self, a: &Ty, b: &Ty) -> Option<Ty> {
        match (a, b) {
            (a, b) if a == b => Some(a.clone()),
            (Ty::Never, t) | (t, Ty::Never) => Some(t.clone()),
            (Ty::NullLit, t) | (t, Ty::NullLit) => Some(t.clone().or_null()),
            (Ty::Unknown, t) | (t, Ty::Unknown) => {
                self.t.assignable(t, &Ty::Unknown).then_some(Ty::Unknown)
            }
            (Ty::Null(a, n), Ty::Null(b, m)) => self.wider_ty(a, b).map(|t| t.or(Some(n.or(*m)))),
            (Ty::Null(a, n), b) | (b, Ty::Null(a, n)) => {
                self.wider_ty(a, b).map(|t| t.or(Some(*n)))
            }
            (a, b) => {
                let both = |a: &Ty, b: &Ty| self.wider_ty(a, b);
                let met = self.t.joined(a, b);
                met.or_else(|| self.t.kinds_met(a, b, &both))
            }
        }
    }

    pub(crate) fn every_value(&self, t: &Ty, k: &Known) -> bool {
        match t {
            Ty::Null(t, _) => self.every_value(t, k),
            Ty::Bool => k.vals.len() == 2,
            Ty::Is(_) => !k.is_empty(),
            Ty::Mix(..) => true,
            Ty::Lits(set) => k.vals.len() == self.t.lits[*set].members.len(),
            _ => false,
        }
    }

    pub(crate) fn values(&self, f: &Fact) -> Option<Known> {
        if f.known.is_some() {
            return f.known.clone();
        }
        let vals = match &f.ty {
            Ty::Null(t, _) => return self.values(&Fact::bare((**t).clone())),
            Ty::Never | Ty::NullLit => vec![],
            Ty::Bool => vec![Value::Bool(true), Value::Bool(false)],
            Ty::Is(b) => vec![Value::Bool(*b)],
            Ty::Nums(_, vals) => return Some(Known::listed(Rc::clone(vals))),
            Ty::Forms(all) => all.forms().iter().map(Value::of_form).collect(),
            Ty::Lits(set) => {
                let ms = &self.t.lits[*set].members;
                ms.iter().map(|m| Value::Str(m.as_str().into())).collect()
            }
            _ => return None,
        };
        Some(Known::of(vals, false))
    }

    pub(crate) fn own(&self, x: &Expr) -> Fact {
        let own = self.narrowest(x);
        match &x.known {
            Some(told) if !told.fresh && own.known.is_some() => Fact {
                known: Some(told.clone()),
                ..own
            },
            _ => own,
        }
    }

    fn narrowest(&self, x: &Expr) -> Fact {
        match &x.kind {
            Kind::Null if x.ty.nil() != Some(Nil::Missing) => Fact::bare(Ty::NullLit),
            Kind::Fit(from) => {
                let mut own = self.own(from);
                own.known = own.known.or_else(|| x.known.clone());
                match number_of(&own.ty) {
                    Some(ty) if numeric(&x.ty) => Fact { ty, ..own },
                    _ => own,
                }
            }
            Kind::Pick(arms) => self
                .wider(&self.own(&arms[1]), &self.own(&arms[2]))
                .unwrap_or_else(|| Fact::of(x)),
            Kind::OrElse(sides) => self
                .wider(&self.own(&sides[0]).not_null(), &self.own(&sides[1]))
                .unwrap_or_else(|| Fact::of(x)),
            _ => Fact::of(x),
        }
    }

    pub(crate) fn exact(&self, ty: &Ty, x: &Expr) -> Fact {
        if *ty.there() == Ty::Unknown {
            return Fact::bare(ty.clone());
        }
        let own = self.own(x);
        let (ty, _) = &ty.clone().opened();
        let none = own.ty == Ty::NullLit;
        let known = own.known.clone().or_else(|| none.then(Known::none));
        Fact {
            ty: self.exact_ty(ty, &own.ty),
            known: known.filter(|k| !self.every_value(ty, k)),
        }
    }

    fn exact_ty(&self, ty: &Ty, own: &Ty) -> Ty {
        match ty {
            Ty::Null(t, n) => self.exact_ty(t, own).or(Some(*n)),
            Ty::Union(u, r) => match self.t.cases_in(*u, own) {
                Some(cases) => self.t.of_cases(*u, &cases, *r),
                None => ty.clone(),
            },
            t => t.clone(),
        }
    }

    pub(crate) fn both(&self, a: Fact, b: &Fact) -> Fact {
        let (a, b) = (a.opened(), &b.clone().opened());
        let ty = self.wider_ty(&a.ty, &b.ty).unwrap_or_else(|| a.ty.clone());
        let known = match (&a.known, &b.known) {
            (Some(x), Some(y)) => Some(x.or(y)),
            _ => None,
        };
        let known = known.filter(|k| !self.every_value(&ty, k));
        Fact { ty, known }
    }

    pub(crate) fn assigned(&self, declared: &Ty, x: &Expr) -> Option<Fact> {
        let own = self.own(x);
        if own.ty == Ty::Never || *declared.there() == Ty::Unknown {
            return None;
        }
        let (shown, held) = declared.clone().opened();
        let (ty, holds) = self.reduced(&shown, &own.ty);
        let holds = holds || held.is_some() && own.ty != Ty::NullLit;
        let known = self.values(&own).filter(|_| holds).map(|k| Known {
            fresh: k.fresh && matches!(declared, Ty::Bool),
            ..k
        });
        let known = known.filter(|k| !self.every_value(&ty, k));
        (ty != shown || known.is_some()).then_some(Fact { ty, known })
    }

    fn reduced(&self, declared: &Ty, own: &Ty) -> (Ty, bool) {
        match (declared, own) {
            (Ty::Null(..), Ty::NullLit) => (Ty::NullLit, false),
            (Ty::Null(t, _), Ty::Null(o, n)) => {
                let (ty, holds) = self.reduced(t, o);
                (ty.or(Some(*n)), holds)
            }
            (Ty::Null(t, _), o) => self.reduced(t, o),
            (Ty::Mix(..), Ty::Mix(..)) => {
                let own = self.t.parts(own);
                let left = |t: Option<&Ty>| {
                    let t = t?;
                    let o = own.iter().find(|o| self.t.same_kind(o, t))?;
                    Some(self.reduced(t, o).0)
                };
                (self.t.only(declared, &left), false)
            }
            (Ty::Mix(..), own) => match self.t.part_for(declared, own) {
                Some(part) => self.reduced(&part, own),
                None => (declared.clone(), false),
            },
            (Ty::Union(u, r), own) => match self.t.cases_in(*u, own) {
                Some(cases) => (self.t.of_cases(*u, &cases, *r), false),
                None => (declared.clone(), false),
            },
            (t, _) => (t.clone(), matches!(t, Ty::Lits(_) | Ty::Bool | Ty::Is(_))),
        }
    }

    pub(crate) fn live(&self) -> bool {
        self.fr().flow.live
    }

    pub(crate) fn stop_here(&mut self) {
        self.f().flow = Flow::dead();
    }

    pub(crate) fn take_flow(&mut self) -> Flow {
        std::mem::take(&mut self.f().flow)
    }

    pub(crate) fn join_flow(&mut self, other: Flow) {
        let mine = self.take_flow();
        let j = self.join(mine, other);
        self.f().flow = j;
    }
}
