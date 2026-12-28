use crate::check::{PATTERN, RECORD, TABLE, mixed};
use crate::ir::FuncId;
use crate::known::Known;
use crate::library::{DATES, GENERATOR};
use crate::mixes::unfolded;
use crate::types::{Elems, Method, Nil, Num, Own, Rigid, Ro, Seal, Shape, Ty};
use crate::typetab::Types;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Obj {
    st: usize,
    ro: Ro,
}

#[derive(Default)]
struct Trust {
    given: Vec<(Obj, Obj, bool)>,
    back: bool,
    any_form: bool,
}

impl Trust {
    fn given(&mut self, pair: (Obj, Obj), f: impl FnOnce(&mut Trust) -> bool) -> bool {
        let pair = (pair.0, pair.1, self.back);
        if self.given.contains(&pair) {
            return true;
        }
        let at = self.given.len();
        self.given.push(pair);
        let ok = f(self);
        if !ok {
            self.given.truncate(at);
        }
        ok
    }

    fn back(&mut self, f: impl FnOnce(&mut Trust) -> bool) -> bool {
        let was = std::mem::replace(&mut self.back, true);
        let ok = f(self);
        self.back = was;
        ok
    }

    fn sealed(&self, from: Seal, to: Seal) -> bool {
        match to {
            Seal::Open => from == Seal::Open,
            Seal::Held => self.back || from != Seal::Read,
            Seal::Read => true,
        }
    }
}

fn holds(from: Option<&Known>, to: Option<&Known>) -> bool {
    match (from, to) {
        (_, None) => true,
        (Some(k), Some(w)) => k.within(w),
        (None, Some(_)) => false,
    }
}

pub(crate) fn narrowed(from: &Ty, known: Option<&Known>, to: &Ty) -> Ty {
    match to.there() {
        Ty::Nums(..) => from.clone().held_to(known),
        Ty::Forms(_) if *from.there() == Ty::Str => {
            known.map_or_else(|| from.clone(), |k| Ty::formed(k).or(from.nil()))
        }
        _ => from.clone(),
    }
}

pub(crate) fn is_object(t: &Ty) -> bool {
    matches!(t, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..))
}

impl Types {
    pub(crate) fn assignable(&self, from: &Ty, to: &Ty) -> bool {
        self.fits(from, to, true, &mut Trust::default())
    }

    pub(crate) fn stored_alike(&self, from: &Ty, to: &Ty) -> bool {
        self.fits(from, to, false, &mut Trust::default())
    }

    pub(crate) fn satisfied(&self, from: &Ty, to: &Ty) -> bool {
        let mut by = Trust {
            any_form: true,
            ..Trust::default()
        };
        self.fits(from, to, true, &mut by)
    }

    pub(crate) fn only_written(&self, from: &Ty, to: &Ty) -> bool {
        Trust::default().back(|by| self.fits(from, to, false, by))
    }

    pub(crate) fn read_as(&self, from: &Ty, to: &Ty) -> bool {
        self.bare(from) == self.bare(to) && self.stored_alike(from, to)
    }

    pub(crate) fn same(&self, a: &Ty, b: &Ty) -> bool {
        self.same_in(a, b, &mut Trust::default())
    }

    fn same_in(&self, a: &Ty, b: &Ty, by: &mut Trust) -> bool {
        a == b || self.fits(a, b, false, by) && by.back(|by| self.fits(b, a, false, by))
    }

