use oxc_ast::ast::{CallExpression, ChainElement, ChainExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, LocalId, Safe};
use crate::known::Known;
use crate::syntax::unparen;
use crate::types::{Nil, Ty};

use super::flow::{Fact, Flow, Path};
use super::{C, Check, fail, fail_fix};

pub(crate) type Learned<'s> = Vec<(Path<'s>, Fact)>;

pub(crate) struct Cut<'s> {
    on: Expr,
    at: LocalId,
    learned: Option<(Path<'s>, Fact)>,
}

impl<'s> Check<'s> {
    pub(crate) fn optional_chain(
        &mut self,
        ch: &'s ChainExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let from = self.fr().cuts.len();
        let before = self.fr().flow.clone();
        let x = match &ch.expression {
            ChainElement::CallExpression(c) => self.call(c, exp),
            ChainElement::StaticMemberExpression(m) => self.static_member(m, exp),
            ChainElement::ComputedMemberExpression(c) => self.index_get(c),
            ChainElement::TSNonNullExpression(x) => self.expr(&x.expression, exp),
            ChainElement::PrivateFieldExpression(_) => {
                unreachable!("a private name is a named member by now")
            }
        };
        let cuts = self.f().cuts.split_off(from);
        let x = self.closed_chain(x?, cuts, before, ch.span);
        match &ch.expression {
            ChainElement::TSNonNullExpression(n) => self.asserted(x, n.span),
            _ => Ok(x),
        }
    }

    fn closed_chain(&mut self, x: Expr, cuts: Vec<Cut<'s>>, before: Flow, span: Span) -> Expr {
        if cuts.is_empty() {
            self.f().chains.remove(&span);
            return x;
        }
        self.join_flow(before);
        let learned = cuts.iter().filter_map(|c| c.learned.clone()).collect();
        self.f().chains.insert(span, learned);
        let known = x.known.clone().map(|k| Known { sure: false, ..k });
        let ty = match x.ty.clone().value() {
            Ty::Void => Ty::Void,
            t => t.or(Some(Nil::Missing)),
        };
        let rest = self.convert(x, &ty);
        let x = cuts
            .into_iter()
            .rev()
            .fold(rest, |rest, Cut { on, at, .. }| {
                let kind = Kind::Safe(Box::new(Safe { on, at, rest }));
                Expr::new(kind, ty.clone(), span)
            });
        x.with(known)
    }

    pub(crate) fn left_out(&self, t: Ty, name: &str, span: Span) -> C<Ty> {
        if t != Ty::Unknown && t.nil() == Some(Nil::Null) {
            return fail(
                span,
                "one-missing-value",
                format!(
                    "`{name}?:` may be left out, and its type is {}: a value that is left out and `null` would be two kinds of nothing, so write `{name}?: T`, or `{name}: T | null`",
                    self.name(&t)
                ),
            );
        }
        Ok(t.or(Some(Nil::Missing)))
    }

    pub(crate) fn cut_chain(&self, e: &Expression<'_>) -> Option<&Learned<'s>> {
        self.fr().chains.get(&unparen(e).span())
    }

    pub(crate) fn learn_chain(&self, flow: &mut Flow, e: &Expression<'_>) {
        for (p, f) in self.cut_chain(e).into_iter().flatten() {
            flow.learn(p, f.clone());
        }
    }

    pub(crate) fn cut(&mut self, on: Expr, e: &'s Expression<'s>, dot: &str) -> C<Expr> {
        let on = self.holding(on);
        let asked = matches!(&on.kind, Kind::Narrow(x, _) if x.ty.nil().is_some());
        let Ty::Null(t, _) = on.ty.clone() else {
            if asked && on.ty != Ty::NullLit {
                return Ok(on);
            }
            return self.never_cut(&on.ty, e.span(), dot);
        };
        let known = on.known.clone();
        let there = Fact::new((*t).clone(), known.clone());
        let learned = self.path_of(e)?.map(|p| (p, there));
        if let Some((p, f)) = learned.clone() {
            self.f().flow.learn(&p, f);
        }
        let at = self.new_local((*t).clone());
        self.f().cuts.push(Cut { on, at, learned });
        Ok(Expr::new(Kind::Local(at), *t, e.span()).with(known))
    }

    pub(crate) fn called(&mut self, c: &'s CallExpression<'s>, f: Expr) -> C<Expr> {
        if c.optional {
            return self.cut(f, &c.callee, "");
        }
        Ok(f)
    }

    pub(crate) fn surely_called(&self, c: &CallExpression<'_>) -> C<()> {
        if c.optional {
            let shown = format!("`{}`", self.text(c.callee.span()));
            return self.no_cut(&shown, c.callee.span(), "");
        }
        Ok(())
    }

    fn never_cut<T>(&self, t: &Ty, span: Span, dot: &str) -> C<T> {
        if *t == Ty::NullLit {
            return fail(
                span,
                "never-null",
                "this is `null` here, so `?.` never reads anything",
            );
        }
        self.no_cut(&self.name(t), span, dot)
    }

    pub(crate) fn no_cut<T>(&self, shown: &str, span: Span, dot: &str) -> C<T> {
        let after = self.src.get(span.end as usize..).unwrap_or_default();
        let fix = after.find("?.").map(|at| {
            let start = span.end + at as u32;
            (Span::new(start, start + 2), dot.to_owned())
        });
        fail_fix(
            span,
            "never-null",
            format!("{shown} is never null: write it without the `?`"),
            fix,
        )
    }
}
