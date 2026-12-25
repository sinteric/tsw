use oxc_ast::ast::{Expression, SwitchCase, SwitchStatement};
use oxc_span::{GetSpan, Span};

use crate::ir::{Arm, Expr, Kind, Stmt, StmtKind, Switch};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::flow::{Fact, Flow, Path};
use super::{C, Check, LoopFlow, fail};

enum On<'s> {
    Kinds {
        union: usize,
        ro: Ro,
        cases: Vec<usize>,
        path: Option<Path<'s>>,
    },
    Lits {
        set: usize,
        members: Vec<usize>,
        path: Option<Path<'s>>,
    },
}

impl<'s> Check<'s> {
    fn switched(&mut self, sw: &'s SwitchStatement<'s>) -> C<(Expr, On<'s>)> {
        let value = match unparen(&sw.discriminant) {
            Expression::StaticMemberExpression(m)
                if m.property.name.as_str() == "kind" && !m.optional =>
            {
                let on = self.object_of(m)?;
                if let Ty::Union(union, ro) | Ty::Variant(union, _, ro) | Ty::Cases(union, _, ro) =
                    on.ty
                {
                    let cases = self.t.cases_of(&on.ty);
                    let path = self.path_of(&m.object)?;
                    let kinds = On::Kinds {
                        union,
                        ro,
                        cases,
                        path,
                    };
                    return Ok((on, kinds));
                }
                self.member_of(on, m)?
            }
            e => self.expr(e, None)?,
        };
        match value.ty {
            Ty::Lits(set) => {
                let known = self.values(&Fact::of(&value));
                let members = self.lit_members(set, known.as_ref());
                let path = self.path_of(&sw.discriminant)?;
                Ok((value, On::Lits { set, members, path }))
            }
            _ => fail(
                sw.discriminant.span(),
                "switch-on-kinds",
                format!(
                    "switch works on `x.kind` of a union or on a string union, not on {}",
                    self.name(&value.ty)
                ),
            ),
        }
    }

    fn lit_members(&self, set: usize, known: Option<&Known>) -> Vec<usize> {
        let ms = self.t.lits[set].members.iter().enumerate();
        let there = |m: &str| known.is_none_or(|k| k.vals.contains(&Value::Str(m.into())));
        ms.filter(|(_, m)| there(m)).map(|(k, _)| k).collect()
    }

    fn held(&mut self, on: Expr, out: &mut Vec<Stmt>) -> Expr {
        if let Kind::Local(id) = on.kind
            && !self.fr().lets.iter().any(|(l, _)| *l == id)
        {
            return on;
        }
        let (ty, span) = (on.ty.clone(), on.span);
        let id = self.new_local(ty.clone());
        out.push(Stmt {
            kind: StmtKind::Let(id, on),
            span,
        });
        Expr::new(Kind::Local(id), ty, span)
    }

    fn case_kind(
        &self,
        (union, cases): (usize, &[usize]),
        t: &'s Expression<'s>,
        seen: &[usize],
    ) -> C<usize> {
        let Expression::StringLiteral(s) = unparen(t) else {
            return fail(t.span(), "case-forms", "case must be a string literal kind");
        };
        let k = s.value.as_str().unwrap_or("");
        let v = self.kind_index(union, k, t.span())?;
        if seen.contains(&v) {
            return fail(
                t.span(),
                "case-forms",
                format!("case \"{k}\" appears twice"),
            );
        }
        if !cases.contains(&v) {
            return fail(
                t.span(),
                "known-kind",
                format!(
                    "this {} is never kind \"{k}\" here",
                    self.t.unions[union].name
                ),
            );
        }
        Ok(v)
    }

    fn arm_flow(&mut self, start: &Flow, on: &On<'s>, group: &[usize]) {
        let mut flow = start.clone();
        match on {
            On::Kinds {
                union,
                ro,
                path: Some(p),
                ..
            } => flow.learn(p, Fact::bare(self.t.of_cases(*union, group, *ro))),
            On::Lits {
                set, path: Some(p), ..
            } => {
                let ms = &self.t.lits[*set].members;
                let vals = group.iter().map(|k| Value::Str(ms[*k].as_str().into()));
                let known = Known::of(vals.collect(), false);
                flow.learn(p, Fact::new(Ty::Lits(*set), Some(known)));
            }
            _ => {}
        }
        self.f().flow = flow;
    }

