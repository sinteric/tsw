use crate::known::Value;
use crate::types::Ty;
use crate::typetab::Types;
use crate::wit::{Field, FuncType, Tag, Wit};

impl Types {
    pub(crate) fn wit(&self, t: &Ty) -> Option<Wit> {
        Some(match t {
            Ty::Void | Ty::NullLit | Ty::Never | Ty::Is(_) | Ty::Unknown | Ty::Open => return None,
            Ty::Num(n) => n.wit(),
            Ty::Bool => Wit::Bool,
            Ty::Str => Wit::String,
            Ty::Array(el, ..) => Wit::List(Box::new(self.wit(el)?)),
            Ty::Null(x, _) => Wit::Option(Box::new(self.wit(x)?)),
            Ty::Struct(..) if self.own(t).is_some() || self.tuple(t).is_some() => return None,
            Ty::Struct(i, _) => Wit::Record(self.wit_fields(*i, None)?),
            Ty::Res(i) => Wit::Handle(self.resources[*i].host_name.clone()),
            Ty::Lits(i) => Wit::Enum(self.lits[*i].name.clone(), self.lits[*i].members.clone()),
            Ty::Union(u, _) | Ty::Cases(u, _, _) => self.wit_union(*u)?,
            Ty::Dec => Wit::Decimal,
            Ty::Places => Wit::Places,
            Ty::Fn(k) => {
                let f = &self.fns[*k];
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

    pub(crate) fn wit_field(&self, name: &str, t: &Ty, optional: bool) -> Option<Field> {
        Some(match t {
            Ty::Null(x, _) if optional => Field::optional(name, self.wit(x)?),
            _ => Field::new(name, self.wit(t)?),
        })
    }

    fn wit_fields(&self, st: usize, tag: Option<&str>) -> Option<Vec<Field>> {
        let def = &self.structs[st];
        let own = def.fields.iter().zip(&def.opt);
        own.filter(|((n, _), _)| Some(n.as_str()) != tag)
            .map(|((n, f), opt)| self.wit_field(n, f, *opt))
            .collect()
    }

    fn wit_union(&self, u: usize) -> Option<Wit> {
        let def = &self.unions[u];
        let mut bools = false;
        let mut cases = vec![];
        for (v, st) in def.variants.iter().enumerate() {
            let kind = match self.kind_of(u, v)? {
                Value::Str(s) => s.to_string(),
                Value::Bool(b) => {
                    bools = true;
                    b.to_string()
                }
                Value::Num(_) | Value::Regex(..) => return None,
            };
            cases.push((kind, self.wit_fields(*st, Some(&def.tag))?));
        }
        let tag = Tag {
            field: def.tag.clone(),
            bools,
        };
        let name = (!def.in_place).then(|| def.name.clone());
        Some(Wit::Tagged(name, tag, cases))
    }
}
