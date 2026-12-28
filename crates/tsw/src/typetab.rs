use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::files::unsealed;
use crate::ir::FuncId;
use crate::known::{Known, Value};
use crate::mixes::{boxes, every_kind};
use crate::to_wit::Wits;
use crate::typenames::list_name;
use crate::types::{
    ClassDef, FnSig, LitSet, Nil, Own, ParamDef, ResDef, Ro, Shape, Spot, StructDef, Ty, UnionDef,
};
use crate::wit::{param_name, text_ts};

pub(crate) const ERROR_MESSAGE: usize = 0;
pub(crate) const ERROR_NAME: usize = 1;
pub(crate) const ERROR_SITE: usize = 2;

const SHOWN_SPOTS: usize = 8;

#[derive(Clone, Default)]
pub(crate) struct Types {
    pub(crate) structs: Vec<Rc<StructDef>>,
    pub(crate) unions: Vec<Rc<UnionDef>>,
    pub(crate) lits: Vec<LitSet>,
    pub(crate) classes: Vec<Rc<ClassDef>>,
    pub(crate) resources: Vec<ResDef>,
    pub(crate) fns: Vec<Rc<FnSig>>,
    pub(crate) error: usize,
    pub(crate) wires: HashMap<usize, Rc<Wire>>,
    pub(crate) wits: RefCell<Wits>,
    pub(crate) params: RefCell<Vec<ParamDef>>,
    held_by: HashMap<usize, Vec<usize>>,
    split_at: HashMap<(usize, String, String), usize>,
    lits_at: HashMap<Vec<String>, usize>,
    fns_at: HashMap<Rc<FnSig>, usize>,
    bare_fns: Vec<usize>,
    pub(crate) asked: RefCell<Vec<FuncId>>,
    pub(crate) unknown: HashSet<FuncId>,
    pub(crate) untyped: HashMap<usize, FuncId>,
    pub(crate) untyped_arrows: HashMap<(usize, usize), FuncId>,
}

pub(crate) struct Wire {
    pub(crate) ty: Ty,
    pub(crate) pairs: Option<(Ty, Ty)>,
    pub(crate) count: Option<usize>,
    pub(crate) out: FuncId,
    pub(crate) into: FuncId,
}

