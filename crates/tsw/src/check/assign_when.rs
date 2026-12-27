use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, SimpleAssignmentTarget};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, Place, Stmt, StmtKind};
use crate::types::Ty;

use super::assign::{Change, Given, Gives, Rhs, Spot, To, after};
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
        gives: Gives,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let Some(target) = a.left.as_simple_assignment_target() else {
            return fail(a.span, "valid-syntax", "a pattern takes `=` alone");
        };
        let at = target.span();
        let (target, now, path) = match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                let v = self.changeable(id)?;
                self.has_value(&v, id)?;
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
            SimpleAssignmentTarget::TSNonNullExpression(x) => return self.no_need_of_sure(x),
            other => return fail(other.span(), "known-syntax", "cannot assign to this"),
        };
        if when != When::Nothing {
            self.clear_assign(a, when, gives, &now)?;
        }
        let mut left = None;
        let now = match &target {
            Target::Spot(_) if gives == Gives::New => {
                let (known, f) = (now.known.clone(), self.left(when, &now));
                let [now, again] = self.kept(now, out).map(|x| x.with(known.clone()));
                left = (f.ty != Ty::Never).then(|| self.seen_as(again, &f, false));
                now
            }
            _ => now,
        };
        let Test { x: test, yes, no } = self.when_test(when, now, path.as_ref(), at)?;
        self.f().flow = yes;
        let mut then = vec![];
        let (local, set) = match target {
            Target::Local(v) => {
                self.set_when(a, &v, &mut then)?;
                (Some(v), None)
            }
            Target::Spot(spot) => {
                let (op, rhs) = (None, Rhs::Code(&a.right));
                let by = Change {
                    op,
                    rhs,
                    gives,
                    sure: false,
                };
                (None, self.change_spot(*spot, by, a.span, &mut then)?)
            }
        };
        self.join_flow(no);
        if let Some(set) = set {
            return Ok(Some(self.set_or_left(test, (then, set), left, a.span)));
        }
        out.push(Stmt {
            kind: StmtKind::If(test, then, vec![]),
            span: a.span,
        });
        Ok(match gives {
            Gives::Nothing => None,
            _ => local.map(|v| self.var_value(&v, a.span)),
        })
    }

    fn left(&self, when: When, now: &Expr) -> Fact {
        let f = Fact::of(now);
        match when {
            When::Nothing => f.not_null(),
            When::Falsy => self.when(&f, true),
            When::Truthy => self.when(&f, false),
        }
    }

    fn set_or_left(
        &self,
        test: Expr,
        (then, set): (Vec<Stmt>, Expr),
        left: Option<Expr>,
        span: Span,
    ) -> Expr {
        let set = after(then, Some(set), span);
        let Some(left) = left else {
            return set;
        };
        let f = self.both(Fact::of(&set), &Fact::of(&left));
        let arms = [test, self.convert(set, &f.ty), self.convert(left, &f.ty)];
        Expr::new(Kind::Pick(Box::new(arms)), f.ty, span).with(f.known)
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
        let x = self.put_code(from, &a.right, &Fact::bare(declared))?;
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

    pub(crate) fn held_spot(&mut self, spot: Spot<'s>, out: &mut Vec<Stmt>) -> Spot<'s> {
        let mut held = |x: Expr| match x.kind {
            Kind::Int(_) | Kind::Str(_) | Kind::Lit(_) | Kind::Null => x,
            _ => {
                let [x, _] = self.kept(x, out);
                x
            }
        };
        let place = match spot.place {
            To::Setter { on, func, name } => To::Setter {
                on: held(on),
                func,
                name,
            },
            To::Place(place) => To::Place(match place {
                Place::Local(id) => Place::Local(id),
                Place::Field(on, i) => Place::Field(held(on), i),
                Place::Index(on, at) => Place::Index(held(on), held(at)),
                Place::Keyed(on, key, fields) => Place::Keyed(held(on), held(key), fields),
            }),
        };
        Spot { place, ..spot }
    }

    pub(crate) fn kept(&mut self, x: Expr, out: &mut Vec<Stmt>) -> [Expr; 2] {
        let (ty, span) = (x.ty.clone(), x.span);
        let at = self.new_local(ty.clone());
        out.push(Stmt {
            kind: StmtKind::Let(at, x),
            span,
        });
        [(); 2].map(|()| Expr::new(Kind::Local(at), ty.clone(), span))
    }
}
