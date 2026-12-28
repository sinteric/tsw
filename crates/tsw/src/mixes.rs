use std::rc::Rc;

use crate::check::{MATCH, PATTERN};
use crate::library::DATES;
use crate::types::{Nil, Num, Seal, Shape, StructDef, Ty};
use crate::typetab::Types;

pub(crate) const ANY_FN: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Sort {
    Text,
    Literal,
    Number(Num),
    Flag,
    Decimal,
    Function,
    List,
    Object,
    Handle,
    Rigid(usize),
}

const PLAIN: [Sort; 8] = [
    Sort::Text,
    Sort::Literal,
    Sort::Flag,
    Sort::Decimal,
    Sort::Function,
    Sort::List,
    Sort::Object,
    Sort::Handle,
];

impl Sort {
    pub(crate) fn class(self) -> Sort {
        match self {
            Sort::Literal => Sort::Text,
            Sort::Number(_) => Sort::Number(Num::F64),
            sort => sort,
        }
    }

    fn all() -> impl Iterator<Item = Sort> {
        let numbers = Num::ALL.into_iter().map(Sort::Number);
        PLAIN.into_iter().chain(numbers)
    }

    pub(crate) fn boxed(self) -> usize {
        let at = Sort::all().position(|s| s == self);
        at.expect("every sort is listed")
    }

    fn held(self) -> Ty {
        match self {
            Sort::Text => Ty::Str,
            Sort::Literal => Ty::Num(Num::I32),
            Sort::Number(n) => Ty::Num(n),
            Sort::Flag => Ty::Bool,
            Sort::Decimal => Ty::Dec,
            Sort::Function => Ty::Fn(ANY_FN),
            Sort::List | Sort::Object => Ty::Made,
            Sort::Rigid(p) => Ty::Param(p),
            Sort::Handle => Ty::Res(0),
        }
    }

    pub(crate) fn typeof_text(self) -> &'static str {
        match self {
            Sort::Text | Sort::Literal => "string",
            Sort::Number(_) => "number",
            Sort::Flag => "boolean",
            Sort::Function => "function",
            Sort::Decimal | Sort::List | Sort::Object | Sort::Handle | Sort::Rigid(_) => "object",
        }
    }
}

pub(crate) fn boxes() -> Vec<Rc<StructDef>> {
    let boxed = |s: Sort| {
        let fields = vec![("value".to_owned(), s.held())];
        Rc::new(StructDef::of(format!("({s:?})"), fields))
    };
    Sort::all().map(boxed).collect()
}

pub(crate) fn unfolded(t: &Ty) -> Ty {
    let nil = match t {
        Ty::Unknown => Nil::Null,
        Ty::Null(t, n) if **t == Ty::Unknown => Nil::Null.or(*n),
        t => return t.clone(),
    };
    Ty::Null(Box::new(every_kind()), nil)
}

pub(crate) fn every_kind() -> Ty {
    let list = Ty::Array(Box::new(Ty::Unknown), Seal::Read, None);
    Ty::Mix(vec![Ty::Str, Ty::F64, Ty::Bool, Ty::Dec, list, Ty::Made].into())
}

impl Types {
    pub(crate) fn sort(&self, t: &Ty) -> Option<Sort> {
        Some(match t {
            Ty::Str | Ty::Forms(_) => Sort::Text,
            Ty::Lits(_) => Sort::Literal,
            Ty::Num(n) | Ty::Nums(n, _) => Sort::Number(*n),
            Ty::Bool | Ty::Is(_) => Sort::Flag,
            Ty::Dec => Sort::Decimal,
            Ty::Fn(_) => Sort::Function,
            Ty::Array(..) => Sort::List,
            Ty::Struct(i, _) if self.listed(*i) => Sort::List,
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Made => Sort::Object,
            Ty::Res(_) => Sort::Handle,
            Ty::Param(p) => Sort::Rigid(*p),
            _ => return None,
        })
    }

    fn listed(&self, st: usize) -> bool {
        let def = &self.structs[st];
        def.shape == Shape::Tuple || def.own.as_deref().is_some_and(|o| o.kind == MATCH)
    }

    pub(crate) fn mixed(&self, mut parts: Vec<Ty>) -> Ty {
        parts.sort_by_key(|t| self.sort(t));
        Ty::Mix(parts.into())
    }

    pub(crate) fn same_kind(&self, a: &Ty, b: &Ty) -> bool {
        let class = |t: &Ty| self.sort(t).map(Sort::class);
        class(a) == class(b)
    }

    pub(crate) fn taken_as(&self, from: &Ty, to: &Ty) -> bool {
        let (given, taken) = (self.parts(from.there()), self.parts(to.there()));
        let whole = given.iter().any(|t| t.int().is_some());
        let becomes_number = whole && taken.iter().any(|t| t.num() == Some(Num::F64));
        self.assignable(from, to) && !becomes_number
    }

    pub(crate) fn passed_as(&self, from: &Ty, to: &Ty) -> bool {
        let whole = from.there().int().is_some();
        self.taken_as(from, to) || whole && *to.there() == Ty::F64 && self.assignable(from, to)
    }

    pub(crate) fn goes_as(&self, from: &Ty, to: &Ty) -> bool {
        self.read_as(from, to) || self.passed_as(from, to)
    }

