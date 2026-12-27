use oxc_ast::ast::{BinaryOperator, Expression, SwitchCase, SwitchStatement};
use oxc_span::{GetSpan, Span};

use crate::ir::{self, Arm, ArmTest, Expr, Kind, Stmt, StmtKind, Switch};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::Ty;

use super::cond::Test;
use super::equal::{MISSING, Pair, is_undefined};
use super::flow::{Fact, Flow, Owner, Path, owner};
use super::typeofs::{WORDS, typeof_on};
use super::{Body, C, Check, LoopFlow, fail, fail_fix};

enum On<'s> {
    Lits {
        set: usize,
        members: Vec<usize>,
        path: Option<Path<'s>>,
        owner: Option<Owner>,
    },
    Kinds {
        set: usize,
        members: Vec<usize>,
        on: &'s Expression<'s>,
        whole: Fact,
        own: Ty,
    },
    Values,
}

type Arms = (Vec<Arm>, Option<Vec<Stmt>>);

fn names(sw: &SwitchStatement<'_>, member: &str) -> bool {
    sw.cases.iter().any(|c| match c.test.as_ref().map(unparen) {
        Some(Expression::StringLiteral(l)) => l.value == member,
        _ => false,
    })
}

impl<'s> Check<'s> {
    fn switched(&mut self, sw: &'s SwitchStatement<'s>) -> C<(Expr, On<'s>)> {
        let value = self.expr(&sw.discriminant, None)?;
        let value = self.apparent(value);
        if let (Some(on), Kind::TypeOf(x), Ty::Lits(set)) =
            (typeof_on(&sw.discriminant), &value.kind, &value.ty)
        {
            let whole = Fact::new(self.t.bound(&x.ty), x.known.clone());
            let words = self.t.words(&whole.ty);
            let members = 0..WORDS.len();
            let members = members.filter(|k| words.contains(&WORDS[*k])).collect();
            let set = *set;
            let on = On::Kinds {
                set,
                members,
                on,
                whole,
                own: x.ty.clone(),
            };
            return Ok((value, on));
        }
        match value.ty {
            Ty::Lits(set) => {
                let known = self.values(&Fact::of(&value));
                let members = self.lit_members(set, known.as_ref());
                let path = self.path_of(&sw.discriminant)?;
                let owner = owner(&value);
                let on = On::Lits {
                    set,
                    members,
                    path,
                    owner,
                };
                Ok((value, on))
            }
            Ty::Str | Ty::Bool | Ty::Num(_) | Ty::Param(_) => Ok((value, On::Values)),
            ref t if self.holds_unknown(t) => Ok((value, On::Values)),
            Ty::Null(ref t, _) if matches!(**t, Ty::Str | Ty::Bool | Ty::Num(_) | Ty::Lits(_)) => {
                Ok((value, On::Values))
            }
            ref t if matches!(t.there(), Ty::Mix(..)) => {
                self.one_part_first(t, sw.discriminant.span())
            }
            _ => fail(
                sw.discriminant.span(),
                "switch-on-kinds",
                format!(
                    "switch works on text, numbers and booleans, such as the field that tells the members of a union apart, not on {}",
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

    pub(crate) fn held(&mut self, on: Expr, out: &mut Vec<Stmt>) -> Expr {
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

    fn arm_flow(&mut self, start: &Flow, on: &On<'s>, (group, rest): (&[usize], bool)) {
        let mut flow = start.clone();
        if let On::Lits {
            set,
            members,
            path: Some(p),
            owner,
        } = on
        {
            let ms = &self.t.lits[*set].members;
            let fact = |all: &[usize]| {
                let vals = all.iter().map(|k| Value::Str(ms[*k].as_str().into()));
                Fact::new(Ty::Lits(*set), Some(Known::of(vals.collect(), false)))
            };
            let was = rest.then(|| fact(members));
            let learnt = (was.as_ref(), fact(group));
            self.learn_from(&mut flow, p, owner.as_ref(), learnt);
        }
        if let On::Kinds { on, whole, own, .. } = on {
            let words: Vec<&str> = group.iter().map(|k| WORDS[*k]).collect();
            let ty = self.t.with_words(&whole.ty, &words, true);
            let ty = if rest { self.t.left_of(own, ty) } else { ty };
            if !rest || !self.unknown_whole(whole) {
                let learnt = self.learn_kind(&mut flow, on, whole, &ty);
                self.told(learnt);
            }
        }
        self.f().flow = flow;
    }

    fn all_cases(&self, on: &On<'s>) -> Vec<(usize, &str)> {
        match on {
            On::Values => vec![],
            On::Lits { set, members, .. } | On::Kinds { set, members, .. } => {
                let ms = &self.t.lits[*set].members;
                members.iter().map(|k| (*k, ms[*k].as_str())).collect()
            }
        }
    }

    pub(crate) fn switch(&mut self, sw: &'s SwitchStatement<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let (value, on) = self.switched(sw)?;
        let known = value.known.clone();
        let value = self.held(value, out).with(known);
        let start = self.fr().flow.clone();
        self.f()
            .loops
            .push(LoopFlow::new(Body::Switch, sw.span.start));
        let made = match on {
            On::Values => self.value_arms(sw, &value),
            _ => self.arms(sw, &on, &start),
        };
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
        if let On::Lits { set, members, .. } | On::Kinds { set, members, .. } = &on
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
                on: match on {
                    On::Lits { .. } | On::Kinds { .. } => ir::On::Lit(value),
                    On::Values => ir::On::Tests,
                },
                arms,
                rest,
            })),
            span: sw.span,
        });
        Ok(())
    }

