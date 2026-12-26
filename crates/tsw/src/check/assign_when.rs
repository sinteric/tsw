use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, Expression, SimpleAssignmentTarget};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, Place, Stmt, StmtKind};
use crate::types::Ty;

use super::assign::{Rhs, Spot, To, into_locals};
use super::cond::Test;
use super::flow::{Fact, Path, Root};
use super::{C, Check, Var, fail};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    Nothing,
    Falsy,
    Truthy,
}

impl When {
    pub(crate) fn of(op: AssignmentOperator) -> Option<When> {
        match op {
            AssignmentOperator::LogicalNullish => Some(When::Nothing),
            AssignmentOperator::LogicalOr => Some(When::Falsy),
            AssignmentOperator::LogicalAnd => Some(When::Truthy),
            _ => None,
        }
    }
}

enum Target<'s> {
    Local(Var),
    Spot(Box<Spot<'s>>),
}

impl<'s> Check<'s> {
    pub(crate) fn assign_when(
        &mut self,
        a: &'s AssignmentExpression<'s>,
        when: When,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let Some(target) = a.left.as_simple_assignment_target() else {
            return fail(a.span, "valid-syntax", "a pattern takes `=` alone");
        };
        let at = target.span();
        let (target, now, path) = match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                let v = self.changeable(id)?;
                let path = Path {
                    root: Root::Local(v.id),
                    names: vec![],
                };
                let now = self.var_value(&v, at);
                (Target::Local(v), now, Some(path))
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                let spot = self.field_spot(m, true)?;
                self.spot_target(spot, at, out)?
            }
            SimpleAssignmentTarget::ComputedMemberExpression(c) => {
                let spot = self.index_spot(c, true)?;
                self.spot_target(spot, at, out)?
            }
            other => return fail(other.span(), "known-syntax", "cannot assign to this"),
        };
        if when != When::Nothing {
            self.clear_assign(a, when, &now)?;
        }
        let Test { x: test, yes, no } = self.when_test(when, now, path.as_ref(), at)?;
        self.f().flow = yes;
        let mut then = vec![];
        match target {
            Target::Local(v) => self.set_when(a, &v, &mut then)?,
            Target::Spot(_) if matches!(a.right, Expression::AwaitExpression(_)) => {
                return into_locals(a.right.span());
            }
            Target::Spot(spot) => {
                self.change_spot(*spot, (None, Rhs::Code(&a.right)), a.span, &mut then)?;
            }
        }
        self.join_flow(no);
        out.push(Stmt {
            kind: StmtKind::If(test, then, vec![]),
            span: a.span,
        });
        Ok(())
    }

    fn when_test(&self, when: When, now: Expr, path: Option<&Path<'s>>, at: Span) -> C<Test> {
        if when == When::Nothing {
            let ty = self.name(&now.ty);
            return self.null_at(path, None, now, true, at).or_else(|_| {
                let msg = format!("{ty} is never null, so `??=` never sets it");
                fail(at, "never-null", msg)
            });
        }
        self.can_test(&now.ty, at)?;
        let test = self.truth_at(path, None, now);
        if when == When::Truthy {
            return Ok(test);
        }
        Ok(Test {
            x: Expr::new(Kind::Not(Box::new(test.x)), Ty::Bool, at),
            yes: test.no,
            no: test.yes,
        })
    }

    fn set_when(&mut self, a: &'s AssignmentExpression<'s>, v: &Var, out: &mut Vec<Stmt>) -> C<()> {
        let declared = self.local_ty(v.id).clone();
        let from = match &a.left {
            oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.origin_of(self.symbol(id))
            }
            _ => None,
        };
        let x = match &a.right {
            Expression::AwaitExpression(w) => {
                let got = self.await_into(w, out)?;
                self.put(from, got, &declared, w.span)?
            }
            right => self.put_code(from, right, &Fact::bare(declared))?,
        };
        self.set_local(v, x, a.span, out)
    }

    fn spot_target(
        &mut self,
        spot: Spot<'s>,
        at: Span,
        out: &mut Vec<Stmt>,
    ) -> C<(Target<'s>, Expr, Option<Path<'s>>)> {
        let path = spot.path.clone();
        let (spot, now) = self.kept_spot(spot, at, out)?;
        Ok((Target::Spot(Box::new(spot)), now, path))
    }

    pub(crate) fn kept_spot(
        &mut self,
        spot: Spot<'s>,
        at: Span,
        out: &mut Vec<Stmt>,
    ) -> C<(Spot<'s>, Expr)> {
        let place = match spot.place {
            To::Place(place) => place,
            To::Setter { on, func, name } => {
                let [on, again] = self.kept(on, out);
                let now = self.got(again, name, at)?;
                let place = To::Setter { on, func, name };
                return Ok((Spot { place, ..spot }, now));
            }
        };
        let (place, now) = match place {
            Place::Index(on, key) if self.t.record(&on.ty).is_some() => {
                let ([on, again], [key, k]) = (self.kept(on, out), self.kept(key, out));
                let own = self.t.record(&on.ty).expect("matched above");
                (Place::Index(on, key), self.record_at(&own, again, k, at)?)
            }
            Place::Index(on, i) if matches!(i.kind, Kind::Lib(Lib::Rank, _)) => {
                let ([on, list], [i, again]) = (self.kept(on, out), self.kept(i, out));
                let now = Kind::Lib(Lib::At, vec![list, again]);
                (Place::Index(on, i), Expr::new(now, spot.to.ty.clone(), at))
            }
            Place::Field(on, i) => {
                let [on, again] = self.kept(on, out);
                let kind = Kind::Field(Box::new(again), i);
                let now = Expr::new(kind, spot.to.ty.clone(), at).with(spot.to.known.clone());
                (Place::Field(on, i), now)
            }
            Place::Keyed(on, key, fields) => {
                let ([on, again], [key, k]) = (self.kept(on, out), self.kept(key, out));
                let now = self.keyed_now((again, k), &fields, &spot.to, at);
                (Place::Keyed(on, key, fields), now)
            }
            Place::Index(on, i) => {
                let ([on, list], [i, again]) = (self.kept(on, out), self.kept(i, out));
                let kind = Kind::Index(Box::new(list), Box::new(again));
                let el = spot.to.clone().or_null();
                (
                    Place::Index(on, i),
                    Expr::new(kind, el.ty, at).with(el.known),
                )
            }
            Place::Local(_) => unreachable!("a local is no spot"),
        };
        let now = match &spot.path {
            Some(p) => self.narrowed(p, now, true),
            None => now,
        };
        let place = To::Place(place);
        Ok((Spot { place, ..spot }, now))
    }

    fn kept(&mut self, x: Expr, out: &mut Vec<Stmt>) -> [Expr; 2] {
        let (ty, span) = (x.ty.clone(), x.span);
        let at = self.new_local(ty.clone());
        out.push(Stmt {
            kind: StmtKind::Set(Place::Local(at), x),
            span,
        });
        [(); 2].map(|()| Expr::new(Kind::Local(at), ty.clone(), span))
    }
}
