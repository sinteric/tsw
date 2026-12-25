use crate::known::{Known, Value};
use crate::types::Ty;

use super::Check;
use super::flow::Fact;

#[derive(Default)]
pub(crate) struct Held {
    ty: Option<Ty>,
    old: Option<Known>,
    new: Option<Known>,
    any: bool,
}

fn more(all: Option<Known>, k: Known) -> Known {
    match all {
        Some(all) => all.or(&k),
        None => k,
    }
}

fn bools(k: &Known) -> bool {
    matches!(k.vals.first(), Some(Value::Bool(_)))
}

impl Held {
    pub(crate) fn add(&mut self, c: &Check<'_>, f: Fact) {
        self.ty = match self.ty.take() {
            Some(t) => c.wider_ty(&t, &f.ty).or(Some(t)),
            None => Some(f.ty),
        };
        match f.known {
            None => self.any = true,
            Some(k) if k.is_empty() => {}
            Some(k) if k.fresh => self.new = Some(more(self.new.take(), k)),
            Some(k) => self.old = Some(more(self.old.take(), k)),
        }
    }

    pub(crate) fn all(self, c: &Check<'_>, el: Fact) -> Fact {
        let ty = self.ty.unwrap_or(el.ty);
        let known = match (self.old, self.new) {
            _ if self.any => None,
            (old, None) => old,
            (Some(old), Some(new)) if new.within(&old) => Some(old),
            (Some(old), Some(new)) if bools(&old) => Some(old.or(&new)),
            _ => None,
        };
        let known = known.filter(|k| !c.every_value(&ty, k));
        Fact { ty, known }
    }
}