    fn arms(&mut self, sw: &'s SwitchStatement<'s>, on: &On<'s>, start: &Flow) -> C<Arms> {
        let mut arms = vec![];
        let mut rest = None;
        let mut seen = vec![];
        let mut group = vec![];
        default_last(sw)?;
        for (i, c) in sw.cases.iter().enumerate() {
            let last = i + 1 == sw.cases.len();
            let Some(t) = &c.test else {
                if !group.is_empty() {
                    return shared_default(c.span);
                }
                let left: Vec<usize> = self
                    .all_cases(on)
                    .iter()
                    .map(|(v, _)| *v)
                    .filter(|v| !seen.contains(v))
                    .collect();
                self.arm_flow(start, on, (&left, true));
                rest = Some(self.arm_body(c, last));
                continue;
            };
            let v = match on {
                On::Lits { set, members, .. } | On::Kinds { set, members, .. } => {
                    if self.in_instance() && !self.is_member((*set, members), t) {
                        continue;
                    }
                    self.lit_case((*set, members), t, &seen)?
                }
                On::Values => unreachable!("a switch on values has its own arms"),
            };
            seen.push(v);
            group.push(v);
            if c.consequent.is_empty() {
                continue;
            }
            self.arm_flow(start, on, (&group, false));
            let body = self.arm_body(c, last);
            arms.push(Arm {
                before: vec![],
                test: ArmTest::Cases(std::mem::take(&mut group)),
                body,
            });
        }
        if !group.is_empty() {
            return no_body(sw.span);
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

    fn value_arms(&mut self, sw: &'s SwitchStatement<'s>, value: &Expr) -> C<Arms> {
        let mut arms = vec![];
        let mut rest = None;
        let mut tests: Vec<Expr> = vec![];
        let mut hit = Flow::dead();
        let mut miss = self.fr().flow.clone();
        default_last(sw)?;
        for (i, c) in sw.cases.iter().enumerate() {
            let last = i + 1 == sw.cases.len();
            let Some(t) = &c.test else {
                if !tests.is_empty() {
                    return shared_default(c.span);
                }
                self.f().flow = std::mem::replace(&mut miss, Flow::dead());
                rest = Some(self.arm_body(c, last));
                continue;
            };
            self.f().flow = miss;
            let made = self.case_test(sw, value, t);
            let Test { x, yes, no } = self.told(made).unwrap_or_else(|| Test {
                x: Expr::new(Kind::Bool(false), Ty::Bool, t.span()),
                yes: self.fr().flow.clone(),
                no: self.fr().flow.clone(),
            });
            miss = no;
            tests.push(x);
            hit = self.join(hit, yes);
            if c.consequent.is_empty() {
                continue;
            }
            self.f().flow = std::mem::replace(&mut hit, Flow::dead());
            let test = ArmTest::When(any(std::mem::take(&mut tests), t.span()));
            let body = self.arm_body(c, last);
            arms.push(Arm {
                before: vec![],
                test,
                body,
            });
        }
        if !tests.is_empty() {
            return no_body(sw.span);
        }
        let left = match self.path_of(&sw.discriminant)? {
            Some(p) => miss.get(&p).is_none_or(|f| f.ty != Ty::Never),
            None => true,
        };
        if left {
            self.join_flow(miss);
        }
        Ok((arms, rest))
    }

    fn undefined_case<T>(&self, sw: &SwitchStatement<'_>, on: &Ty, at: Span) -> C<T> {
        let others = match on.there() {
            Ty::Lits(set) => self.t.lits[*set].members.iter().all(|m| names(sw, m)),
            _ => false,
        };
        let case = sw.cases.last().filter(|c| c.span.contains_inclusive(at));
        let case = case.filter(|_| others && sw.cases.iter().all(|c| c.test.is_some()));
        fail_fix(
            at,
            "no-undefined",
            "`undefined` is not written here: name the other values and leave a missing one to `default`, or test for it with `== null` before the `switch`",
            case.map(|c| (Span::new(c.span.start, at.end), "default".to_owned())),
        )
    }

    fn case_test(
        &mut self,
        sw: &'s SwitchStatement<'s>,
        value: &Expr,
        t: &'s Expression<'s>,
    ) -> C<Test> {
        if let Expression::BooleanLiteral(b) = unparen(&sw.discriminant)
            && b.value
        {
            let test = self.cond_ask(t, None)?;
            self.can_be_true(&test.x)?;
            return Ok(test);
        }
        let mut now = self.expr(&sw.discriminant, None)?;
        let owner = owner(&now);
        let Kind::Local(id) = value.kind else {
            unreachable!("a switched value is held in a local")
        };
        let held = Expr::new(Kind::Local(id), value.ty.clone(), value.span);
        now.kind = if now.ty == value.ty {
            held.kind
        } else {
            let check = matches!(now.kind, Kind::Narrow(_, true));
            Kind::Narrow(Box::new(held), check)
        };
        if let Expression::NullLiteral(_) = unparen(t) {
            if now.ty.may_be_missing() {
                return fail(
                    t.span(),
                    MISSING,
                    format!(
                        "{} is `undefined` when it is missing, not `null`: leave it to `default`, or test it with `!= null` before the `switch`",
                        self.name(&now.ty)
                    ),
                );
            }
            return self.is_null_test(&sw.discriminant, now, true, t.span());
        }
        if is_undefined(t) {
            return self.undefined_case(sw, &now.ty, t.span());
        }
        let hint = now.ty.clone();
        let r = self.expr(t, Some(&hint))?;
        let pair = Pair {
            left: &sw.discriminant,
            right: t,
            op: BinaryOperator::StrictEquality,
            by_case: true,
            owner,
            span: t.span(),
        };
        if !self.in_instance() {
            self.can_be_same(t.span(), &Fact::of(value), &Fact::of(&r))?;
        }
        self.same_test(&pair, now, r)
    }

    fn can_be_true(&self, x: &Expr) -> C<()> {
        match &x.kind {
            Kind::Any(parts) => return parts.iter().try_for_each(|p| self.can_be_true(p)),
            Kind::All(parts) => return parts.last().map_or(Ok(()), |p| self.can_be_true(p)),
            _ => {}
        }
        let ty = match &x.kind {
            Kind::Truthy(on) => match &on.ty {
                Ty::Null(t, _) => &**t,
                t => t,
            },
            _ => &Ty::Bool,
        };
        if *ty != Ty::Bool {
            return fail(
                x.span,
                "comparable-values",
                format!(
                    "`switch (true)` takes the case that is `true`, and this is {}: write a comparison, such as `x !== null` or `x === 1`",
                    self.name(ty)
                ),
            );
        }
        let never = Value::Bool(false);
        if x.known.as_ref().is_some_and(|k| *k.vals == [never.clone()]) {
            return fail(x.span, "known-literal", "this case is never true");
        }
        Ok(())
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

fn any(mut tests: Vec<Expr>, span: Span) -> Expr {
    if tests.len() > 1 {
        return Expr::new(Kind::Any(tests), Ty::Bool, span);
    }
    tests.pop().expect("an arm has a test")
}

fn no_body<T>(span: Span) -> C<T> {
    fail(span, "case-forms", "trailing case without a body")
}

fn shared_default<T>(span: Span) -> C<T> {
    fail(span, "case-forms", "default cannot share a body with cases")
}

fn default_last(sw: &SwitchStatement<'_>) -> C<()> {
    if let Some(i) = sw.cases.iter().position(|c| c.test.is_none())
        && let Some(after) = sw.cases.get(i + 1)
    {
        return fail(
            after.span,
            "default-last",
            "`default` is the last case of a switch: move it after the others",
        );
    }
    Ok(())
}
