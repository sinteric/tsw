use oxc_ast::ast::{CallExpression, TSTemplateLiteralType, TemplateElement};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::known::{Known, Value};
use crate::textform::{Hole, TextForm, TextForms};
use crate::types::{Num, Ty};

use super::calls::Counted;
use super::constant::text_of;
use super::flow::Fact;
use super::resolve::LONE;
use super::{C, Check, fail};

const RULE: &str = "text-types";
const MOST: usize = 1000;

pub(crate) fn quasi<'q>(q: &'q TemplateElement<'_>) -> C<&'q str> {
    let Some(cooked) = q.value.cooked.as_ref() else {
        return fail(
            q.span,
            "whole-characters",
            "this template has an invalid escape",
        );
    };
    match cooked.as_str() {
        Some(text) => Ok(text),
        None => fail(q.span, "whole-characters", LONE),
    }
}

fn joined(starts: &[TextForm], ends: &[TextForm]) -> Option<Vec<TextForm>> {
    let few = starts.len() * ends.len() <= MOST;
    let one = |a: &TextForm| ends.iter().map(|b| a.clone().then(b)).collect::<Vec<_>>();
    few.then(|| starts.iter().flat_map(one).collect())
}

fn hole_of(n: Num) -> Hole {
    match n.is_float() {
        true => Hole::Number,
        false => Hole::Whole,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn text_type(&mut self, t: &'s TSTemplateLiteralType<'s>) -> C<Ty> {
        let mut all = vec![TextForm::from("")];
        for (i, q) in t.quasis.iter().enumerate() {
            let text = TextForm::from(quasi(q)?);
            all = all.into_iter().map(|f| f.then(&text)).collect();
            let Some(part) = t.types.get(i) else {
                continue;
            };
            let own = self.resolve(part)?;
            let Some(own) = self.forms_of(&own).filter(|_| own.nil().is_none()) else {
                return self.no_text_part(&own, part.span());
            };
            let Some(made) = joined(&all, &own) else {
                return fail(
                    t.span,
                    RULE,
                    format!(
                        "this type stands for more than {MOST} forms: write `string` for a part of it"
                    ),
                );
            };
            all = made;
        }
        if all.iter().any(TextForm::too_long) {
            return fail(
                t.span,
                RULE,
                "this text type is too long: write `string` for a part of it",
            );
        }
        Ok(self.type_of_forms(all))
    }

    fn no_text_part(&self, t: &Ty, span: Span) -> C<Ty> {
        let any = match t {
            Ty::Param(_) => ", which may be any text here: write `string` for it",
            _ => "",
        };
        fail(
            span,
            RULE,
            format!(
                "a part of a text type is `string`, `number`, `i64`, `boolean`, a text type or a union of texts and numbers, not {}{any}",
                self.name(t)
            ),
        )
    }

    fn forms_of(&self, t: &Ty) -> Option<Vec<TextForm>> {
        Some(match t {
            Ty::Str => vec![Hole::Text.into()],
            Ty::Num(n @ (Num::I64 | Num::F64)) => vec![hole_of(*n).into()],
            Ty::Bool => vec!["true".into(), "false".into()],
            Ty::Is(b) => vec![text_of(&Value::Bool(*b)).as_str().into()],
            Ty::Forms(all) => all.forms().to_vec(),
            Ty::Lits(set) => {
                let members = self.t.lits[*set].members.iter();
                members.map(|m| m.as_str().into()).collect()
            }
            Ty::Nums(_, vals) => vals.iter().map(|v| text_of(v).as_str().into()).collect(),
            Ty::Mix(..) => {
                let parts = self.t.parts(t);
                let each: Option<Vec<_>> = parts.iter().map(|t| self.forms_of(t)).collect();
                each?.concat()
            }
            _ => return None,
        })
    }

    fn type_of_forms(&mut self, all: Vec<TextForm>) -> Ty {
        if all.iter().any(TextForm::any_text) {
            return Ty::Str;
        }
        if let Some(open) = TextForms::new(all.iter().cloned()) {
            return Ty::Forms(open);
        }
        let mut members: Vec<String> = vec![];
        for text in all.iter().filter_map(TextForm::literal) {
            if !members.iter().any(|m| m == text) {
                members.push(text.to_owned());
            }
        }
        Ty::Lits(self.t.lit_set(members))
    }

    pub(crate) fn form_call(
        &mut self,
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let text = self.expr(args[0], None)?;
        let written = c.type_arguments.as_deref().expect("its form is written");
        let form = self.resolve(&written.params[0])?;
        Ok(Expr::new(Kind::Is(Box::new(text), form), Ty::Bool, c.span))
    }

    pub(crate) fn takes_form(&self, want: &Ty) -> bool {
        let text = |t: &Ty| matches!(t, Ty::Lits(_) | Ty::Forms(_));
        self.t.parts(want.there()).iter().any(text)
    }

    pub(crate) fn part_forms(&self, x: &Expr) -> Vec<TextForm> {
        let any = || vec![Hole::Text.into()];
        if x.ty.nil().is_some() {
            return any();
        }
        let known = self.values(&Fact::of(x)).filter(|k| !k.is_empty());
        if let Some(k) = known {
            let one = |v: &Value| v.form().unwrap_or_else(|| text_of(v).as_str().into());
            return k.vals.iter().map(one).collect();
        }
        match &x.ty {
            Ty::Num(n) => vec![hole_of(*n).into()],
            t => self.forms_of(t).unwrap_or_else(any),
        }
    }

    pub(crate) fn known_form(&self, texts: &[&str], parts: &[Vec<TextForm>]) -> Option<Known> {
        let mut all = vec![TextForm::from("")];
        for (i, text) in texts.iter().enumerate() {
            all = joined(&all, &[(*text).into()])?;
            if let Some(part) = parts.get(i) {
                all = joined(&all, part)?;
            }
        }
        if all.iter().any(|f| f.any_text() || f.too_long()) {
            return None;
        }
        let all = TextForms::listed(all);
        let vals = all.forms().iter().map(Value::of_form).collect();
        Some(Known::of(vals, false))
    }

    pub(crate) fn fits_forms(&self, f: &Fact, want: &Ty) -> bool {
        let Ty::Forms(all) = want.there() else {
            return false;
        };
        let nil =
            f.ty.nil()
                .is_none_or(|n| want.nil().is_some_and(|m| n.fits(m)));
        let fits = |v: &Value| v.form().is_some_and(|f| all.takes(&f));
        let text = matches!(f.ty.there(), Ty::Str | Ty::Lits(_));
        let known = self.values(f).filter(|k| !k.is_empty());
        nil && text && known.is_some_and(|k| k.vals.iter().all(fits))
    }
}