    fn fits(&self, from: &Ty, to: &Ty, value: bool, by: &mut Trust) -> bool {
        if from == to || *from == Ty::Never {
            return true;
        }
        let value = value || by.any_form;
        match (from, to) {
            (from, Ty::Param(p)) if self.fits_rigid(from, *p, by) => true,
            (Ty::Param(p), to) => self.rigid_fits(*p, to, value, by),
            (from, to) if is_object(from) && is_object(to) => self.objects_fit(from, to, by),
            (Ty::Array(a, f, k), Ty::Array(b, t, w)) => {
                let a = &narrowed(a, from.elem_known(), b);
                holds(from.elem_known(), to.elem_known())
                    && self.spots_fit(k.as_deref(), w.as_deref(), by)
                    && by.sealed(*f, *t)
                    && if t.readonly() {
                        self.fits(a, b, false, by)
                    } else {
                        self.same_in(a, b, by)
                    }
            }
            (Ty::Fn(a) | Ty::Method(a), Ty::Method(b)) | (Ty::Fn(a), Ty::Fn(b)) => {
                self.fns_fit(*a, *b, by)
            }
            (Ty::Lits(a), Ty::Lits(b)) => self.lits_fit(*a, *b),
            (Ty::Lits(_), Ty::Str) => value,
            (Ty::Lits(set), Ty::Forms(all)) => {
                let mut own = self.lits[*set].members.iter();
                value && own.all(|m| all.takes(&(**m).into()))
            }
            (Ty::Forms(_), Ty::Str) => true,
            (Ty::Forms(a), Ty::Forms(b)) => a.forms().iter().all(|f| b.takes(f)),
            (Ty::Num(n), Ty::Num(Num::F64)) => value && !n.is_float(),
            (Ty::Nums(n, _), Ty::Num(m)) => n == m || value && mixed(*n, *m) == Some(*m),
            (Ty::Nums(n, a), Ty::Nums(m, b)) => {
                (n == m || value && mixed(*n, *m) == Some(*m)) && a.iter().all(|v| b.contains(v))
            }
            (Ty::Is(_), Ty::Bool) => true,
            (from, Ty::Unknown) => self.fits(from, &unfolded(to), value, by),
            (Ty::Unknown, to) => self.fits(&unfolded(from), to, value, by),
            (from, Ty::Made) if is_object(from) => self.is_told(from, by),
            (Ty::Mix(..), Ty::Mix(..)) => {
                let to = self.parts(to);
                self.parts(from).iter().all(|a| {
                    to.iter().any(|b| {
                        let alike = value || self.sort(a) == self.sort(b);
                        alike && self.fits(a, b, value, by)
                    })
                })
            }
            (from, Ty::Mix(..)) if value => {
                let to = self.parts(to);
                to.iter().any(|b| self.fits(from, b, true, by))
            }
            (Ty::NullLit, Ty::Null(_, n)) => value && Nil::Null.fits(*n),
            (Ty::Null(a, n), Ty::Null(b, m)) => n.fits(*m) && self.fits(a, b, value, by),
            (f, Ty::Null(t, _)) => (value || t.is_ptr()) && self.fits(f, t, value, by),
            _ => false,
        }
    }

    fn is_told(&self, t: &Ty, by: &mut Trust) -> bool {
        let ro = ro_of(t);
        let all = self.members(t);
        !all.is_empty() && all.into_iter().all(|st| self.told_as(st, ro, by))
    }

    fn told_as(&self, st: usize, ro: Ro, by: &mut Trust) -> bool {
        let def = &self.structs[st];
        match &def.own {
            _ if def.cls.is_some() => ro == Ro::Mut && !def.name.contains('<'),
            Some(own) if DATES.contains(&own.kind) => true,
            Some(own) if own.kind == RECORD => self.fits(&own.args[1], &Ty::Unknown, false, by),
            _ => false,
        }
    }

    pub(crate) fn unknown_record(&self, st: usize) -> bool {
        let own = self.structs[st].own.as_deref();
        own.is_some_and(|own| own.kind == RECORD)
            && self.told_as(st, Ro::Deep, &mut Trust::default())
    }

    pub(crate) fn made_as_record(&self, st: usize) -> bool {
        let own = self.structs[st].own.as_deref();
        let own =
            own.filter(|own| own.kind == RECORD || own.kind == TABLE && own.args[0] == Ty::Str);
        own.is_some_and(|own| self.fits(&own.args[1], &Ty::Unknown, false, &mut Trust::default()))
    }

    fn rigid_fits(&self, p: usize, to: &Ty, value: bool, by: &mut Trust) -> bool {
        if let Ty::Null(t, _) = to
            && self.rigid_fits(p, t, value, by)
        {
            return true;
        }
        let def = self.param(p);
        match &def.rigid {
            _ if *to == Ty::Param(p) => return true,
            Rigid::Part(whole, ..) if self.rigid_fits(*whole, to, value, by) => return true,
            Rigid::Made(name, args)
                if name == "NonNullable" && self.fits(&args[0], to, value, by) =>
            {
                return true;
            }
            Rigid::At(on, key) => {
                if let Ty::Param(q) = to
                    && let Rigid::At(other, all) = &self.param(*q).rigid
                {
                    let whole = on == other || value && self.each_field_fits(on, other, by);
                    return whole && self.fits(key, all, value, by);
                }
            }
            _ => {}
        }
        let bound = def.bound.as_ref();
        bound.is_some_and(|b| self.fits(b, to, value, by))
    }

