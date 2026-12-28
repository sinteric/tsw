use oxc_ast::ast::{BinaryExpression, Expression};
use oxc_span::GetSpan;

use crate::apart::{Has, in_every_object};
use crate::ir::Expr;
use crate::syntax::unparen;
use crate::telling::Doubled;
use crate::types::{Ro, Ty};

use super::cond::Test;
use super::{C, Check, fail, fail_fix};

pub(super) const IN_RULE: &str = "in-asks-a-member";
const DOUBLE_RULE: &str = "one-member-at-a-time";

impl<'s> Check<'s> {
    pub(crate) fn field_value_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Expr> {
        let Test { x, yes, no } = self.field_test(b)?;
        self.f().flow = self.join(yes, no);
        Ok(x)
    }

    pub(crate) fn field_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Test> {
        let name = match unparen(&b.left) {
            Expression::StringLiteral(s) => s.value.as_str(),
            _ => None,
        };
        let (x, own) = self.typeof_arg(&b.right)?;
        let name = match name {
            Some(name) if self.t.record(x.ty.there()).is_none() => name,
            _ => return self.in_record(b, &x),
        };
        if in_every_object(name) {
            return fail(
                b.span,
                IN_RULE,
                format!("every object has `{name}`, so this is always true"),
            );
        }
        if x.ty.nil().is_some() {
            return fail(
                b.right.span(),
                IN_RULE,
                format!(
                    "this is {}: ask first whether it is there, `x != null && \"{name}\" in x`",
                    self.name(&x.ty)
                ),
            );
        }
        let members = self.t.members(&x.ty);
        let told = match &x.ty {
            Ty::Union(u, _) | Ty::Cases(u, ..) => self.t.unions[*u].told.iter().any(|n| n == name),
            Ty::Struct(st, _) => self.in_instance() && self.t.plain_struct(*st),
            _ => false,
        };
        let has: Vec<Has> = members
            .iter()
            .map(|st| self.t.has_field(*st, name))
            .collect();
        if !told || !self.in_instance() && has.iter().all(|h| *h == has[0]) {
            return self.not_asked(&x, name, b);
        }
        let ro = match x.ty {
            Ty::Struct(_, ro) | Ty::Union(_, ro) | Ty::Cases(_, _, ro) => ro,
            _ => Ro::Mut,
        };
        let part = |want: Has| {
            let all = members.iter().zip(&has).filter(|(_, h)| **h == want);
            let left: Vec<usize> = all.map(|(st, _)| *st).collect();
            self.t.members_of(&x.ty, &left, ro)
        };
        let (is, not) = (part(Has::Always), part(Has::Never));
        let not = self.t.left_of(&own, not);
        self.kind_test(&b.right, x, (is, not), true, b.span)
    }

    fn in_record<T>(&self, b: &BinaryExpression<'_>, x: &Expr) -> C<T> {
        if self.t.record(x.ty.there()).is_some() {
            let (key, on) = (self.text(b.left.span()), self.text(b.right.span()));
            return fail_fix(
                b.span,
                "known-operator",
                "`in` is for the members of a union: ask a `Record` with `Object.hasOwn(record, key)`",
                Some((b.span, format!("Object.hasOwn({on}, {key})"))),
            );
        }
        fail(
            b.left.span(),
            IN_RULE,
            "the left side of `in` is the name of a field, written as a text: `\"and\" in x`",
        )
    }

    fn not_asked<T>(&self, x: &Expr, name: &str, b: &BinaryExpression<'_>) -> C<T> {
        let whole = self.name(&x.ty);
        let members = self.t.members(&x.ty);
        let has = |want: Has| members.iter().any(|st| self.t.has_field(*st, name) == want);
        if has(Has::Maybe) {
            let value = format!("{}.{name} != null", self.text(b.right.span()));
            return fail_fix(
                b.span,
                IN_RULE,
                format!(
                    "`{name}` may be left out in {whole}, so having it does not say which object this is: ask for its value, `{value}`"
                ),
                Some((b.span, value)),
            );
        }
        let why = match &x.ty {
            _ if members.is_empty() => {
                format!("`in` asks an object that is one of several, and this is {whole}")
            }
            _ if !has(Has::Always) => format!("{whole} has no field `{name}`"),
            _ if !has(Has::Never) => {
                format!("{whole} always has `{name}`, so this is always true")
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                format!(
                    "{whole} is told apart another way: {}",
                    self.t.how_to_tell(*u)
                )
            }
            _ => format!("`in` asks an object that is one of several, and this is {whole}"),
        };
        fail(b.span, IN_RULE, why)
    }

    pub(crate) fn doubled(&mut self, d: &Doubled) {
        let own = self.name(&Ty::Struct(d.of, Ro::Mut));
        let made = self.name(&Ty::Struct(d.made, Ro::Mut));
        let from = match d.came {
            Some(at) if d.of != d.made => {
                format!(" may be the {made} of {}, which", self.at(at, d.span.start))
            }
            Some(at) => format!(
                " may hold what it got at {}, which",
                self.at(at, d.span.start)
            ),
            None => String::new(),
        };
        let what = format!(
            "this {own}{from} also has `{}`, which tells another member of {} apart",
            d.also, self.t.unions[d.union].name
        );
        let told: C<()> = fail(
            d.span,
            DOUBLE_RULE,
            format!("{what}: write a new object here with the fields of one member"),
        );
        self.told(told);
    }
}