    fn all_cases(&self, on: &On<'s>) -> Vec<(usize, &str)> {
        match on {
            On::Kinds { union, cases, .. } => {
                let vs = &self.t.unions[*union].variants;
                cases.iter().map(|v| (*v, vs[*v].kind.as_str())).collect()
            }
            On::Lits { set, members, .. } => {
                let ms = &self.t.lits[*set].members;
                members.iter().map(|k| (*k, ms[*k].as_str())).collect()
            }
        }
    }

    pub(crate) fn switch(&mut self, sw: &'s SwitchStatement<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let (value, on) = self.switched(sw)?;
        let value = self.held(value, out);
        let start = self.fr().flow.clone();
        self.f().loops.push(LoopFlow {
            switch: true,
            ..LoopFlow::default()
        });
        let made = self.arms(sw, &on, &start);
        let own = self.f().loops.pop().expect("the switch pushed above");
        let end = self.fr().flow.clone();
        self.f().flow = self.join(end, own.breaks);
        let (arms, mut rest) = match made {
            Ok(made) => made,
            Err(e) => {
                self.f().flow = start;
                return Err(e);
            }
        };
        if let On::Lits { set, members, .. } = &on
            && rest.is_none()
            && members.len() < self.t.lits[*set].members.len()
        {
            let again = match value.kind {
                Kind::Local(id) => Expr::new(Kind::Local(id), value.ty.clone(), value.span),
                _ => unreachable!("a switched value is held in a local"),
            };
            let never = Kind::Narrow(Box::new(again), true);
            let kind = StmtKind::Expr(Expr::new(never, Ty::Never, value.span));
            let span = sw.span;
            rest = Some(vec![Stmt { kind, span }]);
        }
        out.push(Stmt {
            kind: StmtKind::Switch(Box::new(Switch {
                on: value,
                by_kind: matches!(on, On::Kinds { .. }),
                arms,
                rest,
            })),
            span: sw.span,
        });
        Ok(())
    }

    fn arms(
        &mut self,
        sw: &'s SwitchStatement<'s>,
        on: &On<'s>,
        start: &Flow,
    ) -> C<(Vec<Arm>, Option<Vec<Stmt>>)> {
        let mut arms = vec![];
        let mut rest = None;
        let mut seen = vec![];
        let mut group = vec![];
        if let Some(i) = sw.cases.iter().position(|c| c.test.is_none())
            && let Some(after) = sw.cases.get(i + 1)
        {
            return fail(
                after.span,
                "default-last",
                "`default` is the last case of a switch: move it after the others",
            );
        }
        for (i, c) in sw.cases.iter().enumerate() {
            let last = i + 1 == sw.cases.len();
            let Some(t) = &c.test else {
                if !group.is_empty() {
                    return fail(
                        c.span,
                        "case-forms",
                        "default cannot share a body with cases",
                    );
                }
                let left: Vec<usize> = self
                    .all_cases(on)
                    .iter()
                    .map(|(v, _)| *v)
                    .filter(|v| !seen.contains(v))
                    .collect();
                self.arm_flow(start, on, &left);
                rest = Some(self.arm_body(c, last));
                continue;
            };
            let v = match on {
                On::Kinds { union, cases, .. } => self.case_kind((*union, cases), t, &seen)?,
                On::Lits { set, members, .. } => self.lit_case((*set, members), t, &seen)?,
            };
            seen.push(v);
            group.push(v);
            if c.consequent.is_empty() {
                continue;
            }
            self.arm_flow(start, on, &group);
            let body = self.arm_body(c, last);
            arms.push(Arm {
                tests: std::mem::take(&mut group),
                body,
            });
        }
        if !group.is_empty() {
            return fail(sw.span, "case-forms", "trailing case without a body");
        }
        if rest.is_none() {
            let left: Vec<String> = self
                .all_cases(on)
                .into_iter()
                .filter(|(v, _)| !seen.contains(v))
                .map(|(_, k)| format!("\"{k}\""))
                .collect();
            missing(sw.span, &left)?;
        }
        Ok((arms, rest))
    }

    fn arm_body(&mut self, c: &'s SwitchCase<'s>, last: bool) -> Vec<Stmt> {
        let body = self.stmts(&c.consequent);
        if !last && self.live() {
            let r = fail::<()>(
                c.span,
                "case-forms",
                "each case before the last must end with break, return or continue",
            );
            self.told(r);
        }
        body
    }
}

fn missing(span: Span, left: &[String]) -> C<()> {
    if left.is_empty() {
        return Ok(());
    }
    fail(
        span,
        "every-case",
        format!("switch is not exhaustive: missing {}", left.join(", ")),
    )
}
