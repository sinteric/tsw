use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oxc_span::Span;

use crate::ir::{Expr, FuncId, Kind, NOWHERE, Part, Piece, Wait};
use crate::mixes::unfolded;
use crate::types::{Ro, Ty};
use crate::typetab::Types;

const IN_EVERY_OBJECT: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
];

pub(crate) fn in_every_object(name: &str) -> bool {
    IN_EVERY_OBJECT.contains(&name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Has {
    Always,
    Maybe,
    Never,
}

impl Types {
    pub(crate) fn telling(&self, all: &[usize]) -> Option<Vec<String>> {
        if !all.iter().all(|st| self.plain_struct(*st)) {
            return None;
        }
        let mut told: Vec<String> = vec![];
        for (name, _) in all.iter().flat_map(|st| self.fields(*st)) {
            let has: Vec<Has> = all.iter().map(|st| self.has_field(*st, name)).collect();
            let tells = has.contains(&Has::Never) && !has.contains(&Has::Maybe);
            if tells && !told.contains(name) && !in_every_object(name) {
                told.push(name.clone());
            }
        }
        let mut apart = HashSet::new();
        let differs = |st: &usize| apart.insert(self.told_fields(*st, &told));
        all.iter().all(differs).then_some(told)
    }

    pub(crate) fn told_fields<'n>(&self, st: usize, told: &'n [String]) -> Vec<&'n str> {
        let has = |n: &&String| self.has_field(st, n) == Has::Always;
        told.iter().filter(has).map(String::as_str).collect()
    }

    pub(crate) fn has_field(&self, st: usize, name: &str) -> Has {
        match self.field_named(st, name) {
            Some(i) if self.left_out(st, i) => Has::Maybe,
            Some(_) => Has::Always,
            None => Has::Never,
        }
    }

    fn has_name(&self, st: usize, name: &str) -> Has {
        let method = |class: usize| {
            self.bases(class).any(|c| {
                let def = &self.classes[c];
                let own = def.methods.iter().map(|m| &m.name);
                let all = own.chain(def.generics.iter().map(|m| &m.name));
                let mut plain = all.map(|n| n.rsplit(' ').next().unwrap_or(n));
                plain.any(|n| n == name)
            })
        };
        match self.has_field(st, name) {
            Has::Never if self.structs[st].cls.is_some_and(method) => Has::Always,
            has => has,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum How {
    Same,
    Copied,
    Rest,
}

struct Edge {
    from: usize,
    to: Ty,
    how: How,
    span: Span,
}

type Names = BTreeSet<String>;

type Made = BTreeMap<usize, Met>;

#[derive(Clone, Default)]
struct Met {
    more: Names,
    came: Option<Span>,
}

#[derive(Default)]
struct Found {
    held: HashMap<usize, Made>,
    next: BTreeSet<usize>,
    doubled: BTreeMap<(u32, usize), Doubled>,
}

pub(crate) struct Doubled {
    pub(crate) span: Span,
    pub(crate) union: usize,
    pub(crate) of: usize,
    pub(crate) made: usize,
    pub(crate) came: Option<Span>,
    pub(crate) also: String,
}

pub(crate) type Comes = HashMap<usize, Vec<usize>>;

pub(crate) struct Flows<'t> {
    t: &'t Types,
    spans: Vec<Option<Span>>,
    names: Names,
    edges: Vec<Edge>,
    met: HashSet<(usize, Ty, How, Span)>,
}

impl<'t> Flows<'t> {
    pub(crate) fn of(t: &'t Types, spans: impl Fn() -> Vec<Option<Span>>) -> Option<Flows<'t>> {
        let names: Names = t.unions.iter().flat_map(|u| u.told.clone()).collect();
        (!names.is_empty()).then(|| Flows {
            t,
            spans: spans(),
            names,
            edges: vec![],
            met: HashSet::new(),
        })
    }

    pub(crate) fn note(&mut self, x: &Expr) {
        if let Some((func, args)) = called(x).filter(|_| x.span == NOWHERE) {
            for a in args {
                self.fit(a, self.spans[func]);
            }
        }
        match &x.kind {
            Kind::Fit(from) if x.span == NOWHERE => {
                let own = called(from).and_then(|(func, _)| self.spans[func]);
                self.fit(x, own);
            }
            Kind::Fit(_) => self.fit(x, Some(x.span)),
            Kind::Object(parts) => {
                for p in parts {
                    let (from, how) = match p {
                        Part::Field(..) => continue,
                        Part::All(from) | Part::Some(from, _) => (from, How::Copied),
                        Part::Rest(from, _) => (from, How::Rest),
                    };
                    self.copied(from, x, how);
                }
            }
            Kind::Array(pieces) => {
                for p in pieces {
                    if let Piece::Spread(from) = p {
                        self.types(&from.ty, &x.ty, from.span);
                    }
                }
            }
            _ => {}
        }
    }

    fn fit(&mut self, x: &Expr, at: Option<Span>) {
        if let (Kind::Fit(from), Some(at)) = (&x.kind, at) {
            self.types(&from.ty, &x.ty, at);
        }
    }

    fn copied(&mut self, from: &Expr, to: &Expr, how: How) {
        let t = self.t;
        for b in t.members(&to.ty) {
            for a in t.members(&from.ty) {
                self.edge(a, Ty::Struct(b, Ro::Mut), how, from.span);
                self.fields(a, b, from.span);
            }
        }
    }

    fn edge(&mut self, from: usize, to: Ty, how: How, span: Span) -> bool {
        let new = self.met.insert((from, to.clone(), how, span));
        if new {
            self.edges.push(Edge {
                from,
                to,
                how,
                span,
            });
        }
        new
    }

    fn types(&mut self, a: &Ty, b: &Ty, span: Span) {
        if a == b {
            return;
        }
        match (&unfolded(a), &unfolded(b)) {
            (Ty::Null(a, _), b) => self.types(a, b, span),
            (a, Ty::Null(b, _)) => self.types(a, b, span),
            (Ty::Array(a, ..), Ty::Array(b, ..)) => self.types(a, b, span),
            (a @ Ty::Mix(..), b) => {
                for a in self.t.parts(a) {
                    self.types(&a, b, span);
                }
            }
            (a, b @ Ty::Mix(..)) => {
                for b in self.t.parts(b) {
                    if self.t.assignable(&a.deep(), &b.deep()) {
                        self.types(a, &b, span);
                    }
                }
            }
            (a, b) => {
                let t = self.t;
                for one in t.members(a) {
                    self.object(one, b, span);
                }
            }
        }
    }

    fn object(&mut self, a: usize, b: &Ty, span: Span) {
        let t = self.t;
        if let Ty::Union(u, _) | Ty::Cases(u, ..) = b
            && !t.unions[*u].told.is_empty()
        {
            let new = self.edge(a, Ty::Union(*u, Ro::Mut), How::Same, span);
            if let (true, Ok(to)) = (new, self.member(*u, a, &Names::new())) {
                self.fields(a, to, span);
            }
            return;
        }
        for to in t.members(b) {
            let (from, whole) = (Ty::Struct(a, Ro::Deep), Ty::Struct(to, Ro::Deep));
            if a != to
                && t.assignable(&from, &whole)
                && self.edge(a, Ty::Struct(to, Ro::Mut), How::Same, span)
            {
                self.fields(a, to, span);
            }
        }
    }

    fn fields(&mut self, a: usize, to: usize, span: Span) {
        let t = self.t;
        for (name, ty) in t.fields(to) {
            if let Some(i) = t.field_named(a, name) {
                self.types(&t.fields(a)[i].1, ty, span);
            }
        }
    }

    fn names_of(&self, st: usize) -> Names {
        let has = |n: &&String| self.t.has_name(st, n) != Has::Never;
        self.names.iter().filter(has).cloned().collect()
    }

    fn passed(&self, e: &Edge, made: usize, more: &Names, to: usize) -> (usize, Names) {
        if e.how == How::Same {
            return (made, more.clone());
        }
        let mut left = self.names_of(made);
        left.extend(more.iter().cloned());
        left.retain(|n| {
            let taken = e.how == How::Rest && self.t.public_field(e.from, n).is_some();
            !taken && self.t.has_field(to, n) == Has::Never
        });
        (to, left)
    }

    fn member(&self, u: usize, made: usize, more: &Names) -> Result<usize, String> {
        let t = self.t;
        let def = &t.unions[u];
        let has = |n: &str| match t.has_name(made, n) {
            Has::Never if more.contains(n) => Has::Always,
            has => has,
        };
        let from = Ty::Struct(made, Ro::Deep);
        let fits = |m: &&usize| t.assignable(&from, &Ty::Struct(**m, Ro::Deep));
        let is = |m: &&usize| {
            let mut told = def.told.iter();
            told.all(|n| has(n) == t.has_field(**m, n))
        };
        let fitting: Vec<&usize> = def.variants.iter().filter(fits).collect();
        if let Some(m) = fitting.iter().find(|m| is(m)) {
            return Ok(**m);
        }
        let own = fitting.first().copied().unwrap_or(&def.variants[0]);
        let mut told = def.told.iter();
        let extra = told.find(|n| has(n) != Has::Never && t.has_field(*own, n) == Has::Never);
        Err(extra.cloned().unwrap_or_default())
    }

    pub(crate) fn settled(&self) -> Result<Comes, Vec<Doubled>> {
        let mut leaving: BTreeMap<usize, Vec<&Edge>> = BTreeMap::new();
        for e in &self.edges {
            leaving.entry(e.from).or_default().push(e);
        }
        let mut found = Found::default();
        for st in leaving.keys() {
            found.next.insert(*st);
            let own = found.held.entry(*st).or_default();
            own.insert(*st, Met::default());
        }
        while let Some(st) = found.next.pop_first() {
            let all = found.held[&st].clone();
            for e in leaving.get(&st).into_iter().flatten() {
                for (made, met) in &all {
                    self.go(e, (*made, met), &mut found);
                }
            }
        }
        if !found.doubled.is_empty() {
            return Err(found.doubled.into_values().collect());
        }
        let made = |all: Made| all.into_keys().collect();
        let all = found.held.into_iter();
        Ok(all.map(|(st, all)| (st, made(all))).collect())
    }

    fn go(&self, e: &Edge, (made, met): (usize, &Met), found: &mut Found) {
        let to = match self.place_of(e, made, met) {
            Ok(to) => to,
            Err(two) => {
                let at = (two.span.start, two.union);
                found.doubled.entry(at).or_insert(two);
                return;
            }
        };
        let (made, more) = self.passed(e, made, &met.more, to);
        let came = met.came.or(Some(e.span));
        let held = found.held.entry(to).or_default();
        if grows(held, made, Met { more, came }) {
            found.next.insert(to);
        }
    }

    fn place_of(&self, e: &Edge, made: usize, met: &Met) -> Result<usize, Doubled> {
        let Ty::Union(union, _) = e.to else {
            return Ok(self.t.members(&e.to)[0]);
        };
        self.member(union, made, &met.more).map_err(|also| Doubled {
            span: e.span,
            union,
            of: e.from,
            made,
            came: met.came,
            also,
        })
    }
}

fn called(x: &Expr) -> Option<(FuncId, &[Expr])> {
    match &x.kind {
        Kind::Call(func, args) => Some((*func, args)),
        Kind::Await(wait) => match &**wait {
            Wait::Call(func, args) => Some((*func, args)),
            _ => None,
        },
        _ => None,
    }
}

fn grows(held: &mut Made, made: usize, met: Met) -> bool {
    let Some(known) = held.get_mut(&made) else {
        held.insert(made, met);
        return true;
    };
    let before = known.more.len();
    known.more.extend(met.more);
    known.more.len() > before
}
