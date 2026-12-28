use oxc_ast::ast::{
    BinaryExpression, BindingPattern, CallExpression, CatchClause, Expression, Statement, TSType,
    ThrowStatement, TryStatement,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{self, Expr, FuncId, Kind, LocalId, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::calls::{Counted, takes};
use super::cond::Test;
use super::decl::Work;
use super::flow::{Fact, Flow, Root, owner};
use super::infer::Code;
use super::members::not_null;
use super::stmt::NewVar;
use super::{C, Check, Name, fail, fail_fix};

const ERRORS_ONLY: &str = "throw-errors-only";
pub(crate) const CLASSES_ONLY: &str = "instanceof-classes";

struct Held {
    breaks: Flow,
    continues: Flow,
}

impl<'s> Check<'s> {
    pub(crate) fn changed(&mut self, root: Root) {
        if let Root::Local(id) = root {
            self.f().touched.push(id);
        }
        for i in 0..self.fr().thrown.len() {
            let now = self.fr().flow.clone();
            let before = std::mem::take(&mut self.f().thrown[i]);
            self.f().thrown[i] = self.join(before, now);
        }
    }

    fn guarded<T>(&mut self, body: impl FnOnce(&mut Self) -> T) -> (T, Flow) {
        let start = self.fr().flow.clone();
        self.f().thrown.push(start);
        let made = body(self);
        let thrown = self.f().thrown.pop().expect("the flow pushed above");
        (made, thrown)
    }

    pub(crate) fn throw_stmt(&mut self, t: &'s ThrowStatement<'s>) -> C<StmtKind> {
        let x = self.expr(&t.argument, None);
        let done = x.and_then(|x| self.thrown_value(x, &t.argument));
        self.stop_here();
        done.map(StmtKind::Throw)
    }

    fn thrown_value(&self, x: Expr, e: &'s Expression<'s>) -> C<Expr> {
        let error = Ty::Struct(self.t.classes[self.t.error].st, Ro::Mut);
        if self.t.assignable(&x.ty, &error) {
            return Ok(x);
        }
        if self.unknown_whole(&Fact::of(&x)) || matches!(x.ty.there(), Ty::Made) {
            let span = x.span;
            return Ok(Expr::new(
                Kind::Cast(Box::new(x), error.clone()),
                error,
                span,
            ));
        }
        if x.ty.readonly() && self.t.assignable(&x.ty.told(), &error) {
            return fail(
                e.span(),
                ERRORS_ONLY,
                format!(
                    "an error notes the place that throws it, and this is {}, which does not change: make a new one here, `throw new {}(...);`",
                    self.name(&x.ty),
                    self.name(&x.ty.told()),
                ),
            );
        }
        let text = self.text(e.span());
        let fix =
            matches!(x.ty, Ty::Str | Ty::Lits(_)).then(|| (e.span(), format!("new Error({text})")));
        let hint = match (&fix, &x.ty) {
            (Some((_, say)), _) => format!("write `throw {say};`"),
            (None, Ty::NullLit) => "write `throw new Error(\"...\");`".to_owned(),
            (None, Ty::Null(..)) => format!("check `{text} {}` first", not_null(&x.ty)),
            _ => "put it in a field of a class made from `Error`".to_owned(),
        };
        fail_fix(
            e.span(),
            ERRORS_ONLY,
            format!(
                "only an `Error`, or an object of a class made from it, can be thrown, and this is {}: {hint}",
                self.name(&x.ty)
            ),
            fix,
        )
    }

    pub(crate) fn try_stmt(&mut self, t: &'s TryStatement<'s>) -> C<StmtKind> {
        let Some(last) = &t.finalizer else {
            let Some(h) = &t.handler else {
                return fail(
                    t.span,
                    "valid-syntax",
                    "a `try` needs a `catch` or a `finally`",
                );
            };
            return Ok(self.try_catch(t, h));
        };
        let held: Vec<Held> = self
            .f()
            .loops
            .iter_mut()
            .map(|l| Held {
                breaks: std::mem::take(&mut l.breaks),
                continues: std::mem::take(&mut l.continues),
            })
            .collect();
        let (body, thrown) = self.guarded(|s| match &t.handler {
            Some(h) => {
                let kind = s.try_catch(t, h);
                vec![Stmt { kind, span: t.span }]
            }
            None => s.stmts(&t.block.body),
        });
        let end = self.take_flow();
        let mut left = vec![];
        for (k, was) in held.into_iter().enumerate() {
            let own = &mut self.f().loops[k];
            left.push(Held {
                breaks: std::mem::replace(&mut own.breaks, was.breaks),
                continues: std::mem::replace(&mut own.continues, was.continues),
            });
        }
        self.f().flow = self.join(end.clone(), thrown);
        let how = self.new_local(Ty::Num(crate::types::Num::I32));
        let err = self.new_local(Ty::Made);
        let from = self.fr().touched.len();
        let last = self.last_part(&last.body);
        let touched = self.fr().touched[from..].to_vec();
        let after = self.take_flow();
        for (k, l) in left.into_iter().enumerate() {
            let breaks = self.jumped(l.breaks, &after, &touched);
            let continues = self.jumped(l.continues, &after, &touched);
            let own = std::mem::take(&mut self.f().loops[k].breaks);
            self.f().loops[k].breaks = self.join(own, breaks);
            let own = std::mem::take(&mut self.f().loops[k].continues);
            self.f().loops[k].continues = self.join(own, continues);
        }
        self.f().flow = end.then(&after, &touched);
        Ok(StmtKind::Finally(Box::new(ir::Finally {
            body,
            how,
            err,
            last,
        })))
    }

    fn last_part(&mut self, ss: &'s [Statement<'s>]) -> Vec<Stmt> {
        let at = self.fr().loops.len();
        let was = self.finally_from(Some(at));
        let made = self.stmts(ss);
        self.finally_from(was);
        made
    }

    fn finally_from(&mut self, at: Option<usize>) -> Option<usize> {
        let body = self.f().returns.last_mut();
        let body = body.expect("a body is being checked");
        std::mem::replace(&mut body.last, at)
    }

    pub(crate) fn finally_at(&self) -> Option<usize> {
        self.fr().returns.last()?.last
    }

    pub(crate) fn stays_in_finally(&self, span: Span) -> C<()> {
        match self.finally_at() {
            Some(_) => leaves_finally(span),
            None => Ok(()),
        }
    }

    fn jumped(&self, from: Flow, after: &Flow, touched: &[LocalId]) -> Flow {
        let through = from.clone().then(after, touched);
        self.join(from, through)
    }

    fn try_catch(&mut self, t: &'s TryStatement<'s>, h: &'s CatchClause<'s>) -> StmtKind {
        let (body, thrown) = self.guarded(|s| s.stmts(&t.block.body));
        let end = std::mem::replace(&mut self.f().flow, thrown);
        let r = self.caught(h);
        let err = self.told(r).flatten();
        let handler = self.stmts(&h.body.body);
        self.join_flow(end);
        StmtKind::Catch(Box::new(ir::Catch { body, err, handler }))
    }

    fn caught(&mut self, h: &'s CatchClause<'s>) -> C<Option<LocalId>> {
        let Some(p) = &h.param else {
            return Ok(None);
        };
        let BindingPattern::BindingIdentifier(b) = &p.pattern else {
            self.no_names(&p.pattern);
            return fail(
                p.pattern.span(),
                "caught-is-unknown",
                "what `catch` gets is `unknown`, so it has no fields to take apart: name it, `catch (e)`, and test `e instanceof Error` first",
            );
        };
        let id = self.new_local(Ty::Unknown);
        self.declare(b, id, &NewVar::constant());
        match p.type_annotation.as_ref().map(|t| &t.type_annotation) {
            None | Some(TSType::TSUnknownKeyword(_)) => Ok(Some(id)),
            Some(t) => fail_fix(
                t.span(),
                "caught-is-unknown",
                format!(
                    "anything thrown in the `try` comes here, so its type is `unknown`, not `{}`: test `{} instanceof ...` inside",
                    self.text(t.span()),
                    b.name
                ),
                Some((t.span(), "unknown".to_owned())),
            ),
        }
    }

    fn says_never(&self, f: FuncId) -> bool {
        self.jobs.iter().any(|j| {
            j.func == f
                && matches!(&j.work, Work::Body { code, .. } if match code {
                    Code::Fn(f) => f.return_type.is_some(),
                    Code::Arrow(_, t) => t.is_some(),
                    Code::Passed(..) => false,
                })
        })
    }

    pub(crate) fn ends_here(&mut self, x: &Expr, e: &'s Expression<'s>) -> C<bool> {
        if x.ty != Ty::Never {
            return Ok(false);
        }
        let Expression::CallExpression(c) = unparen(e) else {
            return Ok(false);
        };
        let plain = match unparen(&c.callee) {
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Lam(k)) => {
                    let f = &self.fr().fns[k];
                    return Ok(f.written_ret && matches!(f.code, Code::Fn(_)));
                }
                Some(Name::Gen(k)) => {
                    let code = self.local_gens[k].code;
                    return Ok(code.ret().is_some() && matches!(code, Code::Fn(_)));
                }
                found => found.is_none(),
            },
            Expression::StaticMemberExpression(m) => {
                let own = matches!(unparen(&m.object), Expression::ThisExpression(_));
                own || self.space_fn(unparen(&c.callee))?.is_some()
            }
            _ => false,
        };
        Ok(plain
            && match x.kind {
                Kind::Call(f, _) => self.says_never(f),
                Kind::Host(..) => true,
                _ => false,
            })
    }

    pub(crate) fn instance_value(&mut self, b: &'s BinaryExpression<'s>) -> C<Expr> {
        let Test { x, yes, no } = self.instance_test(b)?;
        self.f().flow = self.join(yes, no);
        Ok(x)
    }

    fn not_made<T>(&self, x: &Expr, span: Span) -> C<T> {
        fail(
            span,
            CLASSES_ONLY,
            format!(
                "`instanceof` asks which class an object was made from, and this is {}",
                self.name(&x.ty)
            ),
        )
    }

    fn never_made(
        &mut self,
        b: &'s BinaryExpression<'s>,
        x: Expr,
        why: impl FnOnce(&Self) -> String,
    ) -> C<Test> {
        if !self.in_instance() {
            let why = format!("this is never true: {}", why(self));
            return fail(b.span, CLASSES_ONLY, why);
        }
        let not = x.ty.clone();
        self.kind_test(&b.left, x, (Ty::Never, not), true, b.span)
    }

    pub(crate) fn instance_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Test> {
        let x = self.expr(&b.left, None)?;
        let own = x.ty.clone();
        let x = self.apparent(x);
        if self.t.told_by_maker(&x.ty) {
            return self.made_test(b, x, &own);
        }
        let class = match unparen(&b.right) {
            Expression::Identifier(id) if self.lookup(id)?.is_none() => {
                let name = id.name.as_str();
                self.error_named(name).or_else(|| self.class_at_name(name))
            }
            _ => None,
        };
        let made = matches!(
            x.ty.there(),
            Ty::Param(_) | Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..)
        );
        if !made && !self.in_instance() {
            return self.not_made(&x, b.left.span());
        }
        if !made {
            return self.never_made(b, x, |_| String::new());
        }
        let Some(class) = class else {
            return fail(
                b.right.span(),
                CLASSES_ONLY,
                "the right side of `instanceof` is the name of a class that has no type parameters",
            );
        };
        let whole = Fact::of(&x);
        let there = whole.ty.there();
        let (own, ro) = match there {
            Ty::Struct(st, ro) => (self.t.structs[*st].cls, *ro),
            _ => (None, Ro::Mut),
        };
        let made = Ty::Struct(self.t.classes[class].st, ro);
        let may_be = match there {
            Ty::Param(_) => true,
            Ty::Struct(st, _) => own.is_some() || self.t.plain_struct(*st),
            _ => false,
        };
        if !may_be {
            return self.not_made(&x, b.left.span());
        }
        if own.is_none() && !matches!(there, Ty::Param(_)) && !self.t.assignable(&made, there) {
            return self.never_made(b, x, |s| {
                let why = s.why_not(&made, there).unwrap_or_default();
                format!("{} does not fit {}{why}", s.name(&made), s.name(there))
            });
        }
        let within = own.is_some_and(|c| self.t.derives(c, class));
        if !within && own.is_some_and(|c| !self.t.derives(class, c)) {
            return self.never_made(b, x, |s| {
                let (from, made) = (s.name(there), s.name(&made));
                format!("{from} is not made from {made}, nor the other way round")
            });
        }
        self.learn_made(b, x, class, (made, within))
    }

    fn learn_made(
        &mut self,
        b: &'s BinaryExpression<'s>,
        x: Expr,
        class: usize,
        (made, within): (Ty, bool),
    ) -> C<Test> {
        let whole = Fact::of(&x);
        let (mut yes, mut no) = (self.fr().flow.clone(), self.fr().flow.clone());
        if let Some(p) = self.path_of(&b.left)? {
            let on = owner(&x);
            let is = if within {
                whole.clone().not_null()
            } else {
                Fact::bare(made)
            };
            let is = Fact {
                ty: self.t.part_of(&whole.ty, is.ty),
                ..is
            };
            if is != whole {
                self.learn_part(&mut yes, &p, on.as_ref(), is);
            }
            if within {
                let left = match whole.ty {
                    Ty::Null(_, crate::types::Nil::Null) => Some(Ty::NullLit),
                    Ty::Null(..) => None,
                    _ => Some(Ty::Never),
                };
                if let Some(t) = left {
                    self.learn_part(&mut no, &p, on.as_ref(), Fact::bare(t));
                }
            }
        }
        let kind = Kind::IsA(Box::new(x), class);
        Ok(Test {
            x: Expr::new(kind, Ty::Bool, b.span),
            yes,
            no,
        })
    }

    pub(crate) fn string_call(
        &mut self,
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let [a] = args else {
            return takes(c.span, "`String`", 1);
        };
        let x = self.expr(a, None)?;
        self.string_of(x)
    }

    pub(crate) fn string_of(&mut self, x: Expr) -> C<Expr> {
        let span = x.span;
        if self.rigid && matches!(x.ty, Ty::Param(_)) {
            return Ok(Expr::new(Kind::Null, Ty::Str, span));
        }
        let x = self.as_text(x, span)?;
        if x.ty == Ty::Str {
            return Ok(x);
        }
        let kind = Kind::Template(vec![ir::Bit::Value(x)]);
        Ok(Expr::new(kind, Ty::Str, span))
    }
}

pub(crate) fn leaves_finally<T>(span: Span) -> C<T> {
    fail(
        span,
        "finally-goes-on",
        "leaving a `finally` here would drop the error that is on its way out: end the `finally`, and do this after the `try`",
    )
}

impl Flow {
    fn then(self, after: &Flow, touched: &[LocalId]) -> Flow {
        if !self.live || !after.live {
            return Flow::dead();
        }
        self.kept(after, touched)
    }
}
