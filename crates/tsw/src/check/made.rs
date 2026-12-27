use oxc_ast::ast::{BinaryExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::library::DATES;
use crate::mixes::Sort;
use crate::syntax::unparen;
use crate::types::{Ro, Ty};
use crate::typetab::Types;

use super::cond::Test;
use super::tries::CLASSES_ONLY;
use super::{C, Check, fail};

pub(crate) struct Maker<'s> {
    name: &'s str,
    class: Option<usize>,
    date: Option<Ty>,
}

impl Types {
    pub(crate) fn told_by_maker(&self, t: &Ty) -> bool {
        match t.there() {
            Ty::Mix(..) => true,
            Ty::Union(u, _) | Ty::Cases(u, ..) => self.unions[*u].tag.is_empty(),
            Ty::Struct(st, _) => self.structs[*st].cls.is_none() && self.made_name(*st).is_some(),
            Ty::Res(_) => true,
            _ => false,
        }
    }

    fn made(&self, t: &Ty, by: &Maker<'_>, kept: bool) -> Ty {
        self.only(t, &|part| match part {
            Some(Ty::Made) if kept => {
                let class = by.class.map(|c| Ty::Struct(self.classes[c].st, Ro::Mut));
                let made = class.or_else(|| by.date.clone());
                made.filter(|t| self.assignable(t, &Ty::Made))
            }
            Some(Ty::Made) => Some(Ty::Made),
            Some(t) if self.sort(t) == Some(Sort::Object) => {
                Some(self.members_made(t, by, kept)).filter(|t| *t != Ty::Never)
            }
            Some(t @ Ty::Res(r)) => (self.host_class(*r) == by.name && by.class.is_none())
                .eq(&kept)
                .then(|| t.clone()),
            part if kept => part.and(None),
            part => Some(part.cloned().unwrap_or(Ty::NullLit)),
        })
    }

    fn members_made(&self, t: &Ty, by: &Maker<'_>, kept: bool) -> Ty {
        let ro = match t {
            Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r,
            _ => Ro::Mut,
        };
        let within = |st: &usize| match (self.structs[*st].cls, by.class) {
            (Some(own), Some(class)) => self.derives(own, class),
            _ => self.made_name(*st) == Some(by.name),
        };
        let all = self.members(t);
        let left: Vec<usize> = all
            .iter()
            .copied()
            .filter(|st| within(st) == kept)
            .collect();
        if !kept || !left.is_empty() {
            return self.members_of(t, &left, ro);
        }
        let Some(class) = by.class else {
            return Ty::Never;
        };
        let made = Ty::Struct(self.classes[class].st, ro);
        let fits = |st: &usize| match self.structs[*st].cls {
            Some(own) => self.derives(class, own),
            None => self.assignable(&made, &Ty::Struct(*st, ro)),
        };
        if all.iter().any(fits) {
            made
        } else {
            Ty::Never
        }
    }

    fn members_of(&self, t: &Ty, left: &[usize], ro: Ro) -> Ty {
        match t {
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                let all = self.unions[*u].variants.iter().enumerate();
                let kept: Vec<usize> = all
                    .filter(|(_, st)| left.contains(st))
                    .map(|(v, _)| v)
                    .collect();
                self.of_cases(*u, &kept, ro)
            }
            _ if left.is_empty() => Ty::Never,
            t => t.clone(),
        }
    }
}

impl<'s> Check<'s> {
    fn maker(&mut self, e: &'s Expression<'s>) -> C<Option<Maker<'s>>> {
        let name = match unparen(e) {
            Expression::Identifier(id) if self.lookup(id)?.is_none() => id.name.as_str(),
            Expression::StaticMemberExpression(m) if self.is_temporal(&m.object)? => {
                m.property.name.as_str()
            }
            _ => return Ok(None),
        };
        let class = self.error_named(name).or_else(|| self.class_at_name(name));
        let date = match class {
            None if DATES.contains(&name) => Some(self.date_type(name)),
            _ => None,
        };
        Ok(Some(Maker { name, class, date }))
    }

    pub(crate) fn made_test(&mut self, b: &'s BinaryExpression<'s>, x: Expr, own: &Ty) -> C<Test> {
        let Some(by) = self.maker(&b.right)? else {
            return fail(
                b.right.span(),
                CLASSES_ONLY,
                "the right side of `instanceof` is the name of a class",
            );
        };
        let (is, not) = (
            self.t.made(&x.ty, &by, true),
            self.t.made(&x.ty, &by, false),
        );
        if is == Ty::Never || not == Ty::Never {
            self.always_made(&x.ty, by.name, is != Ty::Never, b.span)?;
        }
        let not = self.t.left_of(own, not);
        self.kind_test(&b.left, x, (is, not), true, b.span)
    }

    fn always_made(&self, t: &Ty, name: &str, yes: bool, span: Span) -> C<()> {
        if self.in_instance() {
            return Ok(());
        }
        let always = if yes { "always" } else { "never" };
        fail(
            span,
            CLASSES_ONLY,
            format!(
                "this is {always} true: {} is {always} made from `{name}`",
                self.name(t)
            ),
        )
    }
}
