use oxc_span::Span;

use crate::ir::{Expr, Kind};
use crate::types::Ty;

use super::{C, Check};

impl Check<'_> {
    pub(super) fn by_kind(&mut self, on: Expr, name: &str, span: Span) -> C<Result<Expr, Expr>> {
        let Some((arms, met)) = self.types_by_kind(&on.ty, name, span) else {
            return Ok(Err(on));
        };
        self.private_ok(&on.ty, name, span)?;
        let (Ty::Union(u, _) | Ty::Cases(u, ..)) = on.ty else {
            unreachable!("only a union has members")
        };
        let tag = self.t.unions[u].tag.clone();
        let (i, ty) = self.field(&on.ty, &tag, span)?;
        let at = self.new_local(on.ty.clone());
        let whole = (on.ty.clone(), on.span);
        let held = || Box::new(Expr::new(Kind::Local(at), whole.0.clone(), whole.1));
        let key = Expr::new(Kind::Field(held(), i), ty, span);
        let arms = arms.into_iter().map(|(k, one, i, ty)| {
            let one = Expr::new(Kind::Narrow(held(), false), one, span);
            (k, Expr::new(Kind::Field(Box::new(one), i), ty, span))
        });
        let arms = arms.collect();
        Ok(Ok(self.keyed_value((on, at), key, (arms, met), span)))
    }

    fn types_by_kind(&mut self, ot: &Ty, name: &str, span: Span) -> Option<(Vec<Arm>, Ty)> {
        let (Ty::Union(u, ro) | Ty::Cases(u, _, ro)) = *ot else {
            return None;
        };
        let tag = self.t.unions[u].tag.clone();
        if tag.is_empty() || self.field(ot, name, span).is_ok() {
            return None;
        }
        let (_, kinds) = self.field(ot, &tag, span).ok()?;
        let mut arms = vec![];
        let mut met: Option<Ty> = None;
        for st in self.t.members(ot) {
            let one = Ty::Struct(st, ro);
            let (i, ty) = self.field(&one, name, span).ok()?;
            if matches!(ty, Ty::Void | Ty::Method(_)) {
                return None;
            }
            let own = ty.clone().value();
            met = Some(match met {
                Some(was) => self.both_types(&was, &own)?,
                None => own,
            });
            for k in self.tag_places(st, &tag, &kinds)? {
                arms.push((k, one.clone(), i, ty.clone()));
            }
        }
        Some((arms, met?))
    }

    fn tag_places(&self, st: usize, tag: &str, kinds: &Ty) -> Option<Vec<usize>> {
        match (self.t.type_of_field(st, tag)?, kinds) {
            (Ty::Is(b), Ty::Bool) => Some(vec![usize::from(*b)]),
            (Ty::Lits(_), Ty::Lits(set)) => {
                let names = self.tag_names(st, tag);
                names.iter().map(|n| self.t.lit_index(*set, n)).collect()
            }
            _ => None,
        }
    }
}

type Arm = (usize, Ty, usize, Ty);
