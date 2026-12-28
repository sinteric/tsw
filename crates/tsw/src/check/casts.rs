use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, TSAsExpression, TSSatisfiesExpression,
    TSTypeAssertion, UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Piece};
use crate::known::Known;
use crate::mixes::Sort;
use crate::syntax::unparen;
use crate::types::Ty;

use super::flow::Fact;
use super::frozen::const_inner;
use super::objlit::lasting;
use super::unknown::is_unknown;
use super::{C, Check, fail, fail_fix};

const RULE: &str = "as-checks-one-value";

fn takes_hint(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_)
        | Expression::TemplateLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::ArrayExpression(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::NewExpression(_)
        | Expression::CallExpression(_) => true,
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && takes_hint(&u.argument)
        }
        _ => false,
    }
}

fn spreads(e: &Expression<'_>) -> bool {
    let Expression::ArrayExpression(a) = unparen(e) else {
        return false;
    };
    let spread =
        |x: &ArrayExpressionElement<'_>| matches!(x, ArrayExpressionElement::SpreadElement(_));
    a.elements.iter().any(spread)
}

impl<'s> Check<'s> {
    pub(crate) fn cast(&mut self, a: &'s TSAsExpression<'s>) -> C<Expr> {
        let want = self.resolve(&a.type_annotation)?;
        if let Some(x) = self.texts_as(&a.expression, &want)? {
            return Ok(x);
        }
        if let Some(x) = self.whole_record(&a.expression, &want, a.span)? {
            return Ok(x);
        }
        if self.any_record(&a.expression, &want) {
            return Ok(Expr::new(Kind::Null, want, a.span));
        }
        let tuple = self.t.tuple(&want).is_some();
        let hint = takes_hint(&a.expression) && !(tuple && spreads(&a.expression));
        let x = self.expr(&a.expression, hint.then_some(&want))?;
        if tuple && matches!(x.ty, Ty::Array(..)) {
            return self.list_as_tuple(x, &want, a.span);
        }
        if self.t.told_list(&x.ty, &want).is_some() {
            self.only_read(&want, a.type_annotation.span())?;
            self.makes_told_list(&x.ty, &want, a.span)?;
            return Ok(self.cast_to(x, &want, a.span));
        }
        let Err(why) = self.goes_in(&x, &want, a.expression.span(), false) else {
            let x = self.as_lits(x, Some(&want));
            let x = self.convert(x, &want);
            let known = want.opened().1;
            return Ok(Expr { loose: false, ..x }.with(known));
        };
        if self.t.castable(&x.ty, &want) && self.may_be(&x, &want) {
            return Ok(self.cast_to(x, &want, a.span));
        }
        if self.was_unknown(&x) {
            let (at, to) = (a.expression.span(), a.type_annotation.span());
            self.cast_unknown(&x, &want, (at, to))?;
        }
        let sort = self.t.sort(x.ty.there());
        let inside = matches!(sort, Some(Sort::List | Sort::Object | Sort::Function));
        let unlike = self.t.sort(want.there()) != sort;
        if !inside || unlike || self.t.assignable(&x.ty.plain(), &want.plain()) {
            return Err(why);
        }
        fail(
            a.span,
            RULE,
            format!(
                "`as` looks at the value itself and not at what is inside it, so it cannot tell that {} is {}: check each part where it is used",
                self.name(&x.ty),
                self.name(&want)
            ),
        )
    }

    fn was_unknown(&self, x: &Expr) -> bool {
        is_unknown(&x.ty)
            || self.unknown_whole(&Fact::of(x))
            || self.t.parts(x.ty.there()).contains(&Ty::Made)
    }

    fn may_be(&self, x: &Expr, want: &Ty) -> bool {
        let own = self.values(&Fact::of(x));
        let all = self.values(&Fact::bare(want.there().clone()));
        match (own, all) {
            (Some(own), Some(all)) => own.meets(&all),
            _ => true,
        }
    }

    pub(crate) fn old_assertion(&self, a: &'s TSTypeAssertion<'s>) -> C<Expr> {
        let (x, t) = (
            self.text(a.expression.span()),
            self.text(a.type_annotation.span()),
        );
        fail_fix(
            a.span,
            "no-type-assertions",
            format!("`<{t}>{x}` is written `{x} as {t}`"),
            Some((a.span, format!("({x} as {t})"))),
        )
    }

    pub(crate) fn satisfies(&mut self, s: &'s TSSatisfiesExpression<'s>) -> C<Expr> {
        let want = self.result_type(&s.type_annotation)?;
        self.shown(&s.expression, &want)
    }

    fn shown(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        match unparen(e) {
            Expression::TSAsExpression(a) if const_inner(a).is_some() => {
                let x = self.assertion(a, Some(want))?;
                if self.numbered(want) {
                    return Ok(x);
                }
                self.meets(&Fact::of(&x), &want.deep(), e.span())?;
                Ok(x)
            }
            Expression::ObjectExpression(o) if self.asks_fields(want) => {
                let x = self.shown_object(o, want)?;
                if self.numbered(want) {
                    return Ok(x);
                }
                self.has_every(&x.ty, want, o.span)?;
                Ok(x)
            }
            Expression::ArrayExpression(a) => self.shown_list(a, want),
            _ => self.shown_value(e, want),
        }
    }

