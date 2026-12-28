use std::cell::RefCell;
use std::collections::HashMap;

use crate::files::unsealed;
use crate::kinds::{Kind, Kinds};
use crate::known::Value;
use crate::types::{Own, Ro, Ty};
use crate::typetab::Types;
use crate::wit::{Choices, DateKind, Field, FuncType, MapKind, Tag, Wit};

struct Making<'t> {
    t: &'t Types,
    kept: Option<&'t RefCell<Wits>>,
    defs: Vec<Wit>,
    at: HashMap<Ty, u32>,
}

pub(crate) type Wits = HashMap<Ty, Option<Wit>>;

impl Types {
    pub(crate) fn wit(&self, t: &Ty) -> Option<Wit> {
        self.making(None).root(t)
    }

    pub(crate) fn final_wit(&self, t: &Ty) -> Option<Wit> {
        let t = t.plain();
        let known = self.wits.borrow().get(&t).cloned();
        known.unwrap_or_else(|| self.making(Some(&self.wits)).root(&t))
    }

    pub(crate) fn is_tree(&self, t: &Ty) -> bool {
        matches!(
            t,
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Mix(_)
        ) && matches!(self.final_wit(t), Some(Wit::Tree(_)))
    }

    fn making<'t>(&'t self, kept: Option<&'t RefCell<Wits>>) -> Making<'t> {
        Making {
            t: self,
            kept,
            defs: vec![],
            at: HashMap::new(),
        }
    }

    pub(crate) fn told_across(&self, t: &Ty) -> Vec<Ty> {
        let mut all = vec![];
        for part in self.parts(t) {
            match &part {
                Ty::Union(u, _) | Ty::Cases(u, ..) if self.unions[*u].tag.is_empty() => {
                    let made = self.unions[*u].variants.iter();
                    all.extend(made.map(|st| Ty::Struct(*st, Ro::Mut)));
                }
                _ => all.push(part),
            }
        }
        all
    }

    fn kinds_across(&self, t: &Ty) -> bool {
        match t {
            Ty::Mix(_) => true,
            Ty::Union(u, _) | Ty::Cases(u, ..) => self.unions[*u].tag.is_empty(),
            _ => false,
        }
    }

    pub(crate) fn arms_across(&self, t: &Ty) -> Option<Vec<Ty>> {
        if !self.kinds_across(t) {
            return None;
        }
        let all = self.told_across(t).into_iter();
        let mut all: Vec<(Ty, Option<Wit>)> =
            all.map(|t| (t.clone(), self.final_wit(&t))).collect();
        all.sort_by_cached_key(|(_, w)| {
            let kind = w.as_ref().and_then(|w| Kind::of(w, &[]));
            kind.map(Kind::place)
        });
        Some(all.into_iter().map(|(t, _)| t).collect())
    }
}