    fn each_field_fits(&self, from: &Ty, to: &Ty, by: &mut Trust) -> bool {
        let (Ty::Struct(from, _), Ty::Struct(to, _)) = (from, to) else {
            return false;
        };
        self.fields(*from).iter().all(|(name, t)| {
            let to = self.type_of_field(*to, name);
            to.is_some_and(|to| self.fits(t, to, true, by))
        })
    }

    fn fits_rigid(&self, from: &Ty, p: usize, by: &mut Trust) -> bool {
        let def = self.param(p);
        match (from, &def.rigid) {
            (Ty::Lits(set), Rigid::Keys(on)) => {
                let on = self.bound(on);
                let all = self.members(&on);
                let has = |n: &String| all.iter().all(|i| self.field_named(*i, n).is_some());
                !all.is_empty() && self.lits[*set].members.iter().all(has)
            }
            (from, Rigid::Made(name, args))
                if matches!(&name[..], "Partial" | "Pick" | "Omit" | "Readonly") =>
            {
                self.fits(from, &args[0], false, by)
            }
            _ => false,
        }
    }

    fn fns_fit(&self, from: usize, to: usize, by: &mut Trust) -> bool {
        if self.bare_fn(from) != self.bare_fn(to) {
            return false;
        }
        let (from, to) = (&self.fns[from], &self.fns[to]);
        let mut params = from.params.iter().zip(&to.params);
        params.all(|(a, b)| self.fits(b, a, false, by)) && self.fits(&from.ret, &to.ret, false, by)
    }

    fn spots_fit(&self, from: Option<&Elems>, to: Option<&Elems>, by: &mut Trust) -> bool {
        let Some(to) = to.and_then(|e| e.spots.as_deref()) else {
            return true;
        };
        let Some(from) = from.and_then(|e| e.spots.as_deref()) else {
            return false;
        };
        from.len() == to.len()
            && from.iter().zip(to).all(|(a, b)| {
                holds(a.known.as_ref(), b.known.as_ref()) && self.fits(&a.ty, &b.ty, false, by)
            })
    }

    pub(crate) fn field_known(&self, st: usize, i: usize) -> Option<&Known> {
        self.structs[st].known.get(i)?.as_ref()
    }

    pub(crate) fn members(&self, t: &Ty) -> Vec<usize> {
        match t {
            Ty::Struct(i, _) => vec![*i],
            Ty::Union(u, _) => self.wholes(self.unions[*u].variants.iter().copied()),
            Ty::Cases(u, vs, _) => {
                let all = &self.unions[*u].variants;
                self.wholes(vs.iter().map(|v| all[*v]))
            }
            Ty::Null(t, _) => self.members(t),
            _ => vec![],
        }
    }

    fn wholes(&self, all: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut out = vec![];
        for st in all.map(|st| self.whole(st)) {
            if !out.contains(&st) {
                out.push(st);
            }
        }
        out
    }

    fn objects_fit(&self, from: &Ty, to: &Ty, by: &mut Trust) -> bool {
        let (f, t) = (ro_of(from), ro_of(to));
        let to = self.members(to);
        self.members(from).into_iter().all(|a| {
            if self.never_made(a) {
                return true;
            }
            let from = Obj { st: a, ro: f };
            let own = to.contains(&a);
            own && self.ro_fits(f, t, self.fields(a))
                || to
                    .iter()
                    .any(|b| self.object_fits(from, Obj { st: *b, ro: t }, by))
        })
    }

    fn never_made(&self, st: usize) -> bool {
        self.fields(st).iter().any(|(_, t)| *t == Ty::Never)
    }

    fn object_fits(&self, a: Obj, b: Obj, by: &mut Trust) -> bool {
        let dated = |own: &Own| own.kind == PATTERN || DATES.contains(&own.kind);
        if a.st == b.st && self.structs[a.st].own.as_deref().is_some_and(dated) {
            return true;
        }
        if a.st == b.st && self.ro_fits(a.ro, b.ro, self.fields(a.st)) {
            return true;
        }
        if let Some(to) = self.structs[b.st].cls {
            let made = self.structs[a.st].cls;
            return made.is_some_and(|c| self.derives(c, to))
                && (a.ro == b.ro || b.ro == Ro::Mut && self.never_changes(b.st, by));
        }
        let (from, to) = (&self.structs[a.st], &self.structs[b.st]);
        if let Some(to) = self.own_at(b.st, b.ro) {
            let own = self.own_at(a.st, a.ro);
            return own.is_some_and(|own| by.given((a, b), |by| self.owns_fit(&own, &to, by)));
        }
        if from.own.is_some() {
            return false;
        }
        if from.shape != to.shape
            || from.shape != Shape::Object && from.fields.len() != to.fields.len()
        {
            return false;
        }
        if self.unread(a.st, b.st).is_some() {
            return false;
        }
        by.given((a, b), |by| {
            (0..self.fields(b.st).len()).all(|j| self.field_fits(a, b, j, by))
        })
    }