    pub(crate) fn kinds_met(
        &self,
        x: &Ty,
        y: &Ty,
        both: &dyn Fn(&Ty, &Ty) -> Option<Ty>,
    ) -> Option<Ty> {
        let class = |t: &Ty| self.sort(t).map(Sort::class);
        let (mut all, more) = (self.parts(x), self.parts(y));
        if all.len() == 1 && more.len() == 1 && self.same_kind(x, y) {
            return None;
        }
        class(&all[0])?;
        for t in more {
            let own = class(&t)?;
            match all.iter_mut().find(|a| class(a) == Some(own)) {
                Some(a) => *a = both(a, &t)?,
                None => all.push(t),
            }
        }
        Some(self.mixed(all))
    }

    pub(crate) fn parts(&self, t: &Ty) -> Vec<Ty> {
        match t {
            Ty::Mix(all) => all.to_vec(),
            t => vec![t.clone()],
        }
    }

    pub(crate) fn only(&self, t: &Ty, keep: &dyn Fn(Option<&Ty>) -> Option<Ty>) -> Ty {
        match t {
            Ty::Null(x, n) => {
                let there = self.only(x, keep);
                match keep(None) {
                    None => there,
                    Some(_) if there == Ty::Never && *n != Nil::Null => t.clone(),
                    Some(_) => there.or(Some(*n)),
                }
            }
            Ty::NullLit => keep(None).map_or(Ty::Never, |_| Ty::NullLit),
            Ty::Mix(all) => {
                let mut left: Vec<Ty> = all.iter().filter_map(|t| keep(Some(t))).collect();
                match left.len() {
                    0 => Ty::Never,
                    1 => left.remove(0),
                    _ => Ty::Mix(left.into()),
                }
            }
            t => keep(Some(t)).unwrap_or(Ty::Never),
        }
    }

    pub(crate) fn part_for(&self, mix: &Ty, t: &Ty) -> Option<Ty> {
        let sort = self.sort(t);
        let all = self.parts(mix);
        let own = all.iter().find(|p| sort.is_some() && self.sort(p) == sort);
        let fits = |p: &&Ty| self.assignable(t, p);
        own.filter(fits).or_else(|| all.iter().find(fits)).cloned()
    }

    pub(crate) fn part_with(&self, mix: &Ty, t: &Ty) -> Option<Ty> {
        let sort = self.sort(t);
        let mut all = self.parts(mix).into_iter();
        all.find(|p| sort.is_some() && self.sort(p) == sort)
    }

    pub(crate) fn made_name(&self, st: usize) -> Option<&str> {
        let def = &self.structs[st];
        match &def.own {
            _ if def.cls.is_some() => def.name.split('<').next(),
            Some(o) if matches!(o.family(), "Map" | "Set") => Some(o.family()),
            Some(o) if o.kind == PATTERN || DATES.contains(&o.kind) => Some(o.kind),
            _ => None,
        }
    }

    pub(crate) fn class_in(&self, t: &Ty) -> Option<&str> {
        let parts = self.parts(t.there());
        let mut all = parts.iter().flat_map(|t| self.members(t));
        let class = all.find(|st| self.structs[*st].cls.is_some())?;
        self.made_name(class)
    }

    pub(crate) fn host_class(&self, r: usize) -> &str {
        let name = &self.resources[r].name;
        name.split('<').next().unwrap_or(name)
    }

    pub(crate) fn unlike_objects(&self, parts: &[Ty]) -> bool {
        let unnamed = |t: &&Ty| match self.sort(t) {
            Some(Sort::Decimal) => true,
            Some(Sort::Object) => {
                let all = self.members(t);
                all.iter().any(|i| self.made_name(*i).is_none())
            }
            _ => false,
        };
        parts.iter().filter(unnamed).count() < 2
    }

    pub(crate) fn how_to_tell(&self, u: usize) -> String {
        match &self.unions[u].tag[..] {
            "" => match self.unions[u].told.first() {
                Some(name) => format!("test which it is with `\"{name}\" in x`"),
                None => "test it with `instanceof`".to_owned(),
            },
            tag => format!("test `.{tag}`"),
        }
    }

    pub(crate) fn compared(&self, t: &Ty) -> bool {
        self.parts(t)
            .iter()
            .all(|t| t.compared() || self.by_place(t) || matches!(t, Ty::Param(_)))
    }

    pub(crate) fn by_place(&self, t: &Ty) -> bool {
        match t.there() {
            Ty::Array(..) | Ty::Fn(_) | Ty::Union(..) | Ty::Cases(..) => true,
            Ty::Struct(st, _) => {
                let own = self.structs[*st].own.as_deref();
                own.is_none_or(|own| own.kind != PATTERN && !DATES.contains(&own.kind))
            }
            Ty::Mix(all) => all.iter().any(|t| self.by_place(t)),
            _ => false,
        }
    }

    pub(crate) fn written(&self, t: &Ty) -> bool {
        match t {
            Ty::Str | Ty::Lits(_) | Ty::Forms(_) | Ty::Num(_) | Ty::Nums(..) => true,
            Ty::Places | Ty::Dec | Ty::Bool | Ty::Is(_) => true,
            Ty::Mix(..) => self.parts(t).iter().all(|t| self.written(t)),
            _ => false,
        }
    }

    pub(crate) fn told_by_make(&self, all: &[usize]) -> bool {
        let mut names: Vec<Option<&str>> = all.iter().map(|i| self.made_name(*i)).collect();
        names.sort_unstable();
        names.windows(2).all(|two| two[0] != two[1])
    }
}
