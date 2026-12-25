use crate::known::Value;
use crate::types::Ty;
use crate::typetab::Types;
use crate::wit::{FuncType, Tag, Wit};

impl Types {
    pub(crate) fn wit(&self, t: &Ty) -> Option<Wit> {
        Some(match t {
            Ty::Void | Ty::NullLit | Ty::Never | Ty::Is(_) | Ty::Unknown => return None,
            Ty::Num(n) => n.wit(),
            Ty::Bool => Wit::Bool,
            Ty::Str => Wit::String,
            Ty::Array(el, ..) => Wit::List(Box::new(self.wit(el)?)),
            Ty::Null(x, _) => Wit::Option(Box::new(self.wit(x)?)),
            Ty::Struct(i, _) => Wit::Record(
                self.structs[*i]
                    .fields
                    .iter()
                    .map(|(n, f)| Some((n.clone(), self.wit(f)?)))
                    .collect::<Option<_>>()?,
            ),
            Ty::Res(i) => Wit::Handle(self.resources[*i].name.clone()),
            Ty::Lits(i) => Wit::Enum(self.lits_name(*i), self.lits[*i].members.clone()),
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
                Value::Num(_) => return None,
            };
            let own = self.fields(*st).iter().filter(|(n, _)| *n != def.tag);
            let fields = own.map(|(n, f)| Some((n.clone(), self.wit(f)?)));
            cases.push((kind, fields.collect::<Option<_>>()?));
        }
        let tag = Tag {
            field: def.tag.clone(),
            bools,
        };
        Some(Wit::Tagged(def.name.clone(), tag, cases))
    }
}