    pub(crate) fn unread(&self, from: usize, to: usize) -> Option<&'static str> {
        let mut names = self.structs[to].unread.iter();
        names.find(|n| self.field_named(from, n).is_some()).copied()
    }

    fn owns_fit(&self, from: &Own, to: &Own, by: &mut Trust) -> bool {
        let mut args = from.args.iter().zip(&to.args);
        (from.family() == to.family() || to.kind == "Cursor" && from.steps())
            && by.sealed(from.seal, to.seal)
            && args.all(|(a, b)| {
                if to.seal.readonly() || to.kind == GENERATOR {
                    self.fits(a, b, false, by)
                } else {
                    self.same_in(a, b, by)
                }
            })
    }

    fn never_changes(&self, class: usize, by: &mut Trust) -> bool {
        let mut fields = self.fields(class).iter().enumerate();
        fields.all(|(i, (_, t))| {
            self.field_kept(class, i) && self.fits(&part(t, Ro::Deep), t, false, by)
        })
    }

    fn field_fits(&self, a: Obj, b: Obj, j: usize, by: &mut Trust) -> bool {
        let (name, to) = &self.field(b.st, j);
        if let (Ty::Method(k), Some(class)) = (to, self.structs[a.st].cls) {
            return a.ro <= b.ro && self.method_fits(class, name, *k, by);
        }
        let Some(i) = self.public_field(a.st, name) else {
            return false;
        };
        if !holds(self.field_known(a.st, i), self.field_known(b.st, j)) {
            return false;
        }
        if self.left_out(a.st, i) && !self.left_out(b.st, j) {
            return false;
        }
        let from = part(&self.field(a.st, i).1, a.ro);
        let to = part(to, b.ro);
        let from = narrowed(&from, self.field_known(a.st, i), &to);
        let only_read = b.ro == Ro::Deep || self.structs[b.st].ro.get(j) == Some(&true);
        if only_read {
            return self.fits(&from, &to, false, by);
        }
        a.ro != Ro::Deep && !self.field_kept(a.st, i) && self.same_in(&from, &to, by)
    }

    pub(crate) fn class_method(&self, class: usize, name: &str) -> Option<&Method> {
        self.bases(class).find_map(|c| {
            let all = &self.classes[c].methods;
            all.iter().find(|m| m.name == name)
        })
    }

    fn method_fits(&self, class: usize, name: &str, want: usize, by: &mut Trust) -> bool {
        let Some(own) = self.class_method(class, name).filter(|m| !m.private) else {
            return false;
        };
        let Some(own) = own.sig else {
            if self.unknown.contains(&own.func) {
                return true;
            }
            self.asked.borrow_mut().push(own.func);
            return false;
        };
        self.called_as(own, want, by)
    }

    pub(crate) fn may_be_called_as(&self, own: usize, want: usize) -> bool {
        self.called_as(own, want, &mut Trust::default())
    }

    fn called_as(&self, own: usize, want: usize, by: &mut Trust) -> bool {
        let (own, want) = (&self.fns[own], &self.fns[want]);
        let mut params = own.params.iter().zip(&want.params);
        own.asy == want.asy
            && own.rest == want.rest
            && (!own.rest || own.params.len() == want.params.len())
            && own.params.len() <= want.params.len()
            && params.all(|(own, given)| self.passed(given, own, by))
            && (want.ret == Ty::Void || self.passed(&own.ret, &want.ret, by))
    }

    fn passed(&self, from: &Ty, to: &Ty, by: &mut Trust) -> bool {
        let widened = from.num() != to.there().num() && from.num().is_some();
        !widened && self.fits(from, to, true, by)
    }

    pub(crate) fn asked(&self) -> Vec<FuncId> {
        self.asked.take()
    }

    pub(crate) fn public_field(&self, st: usize, name: &str) -> Option<usize> {
        let i = self.field_named(st, name)?;
        let hidden = |c: usize| self.classes[c].private.get(i) == Some(&true);
        (!self.structs[st].cls.is_some_and(hidden)).then_some(i)
    }

    pub(crate) fn field_kept(&self, st: usize, i: usize) -> bool {
        let def = &self.structs[st];
        match def.cls {
            Some(c) => self.classes[c].readonly.get(i) == Some(&true),
            None => def.ro.get(i) == Some(&true),
        }
    }

    pub(crate) fn holds_literals(&self, t: &Ty) -> bool {
        self.literals_in(t, &mut vec![])
    }

    fn literals_in(&self, t: &Ty, seen: &mut Vec<usize>) -> bool {
        match t {
            Ty::Lits(_)
            | Ty::Nums(..)
            | Ty::Forms(_)
            | Ty::Is(_)
            | Ty::Union(..)
            | Ty::Cases(..) => true,
            Ty::Array(el, _, elems) => elems.is_some() || self.literals_in(el, seen),
            Ty::Null(t, _) => self.literals_in(t, seen),
            Ty::Mix(..) => self.parts(t).iter().any(|t| self.literals_in(t, seen)),
            Ty::Struct(i, _) if !seen.contains(i) => {
                seen.push(*i);
                self.structs[*i].known.iter().any(Option::is_some)
                    || self
                        .fields(*i)
                        .iter()
                        .any(|(_, t)| self.literals_in(t, seen))
            }
            _ => false,
        }
    }

    fn ro_fits(&self, from: Ro, to: Ro, fields: &[(String, Ty)]) -> bool {
        from <= to || (from == Ro::Parts && to == Ro::Mut && self.flat(fields))
    }

    pub(crate) fn case_for(&self, u: usize, st: usize) -> Option<usize> {
        let all = &self.unions[u].variants;
        all.iter().position(|v| self.whole(*v) == st).or_else(|| {
            let from = Ty::Struct(st, Ro::Deep);
            let fits = |v: &usize| self.assignable(&from, &Ty::Struct(self.whole(*v), Ro::Deep));
            all.iter().position(fits)
        })
    }

    pub(crate) fn whole(&self, st: usize) -> usize {
        self.structs[st].part_of.unwrap_or(st)
    }

    pub(crate) fn cases_of(&self, u: usize, held: impl Fn(usize) -> bool) -> Vec<usize> {
        let all = self.unions[u].variants.iter().enumerate();
        let kept = all.filter(|(_, st)| held(self.whole(**st)));
        kept.map(|(v, _)| v).collect()
    }

    pub(crate) fn cases_in(&self, u: usize, t: &Ty) -> Option<Vec<usize>> {
        let mut all = vec![];
        for st in self.members(t) {
            all.push(self.case_for(u, st)?);
        }
        all.sort_unstable();
        all.dedup();
        (!all.is_empty()).then_some(all)
    }

    pub(crate) fn all_cases(&self, u: usize) -> Vec<usize> {
        (0..self.unions[u].variants.len()).collect()
    }

    pub(crate) fn of_cases(&self, u: usize, vs: &[usize], r: Ro) -> Ty {
        let all = &self.unions[u].variants;
        let kept = self.wholes(vs.iter().map(|v| all[*v]));
        let vs = self.cases_of(u, |st| kept.contains(&st));
        match &kept[..] {
            [] => Ty::Never,
            [st] => Ty::Struct(*st, r),
            _ if vs.len() == all.len() => Ty::Union(u, r),
            _ => Ty::Cases(u, vs.into(), r),
        }
    }

    pub(crate) fn joined(&self, a: &Ty, b: &Ty) -> Option<Ty> {
        if !is_object(a) || !is_object(b) || ro_of(a) != ro_of(b) {
            return None;
        }
        if let Some(c) = self.both_errors(a, b) {
            return Some(Ty::Struct(self.classes[c].st, ro_of(a)));
        }
        let ids: Vec<usize> = [self.members(a), self.members(b)].concat();
        let own = [a, b].into_iter().filter_map(|t| match t {
            Ty::Union(u, _) | Ty::Cases(u, _, _) => Some(*u),
            _ => None,
        });
        let all = ids.first().map_or_else(Vec::new, |i| self.unions_with(*i));
        let u = own.chain(all).find(|u| {
            let all = self.members(&Ty::Union(*u, Ro::Mut));
            ids.iter().all(|i| all.contains(i))
        })?;
        let vs = self.cases_of(u, |st| ids.contains(&st));
        Some(self.of_cases(u, &vs, ro_of(a)))
    }
}

fn ro_of(t: &Ty) -> Ro {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r,
        _ => Ro::Mut,
    }
}

pub(crate) fn part(t: &Ty, ro: Ro) -> Ty {
    if ro == Ro::Mut { t.clone() } else { t.deep() }
}