    fn is_shown(&self, x: &Expr, want: &Ty, span: Span) -> C<()> {
        if self.t.satisfied(&x.ty, want) {
            return Ok(());
        }
        if let (Ty::Fn(own), Ty::Fn(k)) = (&x.ty, want)
            && self.goes_through(&self.t.fns[*own], &self.t.fns[*k], None)
        {
            return Ok(());
        }
        self.goes_in(x, want, span, false)
    }

    fn asks_fields(&self, want: &Ty) -> bool {
        match want.there() {
            Ty::Struct(st, _) => {
                self.t.structs[*st].cls.is_none()
                    && (self.t.record(want).is_some() || self.t.own(want).is_none())
            }
            Ty::Union(..) | Ty::Cases(..) => true,
            _ => false,
        }
    }

    fn shown_value(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        let hint = takes_hint(e).then_some(want);
        let x = self.expr(e, hint)?;
        self.is_shown(&x, want, e.span())?;
        if !self.t.holds_literals(want) {
            return Ok(x);
        }
        let known = x.known.clone().map(|k| Known { fresh: false, ..k });
        Ok(x.with(known))
    }

    pub(crate) fn shown_part(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        let x = self.shown(e, want)?;
        self.own_type(x)
    }

    fn shown_list(&mut self, a: &'s ArrayExpression<'s>, want: &Ty) -> C<Expr> {
        let each: Vec<&'s Expression<'s>> = a
            .elements
            .iter()
            .filter_map(ArrayExpressionElement::as_expression)
            .collect();
        let tuple = self.t.tuple(want.there());
        let el = match (want.there(), tuple) {
            (Ty::Array(..), None) => Some(Fact::element(want.there()).ty),
            _ => None,
        };
        let plain = each.len() == a.elements.len() && !each.is_empty();
        let Some(el) = el.filter(|_| plain) else {
            let x = self.array(a, Some(want))?;
            self.goes_in(&x, want, a.span, false)?;
            return Ok(x);
        };
        let mut all: Option<Ty> = None;
        let mut values = vec![];
        for e in each {
            let x = self.shown_part(e, &el)?;
            let own = x.ty.clone().held_to(lasting(&x).as_ref());
            let met = match &all {
                None => Some(own),
                Some(was) => self.both_types(was, &own),
            };
            let Some(met) = met else {
                let x = self.array(a, Some(want))?;
                return Ok(x);
            };
            all = Some(met);
            values.push(x);
        }
        let own = all.expect("the list has an element");
        let pieces = values
            .into_iter()
            .map(|x| Piece::One(self.convert(x, &own)))
            .collect();
        Ok(Expr::new(Kind::Array(pieces), Ty::arr(own), a.span))
    }

    fn has_every(&self, own: &Ty, want: &Ty, span: Span) -> C<()> {
        let st = self.t.members(own)[0];
        let given = |n: &str| {
            self.t
                .field_named(st, n)
                .is_some_and(|p| !self.t.left_out(st, p))
        };
        let missing = match self.record_here(want, span) {
            Some(record) => self.keys_missing(&record, &|n| given(n)),
            None => {
                let all = self.t.members(want);
                let lacks = |st: usize| {
                    let fields = self.t.fields(st).iter().enumerate();
                    let mut needed = fields.filter(|(i, _)| !self.t.left_out(st, *i));
                    needed.find(|(_, f)| !given(&f.0)).map(|(_, f)| f.0.clone())
                };
                let mut lacking = all.into_iter().map(lacks);
                let first = lacking.next().flatten();
                first.filter(|_| lacking.all(|l| l.is_some()))
            }
        };
        match missing {
            Some(n) => fail(span, "every-field", format!("missing field `{n}`")),
            None => Ok(()),
        }
    }

    fn meets(&self, f: &Fact, want: &Ty, span: Span) -> C<()> {
        let record = self.record_here(want, span);
        let Some((record, Ty::Struct(st, _))) = record.as_ref().zip(Some(f.ty.there())) else {
            let x = Expr::new(Kind::Null, f.ty.clone(), span).with(f.known.clone());
            if !self.t.satisfied(&f.ty, want) && self.t.satisfied(&f.ty.plain(), want) {
                return fail(
                    span,
                    "readonly-value",
                    format!(
                        "`as const` leaves {} here: write `readonly` in the type after `satisfies` too",
                        self.name(&f.ty)
                    ),
                );
            }
            return self.is_shown(&x, want, span);
        };
        for (i, (name, ty)) in self.t.fields(*st).iter().enumerate() {
            let asked = self.entry_asked(record, name, span)?;
            let known = self.t.field_known(*st, i).cloned();
            let own = Fact {
                ty: ty.clone(),
                known,
            };
            self.meets(&own, &asked.deep(), span)?;
        }
        self.has_every(&f.ty, want, span)
    }
}