impl Wire {
    pub(crate) fn flat(&self) -> Ty {
        match &self.pairs {
            Some((k, _)) => Ty::arr(k.clone()),
            None => self.ty.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reader {
    Program,
    Host,
}

fn ro_name(name: &str, r: Ro) -> String {
    match r {
        Ro::Deep if name.starts_with("readonly [") => name.to_owned(),
        Ro::Deep if name.starts_with('[') => format!("readonly {name}"),
        Ro::Mut => name.to_owned(),
        Ro::Parts => format!("{name} (a copy whose parts are readonly)"),
        Ro::Deep => format!("Readonly<{name}>"),
    }
}

fn quoted(names: impl Iterator<Item = impl AsRef<str>>, sep: &str) -> String {
    names
        .map(|m| text_ts(m.as_ref()))
        .collect::<Vec<_>>()
        .join(sep)
}

impl Types {
    pub(crate) fn start() -> Types {
        Types {
            structs: boxes(),
            ..Types::default()
        }
    }

    pub(crate) fn names_missing(&self, t: &Ty) -> bool {
        match t {
            Ty::Null(x, _) => t.may_be_missing() || self.names_missing(x),
            Ty::Mix(..) => self.parts(t).iter().any(|t| self.names_missing(t)),
            Ty::Array(x, ..) => self.names_missing(x),
            Ty::Fn(k) | Ty::Method(k) => {
                let f = &self.fns[*k];
                f.params
                    .iter()
                    .chain([&f.ret])
                    .any(|x| self.names_missing(x))
            }
            _ => false,
        }
    }

    pub(crate) fn name(&self, t: &Ty) -> String {
        self.shown(t, Reader::Program)
    }

    pub(crate) fn host_name(&self, t: &Ty) -> String {
        unsealed(&self.shown(&t.plain(), Reader::Host))
    }

    fn shown(&self, t: &Ty, to: Reader) -> String {
        match t {
            Ty::Num(n) => n.name().into(),
            Ty::Nums(_, vals) => Known::listed(Rc::clone(vals)).shown(" | "),
            Ty::Bool => "boolean".into(),
            Ty::Str => "string".into(),
            Ty::Forms(all) => all.ts(),
            Ty::Dec => "decimal".into(),
            Ty::Places => "Places".into(),
            Ty::Void => "void".into(),
            Ty::NullLit => "null".into(),
            Ty::Never => "never".into(),
            Ty::Unknown => "unknown".into(),
            Ty::Made => "object".into(),
            t if *t == every_kind() => "unknown".into(),
            Ty::Null(t, n) if **t == every_kind() && *n != Nil::Missing => match n {
                Nil::Null => "unknown".into(),
                _ => "unknown | undefined".into(),
            },
            Ty::Param(p) => self.rigid_name(*p),
            Ty::Open => "...".into(),
            Ty::Struct(i, r) => {
                let st = &self.structs[*i];
                match &st.own {
                    Some(own) if *r == Ro::Parts && !own.keyed() => {
                        let args: Vec<String> =
                            own.args.iter().map(|t| self.name(&t.deep())).collect();
                        format!("{}<{}>", own.kind, args.join(", "))
                    }
                    Some(own) if *r != Ro::Mut && matches!(own.kind, "Map" | "Set") => {
                        format!("Readonly{}", st.name)
                    }
                    Some(own) if !own.keyed() => st.name.clone(),
                    _ => ro_name(&st.name, *r),
                }
            }
            Ty::Union(i, r) => ro_name(&self.unions[*i].name, *r),
            Ty::Cases(u, vs, r) => {
                let def = &self.unions[*u];
                let kinds: Vec<String> = vs.iter().map(|v| self.kind_shown(*u, *v)).collect();
                if def.tag.is_empty() {
                    let made = |v: &usize| ro_name(&self.structs[def.variants[*v]].name, *r);
                    let all: Vec<String> = vs.iter().map(made).collect();
                    return all.join(" | ");
                }
                format!(
                    "{} ({} {})",
                    ro_name(&def.name, *r),
                    def.tag,
                    kinds.join(" or ")
                )
            }
            Ty::Mix(..) => {
                let one = |t: &Ty| match t {
                    Ty::Fn(_) => format!("({})", self.shown(t, to)),
                    t => self.shown(t, to),
                };
                let all: Vec<String> = self.parts(t).iter().map(one).collect();
                all.join(" | ")
            }
            Ty::Array(..) if t.spots().is_some_and(|s| s.len() <= SHOWN_SPOTS) => {
                let all = t.spots().into_iter().flat_map(|s| s.iter());
                let all: Vec<String> = all.map(|s| self.spot_name(s)).collect();
                format!("readonly [{}]", all.join(", "))
            }
            Ty::Array(el, seal, _) => {
                let (known, t) = (t.elem_known(), el);
                let el = match (known, &**t) {
                    (None, _) => self.shown(t, to),
                    (Some(k), Ty::Null(_, n)) => format!("{} | {}", k.shown(" | "), n.name()),
                    (Some(k), _) => k.shown(" | "),
                };
                let list = list_name(&el);
                if seal.readonly() {
                    format!("readonly {list}")
                } else {
                    list
                }
            }
            Ty::Null(t, n) if matches!(**t, Ty::Fn(_)) => {
                format!("({}) | {}", self.shown(t, to), n.name())
            }
            Ty::Null(t, n) => format!("{} | {}", self.shown(t, to), n.name()),
            Ty::Res(i) if to == Reader::Host => self.resources[*i].host_name.clone(),
            Ty::Res(i) => self.resources[*i].name.clone(),
            Ty::Lits(i) => self.lits_name(*i),
            Ty::Is(b) => b.to_string(),
            Ty::Method(k) => self.signature_shown(*k, ": ", to),
            Ty::Fn(k) => {
                let k = &if to == Reader::Host {
                    self.bare_fn(*k)
                } else {
                    *k
                };
                self.signature_shown(*k, " => ", to)
            }
        }
    }

    fn signature_shown(&self, k: usize, then: &str, to: Reader) -> String {
        let f = &self.fns[k];
        let one = |(i, t)| {
            let more = if f.rest && i + 1 == f.params.len() {
                "..."
            } else {
                ""
            };
            match to {
                Reader::Host => format!("{more}{}: {}", param_name(i), self.shown(t, to)),
                Reader::Program => format!("{more}{}", self.shown(t, to)),
            }
        };
        let params: Vec<String> = f.params.iter().enumerate().map(one).collect();
        let (params, ret) = (params.join(", "), self.shown(&f.ret, to));
        if f.asy {
            format!("({params}){then}Promise<{ret}>")
        } else {
            format!("({params}){then}{ret}")
        }
    }

    fn spot_name(&self, s: &Spot) -> String {
        match &s.known {
            Some(k) => k.shown(" | "),
            None => self.name(&s.ty),
        }
    }

    pub(crate) fn fn_index(&mut self, f: FnSig) -> usize {
        if let Some(k) = self.fns_at.get(&f) {
            return *k;
        }
        let f = Rc::new(f);
        let bare = FnSig {
            params: f.params.iter().map(|t| self.bare(t)).collect(),
            rest: f.rest,
            ret: self.bare(&f.ret),
            asy: f.asy,
        };
        let at = if bare == *f {
            self.fns.len()
        } else {
            self.fn_index(bare)
        };
        self.fns.push(Rc::clone(&f));
        self.bare_fns.push(at);
        self.fns_at.insert(f, self.fns.len() - 1);
        self.fns.len() - 1
    }

    pub(crate) fn bare_fn(&self, k: usize) -> usize {
        self.bare_fns[k]
    }

    pub(crate) fn bare(&self, t: &Ty) -> Ty {
        match t.plain() {
            Ty::Fn(k) => Ty::Fn(self.bare_fn(k)),
            Ty::Method(k) => Ty::Method(self.bare_fn(k)),
            Ty::Nums(n, _) => Ty::Num(n),
            Ty::Forms(_) => Ty::Str,
            Ty::Array(el, seal, elems) => Ty::Array(Box::new(self.bare(&el)), seal, elems),
            Ty::Null(t, n) => Ty::Null(Box::new(self.bare(&t)), n),
            t => t,
        }
    }

    pub(crate) fn union_holds(&mut self, u: usize, all: Vec<usize>) {
        for i in &all {
            let by = self.held_by.entry(self.whole(*i)).or_default();
            by.retain(|v| *v != u);
            by.push(u);
        }
        Rc::make_mut(&mut self.unions[u]).variants = all;
    }

    pub(crate) fn unions_with(&self, st: usize) -> Vec<usize> {
        let by = self.held_by.get(&st).into_iter().flatten().copied();
        let holds = |u: &usize| {
            let def = self.unions.get(*u);
            def.is_some_and(|d| d.variants.iter().any(|v| self.whole(*v) == st))
        };
        let mut all: Vec<usize> = by.filter(holds).collect();
        all.sort_unstable();
        all
    }

    pub(crate) fn class_of(&self, t: &Ty) -> Option<usize> {
        match t {
            Ty::Struct(i, _) => self.structs[*i].cls,
            _ => None,
        }
    }

    pub(crate) fn bases(&self, class: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(class), |c| self.classes[*c].base)
    }

    pub(crate) fn derives(&self, class: usize, from: usize) -> bool {
        self.bases(class).any(|c| c == from)
    }

    pub(crate) fn made_from(&self, class: usize) -> Vec<usize> {
        let all = 0..self.classes.len();
        all.filter(|c| self.derives(*c, class))
            .map(|c| self.classes[c].st)
            .collect()
    }

    pub(crate) fn error_class(&self, t: &Ty) -> Option<usize> {
        self.class_of(t).filter(|c| self.derives(*c, self.error))
    }

    pub(crate) fn both_errors(&self, a: &Ty, b: &Ty) -> Option<usize> {
        let (a, b) = (self.error_class(a)?, self.error_class(b)?);
        self.bases(a).find(|c| self.derives(b, *c))
    }

    pub(crate) fn tuple(&self, t: &Ty) -> Option<(usize, Ro)> {
        match t {
            Ty::Struct(i, r) if self.structs[*i].shape == Shape::Tuple => Some((*i, *r)),
            _ => None,
        }
    }

    pub(crate) fn told_by_class(&self, u: usize) -> bool {
        self.unions[u].tag.is_empty() && self.unions[u].told.is_empty()
    }

    pub(crate) fn told_by_fields(&self, t: &Ty) -> bool {
        matches!(t, Ty::Union(u, _) | Ty::Cases(u, ..) if !self.unions[*u].told.is_empty())
    }

    pub(crate) fn plain_struct(&self, st: usize) -> bool {
        let def = &self.structs[st];
        def.cls.is_none() && def.shape == Shape::Object && def.own.is_none()
    }

    pub(crate) fn own(&self, t: &Ty) -> Option<Own> {
        match t {
            Ty::Struct(i, r) => self.own_at(*i, *r).filter(|own| !own.keyed()),
            _ => None,
        }
    }

    pub(crate) fn record(&self, t: &Ty) -> Option<Own> {
        match t {
            Ty::Struct(i, r) => self.own_at(*i, *r).filter(Own::keyed),
            _ => None,
        }
    }

    pub(crate) fn own_at(&self, st: usize, r: Ro) -> Option<Own> {
        let own = self.structs[st].own.as_deref()?;
        if r == Ro::Mut {
            return Some(own.clone());
        }
        Some(Own {
            kind: own.kind,
            args: own.args.iter().map(Ty::deep).collect(),
            seal: if r == Ro::Parts {
                own.seal
            } else {
                own.seal.held()
            },
        })
    }

    pub(crate) fn open(&self, t: &Ty) -> bool {
        match t {
            Ty::Open => true,
            Ty::Array(t, ..) | Ty::Null(t, _) => self.open(t),
            Ty::Mix(..) => self.parts(t).iter().any(|t| self.open(t)),
            Ty::Struct(..) if self.tuple(t).is_some() => self
                .members(t)
                .iter()
                .any(|i| self.fields(*i).iter().any(|(_, t)| self.open(t))),
            _ => false,
        }
    }

    pub(crate) fn flat(&self, fields: &[(String, Ty)]) -> bool {
        fields.iter().all(|(_, t)| t.deep() == *t)
    }

    pub(crate) fn fields(&self, st: usize) -> &[(String, Ty)] {
        if !self.untyped_arrows.is_empty() {
            let own = self.untyped_arrows.iter().filter(|((s, _), _)| *s == st);
            self.asked.borrow_mut().extend(own.map(|(_, func)| *func));
        }
        self.typed_fields(st)
    }

    fn typed_fields(&self, st: usize) -> &[(String, Ty)] {
        if let Some(func) = self.untyped.get(&st) {
            self.asked.borrow_mut().push(*func);
        }
        &self.structs[st].fields
    }

    pub(crate) fn field(&self, st: usize, i: usize) -> &(String, Ty) {
        if let Some(func) = self.untyped_arrows.get(&(st, i)) {
            self.asked.borrow_mut().push(*func);
        }
        let field = &self.structs[st].fields[i];
        if field.1 == Ty::Void {
            self.typed_fields(st);
        }
        field
    }

    pub(crate) fn field_named(&self, st: usize, name: &str) -> Option<usize> {
        let mut names = self.structs[st].fields.iter();
        names.position(|(n, _)| n == name)
    }

    pub(crate) fn left_out(&self, st: usize, i: usize) -> bool {
        self.structs[st].opt.get(i) == Some(&true)
    }

    pub(crate) fn type_of_field(&self, st: usize, name: &str) -> Option<&Ty> {
        Some(&self.field(st, self.field_named(st, name)?).1)
    }

    pub(crate) fn kind_of(&self, u: usize, v: usize) -> Option<Value> {
        let def = &self.unions[u];
        let st = def.variants[v];
        self.only_value(&self.fields(st)[self.field_named(st, &def.tag)?].1)
    }

    pub(crate) fn kind_shown(&self, u: usize, v: usize) -> String {
        self.kind_of(u, v).map_or_else(String::new, |k| k.shown())
    }

    pub(crate) fn only_value(&self, t: &Ty) -> Option<Value> {
        match t {
            Ty::Is(b) => Some(Value::Bool(*b)),
            Ty::Lits(i) => match &self.lits[*i].members[..] {
                [one] => Some(Value::Str(one.as_str().into())),
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn lit_set(&mut self, members: Vec<String>) -> usize {
        let at = self.lits_at.get(&members).copied();
        let held = |i: &usize| self.lits.get(*i).is_some_and(|s| s.members == members);
        if let Some(i) = at.filter(held) {
            return i;
        }
        self.lits_at.insert(members.clone(), self.lits.len());
        self.lits.push(LitSet {
            name: None,
            members,
        });
        self.lits.len() - 1
    }

    pub(crate) fn split_case(&mut self, whole: usize, tag: &str, value: &str) -> usize {
        let key = (whole, tag.to_owned(), value.to_owned());
        let set = self.lit_set(vec![value.to_owned()]);
        let part = |i: &usize| {
            let own = |s: &Rc<StructDef>| s.part_of == Some(whole);
            self.structs.get(*i).is_some_and(own)
                && self.type_of_field(*i, tag) == Some(&Ty::Lits(set))
        };
        if let Some(i) = self.split_at.get(&key).copied().filter(part) {
            return i;
        }
        let at = self.field_named(whole, tag).expect("the tag is a field");
        let mut def = StructDef::clone(&self.structs[whole]);
        def.fields[at].1 = Ty::Lits(set);
        def.part_of = Some(whole);
        self.structs.push(Rc::new(def));
        self.split_at.insert(key, self.structs.len() - 1);
        self.structs.len() - 1
    }

    pub(crate) fn name_lits(&mut self, t: &Ty, name: &str) {
        if let Ty::Lits(i) = t
            && self.lits[*i].name.is_none()
        {
            self.lits[*i].name = Some(name.to_owned());
        }
    }

    pub(crate) fn lits_name(&self, i: usize) -> String {
        match &self.lits[i].name {
            Some(n) => n.clone(),
            None => quoted(self.lits[i].members.iter(), " | "),
        }
    }

    pub(crate) fn lits_list(&self, i: usize) -> String {
        quoted(self.lits[i].members.iter(), ", ")
    }

    pub(crate) fn key_names(&self, keys: &Ty) -> Option<Vec<String>> {
        match keys {
            Ty::Lits(set) => Some(self.lits[*set].members.clone()),
            Ty::Nums(_, vals) => Some(vals.iter().map(|v| v.number().to_string()).collect()),
            _ => None,
        }
    }

    pub(crate) fn takes_key(&self, keys: &Ty, name: &str) -> bool {
        if let Ty::Forms(all) = keys {
            return all.takes(&name.into());
        }
        let names = self.key_names(keys);
        names.is_none_or(|all| all.iter().any(|n| n == name))
    }

    pub(crate) fn lit_index(&self, set: usize, text: &str) -> Option<usize> {
        self.lits[set].members.iter().position(|m| m == text)
    }

    pub(crate) fn lits_fit(&self, from: usize, to: usize) -> bool {
        from == to || self.lits_extra(from, to).is_none()
    }

    pub(crate) fn lits_extra(&self, from: usize, to: usize) -> Option<&str> {
        self.lits[from]
            .members
            .iter()
            .find(|m| !self.lits[to].members.contains(m))
            .map(String::as_str)
    }
}