impl Making<'_> {
    fn root(mut self, t: &Ty) -> Option<Wit> {
        let made = self.wit(t);
        let Some(kept) = self.kept else {
            return made?.with_defs(&self.defs);
        };
        let made = match made {
            Some(w) => {
                let Self { defs, at, .. } = self;
                let mut defs = defs;
                defs.push(Wit::List(Box::new(w)));
                let mut all = Wit::close_all(&defs)?;
                let Some(Wit::List(whole)) = all.pop() else {
                    return None;
                };
                let mut kept = kept.borrow_mut();
                for (t, i) in at {
                    kept.insert(t, Some(all[i as usize].clone()));
                }
                Some(*whole)
            }
            None => None,
        };
        kept.borrow_mut().insert(t.clone(), made.clone());
        made
    }

    fn body(&mut self, key: Ty, make: impl FnOnce(&mut Self) -> Option<Wit>) -> Option<Wit> {
        if let Some(kept) = self.kept
            && let Some(known) = kept.borrow().get(&key)
        {
            return known.clone();
        }
        if let Some(at) = self.at.get(&key) {
            return Some(Wit::Node(*at));
        }
        let at = self.defs.len();
        self.defs.push(Wit::Record(vec![]));
        self.at.insert(key, at as u32);
        self.defs[at] = make(self)?;
        Some(Wit::Node(at as u32))
    }

    fn wit(&mut self, t: &Ty) -> Option<Wit> {
        Some(match t {
            Ty::Void
            | Ty::NullLit
            | Ty::Is(_)
            | Ty::Unknown
            | Ty::Made
            | Ty::Param(_)
            | Ty::Open
            | Ty::Method(_) => return None,
            Ty::Never => Wit::Never,
            Ty::Num(n) => n.wit(),
            Ty::Nums(n, vals) => {
                Wit::Choice(Choices::new(&n.wit(), vals.iter().map(Value::number))?)
            }
            Ty::Bool => Wit::Bool,
            Ty::Str => Wit::String,
            Ty::Forms(all) => Wit::Form(all.clone()),
            Ty::Array(el, ..) => Wit::List(Box::new(self.wit(el)?)),
            Ty::Null(x, _) => Wit::Option(Box::new(self.wit(x)?)),
            Ty::Struct(i, _) if let Some(own) = &self.t.structs[*i].own => self.wit_own(own)?,
            Ty::Struct(i, _) => {
                let tuple = self.t.tuple(t).is_some();
                self.body(Ty::Struct(*i, Ro::Mut), |m| {
                    if tuple {
                        let parts = m.t.fields(*i).iter().map(|(_, t)| m.wit(t));
                        return Some(Wit::Tuple(parts.collect::<Option<_>>()?));
                    }
                    m.wit_fields(*i, None).map(Wit::Record)
                })?
            }
            Ty::Res(i) => Wit::Handle(unsealed(&self.t.resources[*i].host_name)),
            Ty::Lits(i) => Wit::Enum(
                self.t.lits[*i].name.as_deref().map(unsealed),
                self.t.lits[*i].members.clone(),
            ),
            t if self.t.kinds_across(t) => {
                let key = match t {
                    Ty::Union(u, _) | Ty::Cases(u, ..) => Ty::Union(*u, Ro::Mut),
                    t => t.plain(),
                };
                self.body(key, |m| {
                    let all = m.t.told_across(t);
                    let all: Option<Vec<Wit>> = all.iter().map(|t| m.wit(t)).collect();
                    Some(Wit::Union(Kinds::new(all?)))
                })?
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                self.body(Ty::Union(*u, Ro::Mut), |m| m.wit_union(*u))?
            }
            Ty::Mix(_) => unreachable!("a union of kinds crosses as its kinds"),
            Ty::Dec => Wit::Decimal,
            Ty::Places => Wit::Places,
            Ty::Fn(k) => {
                let f = &self.t.fns[*k];
                Wit::Func(Box::new(FuncType::new(
                    f.params
                        .iter()
                        .map(|t| self.wit(t))
                        .collect::<Option<_>>()?,
                    self.wit(&f.ret),
                    f.asy,
                )))
            }
        })
    }

    fn wit_own(&mut self, own: &Own) -> Option<Wit> {
        let kind = match own.family() {
            "Set" => return Some(Wit::Set(Box::new(self.wit(&own.args[0])?))),
            "Map" => MapKind::Map,
            "Record" | "Keyed" => MapKind::Record,
            "Partial" => MapKind::Partial,
            name => return DateKind::named(name).map(Wit::Date),
        };
        let [k, v] = [&own.args[0], &own.args[1]].map(|t| self.wit(t));
        Some(Wit::Map(kind, Box::new(k?), Box::new(v?)))
    }

    fn wit_field(&mut self, name: &str, t: &Ty, optional: bool) -> Option<Field> {
        Some(match t {
            Ty::Null(x, _) if optional => Field::optional(name, self.wit(x)?),
            _ => Field::new(name, self.wit(t)?),
        })
    }

    fn wit_fields(&mut self, st: usize, tag: Option<&str>) -> Option<Vec<Field>> {
        let def = &self.t.structs[st];
        let own = def.fields.iter().zip(&def.opt);
        own.filter(|((n, _), _)| Some(n.as_str()) != tag)
            .map(|((n, f), opt)| self.wit_field(n, f, *opt))
            .collect()
    }

    fn wit_union(&mut self, u: usize) -> Option<Wit> {
        let def = &self.t.unions[u];
        let mut bools = false;
        let mut cases = vec![];
        for (v, st) in def.variants.iter().enumerate() {
            let kind = match self.t.kind_of(u, v)? {
                Value::Str(s) => s.to_string(),
                Value::Bool(b) => {
                    bools = true;
                    b.to_string()
                }
                Value::Num(_) | Value::Form(_) | Value::Regex(..) => return None,
            };
            cases.push((kind, self.wit_fields(*st, Some(&def.tag))?));
        }
        let tag = Tag {
            field: def.tag.clone(),
            bools,
        };
        let name = (!def.in_place).then(|| unsealed(&def.name));
        Some(Wit::Tagged(name, tag, cases))
    }
}
