use crate::mixes::unfolded;
use crate::types::{Num, Ro, Ty};
use crate::typetab::Types;

impl Types {
    pub(crate) fn castable(&self, from: &Ty, to: &Ty) -> bool {
        if self.assignable(from, to) {
            return true;
        }
        let (from, to) = (&unfolded(from), &unfolded(to));
        match (from, to) {
            (Ty::Param(_), _) | (_, Ty::Param(_)) => self.rigid_castable(from, to),
            (Ty::Null(a, n), Ty::Null(b, m)) => n.fits(*m) && self.castable(a, b),
            (Ty::Null(a, _), b) => self.castable(a, b),
            (a, Ty::Null(b, _)) => self.castable(a, b),
            (a, Ty::Mix(all)) if all.iter().any(|b| self.told_list(a, b).is_some()) => false,
            (Ty::Mix(all), b) => all.iter().any(|a| self.castable(a, b)),
            (a, Ty::Mix(all)) => all.iter().any(|b| self.castable(a, b)),
            (Ty::Str, Ty::Lits(_) | Ty::Forms(_)) | (Ty::Bool, Ty::Is(_)) => true,
            (Ty::Forms(a), Ty::Forms(b)) => {
                let (a, b) = (a.forms(), b.forms());
                a.iter().any(|a| b.iter().any(|b| a.compares(b)))
            }
            (Ty::Forms(all), Ty::Lits(set)) | (Ty::Lits(set), Ty::Forms(all)) => {
                let mut own = self.lits[*set].members.iter();
                own.any(|m| all.takes(&(**m).into()))
            }
            (Ty::Lits(a), Ty::Lits(b)) => {
                let kept = &self.lits[*b].members;
                self.lits[*a].members.iter().any(|m| kept.contains(m))
            }
            (Ty::Num(n), Ty::Nums(m, _)) => n == m || *n == Num::F64,
            (Ty::Made, to) => self.found_in(to),
            (Ty::Nums(n, a), Ty::Nums(m, b)) => n == m && a.iter().any(|v| b.contains(v)),
            (from, to) => self.cast_members(from, to).is_some() || self.cast_class(from, to),
        }
    }

    fn found_in(&self, to: &Ty) -> bool {
        match self.record(to) {
            Some(own) => own.seal.readonly() && own.args[1] == Ty::Unknown,
            None => self.assignable(&to.told(), &Ty::Made),
        }
    }

    pub(crate) fn cast_members(&self, from: &Ty, to: &Ty) -> Option<Ty> {
        let (Ty::Union(u, ro) | Ty::Cases(u, _, ro)) = from else {
            return None;
        };
        let own = self.members(from);
        let fits = |st: usize| own.contains(&st) && self.assignable(&Ty::Struct(st, *ro), to);
        let kept = self.cases_of(*u, fits);
        (!kept.is_empty()).then(|| self.of_cases(*u, &kept, *ro))
    }

    fn cast_class(&self, from: &Ty, to: &Ty) -> bool {
        let Ty::Struct(st, ro) = to else { return false };
        let Some(class) = self.structs[*st].cls else {
            return false;
        };
        match from {
            Ty::Struct(own, was) => {
                let may_be = match self.structs[*own].cls {
                    Some(own) => self.derives(class, own),
                    None => self.plain_struct(*own) && self.assignable(to, from),
                };
                may_be && (*ro != Ro::Mut || *was == Ro::Mut)
            }
            _ => false,
        }
    }
}
