use std::collections::HashMap;

use oxc_ast::ast::{
    BindingPattern, DoWhileStatement, Expression, ForOfStatement, ForStatement, ForStatementInit,
    ForStatementLeft, WhileStatement,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, ForOf, Kind, Loop, Stmt, StmtKind};
use crate::leaves::Set;
use crate::types::Ty;

use super::cond::Test;
use super::destructure::From;
use super::flow::{Fact, Flow};
use super::stmt::NewVar;
use super::tries::leaves_finally;
use super::widen::Origin;
use super::{C, Check, LoopFlow, fail, fail_fix};

impl<'s> Check<'s> {
    pub(crate) fn run_loop<T>(
        &mut self,
        at: Span,
        mut body: impl FnMut(&mut Self) -> (T, Flow),
    ) -> T {
        let key = (self.frames.len(), at.start);
        let mut head = self.fr().flow.clone();
        if let Some(known) = self.heads.get(&key).filter(|h| h.live && head.live) {
            head = self.join(head, known.clone());
        }
        let mut before: Option<(Flow, HashMap<_, _>, usize)> = None;
        loop {
            self.f().flow = head.clone();
            let m = self.mark();
            self.f().loops.push(LoopFlow::default());
            let (made, exit) = body(self);
            let own = self.f().loops.pop().expect("the loop pushed above");
            let back = self.take_flow();
            let next = self.join(head.clone(), back);
            if next == head {
                let wrong = self.diags.len() - m.diags;
                let free = match before.take() {
                    Some((own, heads, fewest)) if wrong >= fewest => {
                        self.refused_loops.insert(key);
                        self.heads = heads;
                        Some(own)
                    }
                    None if wrong > 0 && !self.refused_loops.contains(&key) => {
                        before = Some((head.clone(), self.heads.clone(), wrong));
                        Some(self.unlearned(&head, at))
                    }
                    _ => None,
                };
                if let Some(other) = free.filter(|f| *f != head) {
                    self.undo(&m);
                    head = other;
                    continue;
                }
                self.heads.insert(key, head);
                self.f().flow = self.join(exit, own.breaks);
                return made;
            }
            self.undo(&m);
            head = next;
        }
    }

    fn unlearned(&self, head: &Flow, at: Span) -> Flow {
        let sets = &self.sharing.sets;
        let from = sets.partition_point(|s| s.at < at.start);
        let inside = sets[from..].iter().take_while(|s| s.at < at.end);
        let (whole, fields): (Vec<&Set>, Vec<&Set>) = inside.partition(|s| s.declared.is_some());
        let changed = |start: u32| whole.iter().any(|s| s.declared == Some(start));
        let declared = self
            .fr()
            .declared
            .iter()
            .filter(|(_, start)| changed(*start));
        let changed: Vec<_> = declared.map(|(id, _)| *id).collect();
        head.without(&changed, !fields.is_empty())
    }

    pub(crate) fn join_continues(&mut self) {
        let own = self.f().loops.last_mut().expect("a loop is being checked");
        let continues = std::mem::take(&mut own.continues);
        self.join_flow(continues);
    }

    pub(crate) fn leave_loop(&mut self, out: bool, span: Span) -> C<()> {
        let at = self.fr().loops.iter().rposition(|l| out || !l.switch);
        let Some(at) = at else {
            return fail(span, "known-statement", "break/continue outside a loop");
        };
        if self.finally_at().is_some_and(|k| at < k) {
            self.stop_here();
            return leaves_finally(span);
        }
        let flow = self.take_flow();
        let own = &mut self.f().loops[at];
        let slot = if out {
            &mut own.breaks
        } else {
            &mut own.continues
        };
        let before = std::mem::take(slot);
        let joined = self.join(before, flow);
        let own = &mut self.f().loops[at];
        if out {
            own.breaks = joined;
        } else {
            own.continues = joined;
        }
        Ok(())
    }

    pub(crate) fn while_stmt(&mut self, w: &'s WhileStatement<'s>) -> StmtKind {
        let made = self.run_loop(w.span, |s| {
            let Test { x: test, yes, no } = s.test(&w.test);
            s.f().flow = yes;
            let body = s.block(&w.body);
            s.join_continues();
            let made = Loop {
                test: Some(test),
                after: false,
                step: vec![],
                body,
            };
            (made, no)
        });
        StmtKind::Loop(Box::new(made))
    }

    pub(crate) fn do_while(&mut self, w: &'s DoWhileStatement<'s>) -> StmtKind {
        let made = self.run_loop(w.span, |s| {
            let body = s.block(&w.body);
            s.join_continues();
            let Test { x: test, yes, no } = s.test(&w.test);
            s.f().flow = yes;
            let made = Loop {
                test: Some(test),
                after: true,
                step: vec![],
                body,
            };
            (made, no)
        });
        StmtKind::Loop(Box::new(made))
    }

    pub(crate) fn for_stmt(&mut self, f: &'s ForStatement<'s>) -> C<StmtKind> {
        let mut out = vec![];
        match &f.init {
            None => {}
            Some(ForStatementInit::VariableDeclaration(v)) => self.var_decl(v, &mut out)?,
            Some(other) => {
                let e = other.to_expression();
                self.no_await_here(e)?;
                out.extend(self.expr_stmt(e)?);
            }
        }
        if let Some(u) = &f.update {
            self.no_await_here(u)?;
        }
        let made = self.run_loop(f.span, |s| {
            let (test, no) = match &f.test {
                Some(t) => {
                    let Test { x: test, yes, no } = s.test(t);
                    s.f().flow = yes;
                    (Some(test), no)
                }
                None => (None, Flow::dead()),
            };
            let body = s.block(&f.body);
            s.join_continues();
            let step = f.update.as_ref().and_then(|u| {
                let r = s.expr_stmt(u);
                s.told(r)
            });
            let step = step.unwrap_or_default();
            let made = Loop {
                test,
                after: false,
                step,
                body,
            };
            (made, no)
        });
        out.push(Stmt {
            kind: StmtKind::Loop(Box::new(made)),
            span: f.span,
        });
        Ok(StmtKind::Block(out))
    }

    fn for_of_var(f: &'s ForOfStatement<'s>) -> C<(&'s BindingPattern<'s>, bool)> {
        if f.r#await {
            return fail(
                f.span,
                "no-for-await",
                "`for await` is not supported: loop with `for (const x of xs)` and write `const v = await f(x);` inside",
            );
        }
        let ForStatementLeft::VariableDeclaration(v) = &f.left else {
            return fail(
                f.left.span(),
                "for-of-declares",
                "for-of declares its variable: `for (const x of xs)`",
            );
        };
        let mutable = Self::declared_kind(v)?;
        let [d] = v.declarations.as_slice() else {
            return fail(v.span, "for-of-declares", "for-of declares one variable");
        };
        Ok((&d.id, mutable))
    }

    fn for_of_items(&mut self, e: &'s Expression<'s>) -> C<(Expr, Fact)> {
        let list = self.expr(e, None)?;
        let list = self.match_texts(list);
        match &list.ty {
            t if self.walkable(t) => {
                let none = Fact::bare(Ty::Never);
                Ok((list, none))
            }
            Ty::Str | Ty::Lits(_) => {
                let one = Fact::new(Ty::Str, None);
                Ok((self.convert(list, &Ty::Str), one))
            }
            Ty::Array(..) => {
                let el = Fact::element(&list.ty);
                Ok((list, el))
            }
            t if self.t.record(t).is_some() => {
                let text = self.text(e.span());
                let entries = format!("Object.entries({text})");
                fail_fix(
                    e.span(),
                    "for-of-arrays",
                    format!("go through the keys and values: `for (const [k, v] of {entries})`"),
                    Some((e.span(), entries)),
                )
            }
            t if matches!(t.there(), Ty::Mix(..)) => self.one_part_first(t, e.span()),
            t => fail(
                e.span(),
                "for-of-arrays",
                format!(
                    "for-of loops over arrays, strings, maps and sets, and this is {}: loop with an index, `for (let i = 0; i < n; i++)`",
                    self.name(t)
                ),
            ),
        }
    }

    pub(crate) fn for_of(&mut self, f: &'s ForOfStatement<'s>) -> C<StmtKind> {
        let (p, mutable) = Self::for_of_var(f)?;
        let items = self.for_of_items(&f.right);
        let Some((list, el)) = self.told(items) else {
            self.no_names(p);
            let item = |s: &mut Self| (s.block(&f.body), Flow::dead());
            self.run_loop(f.span, item);
            return Ok(StmtKind::Block(vec![]));
        };
        if self.walkable(&list.ty) {
            return self.for_of_walk(f, (p, mutable), list);
        }
        let held = self.new_local(list.ty.clone());
        let at = self.new_local(Ty::I64);
        let frozen = self.alias_frozen(&f.right, &el.ty)?;
        let whole = Origin::of(&f.right).element();
        let new = NewVar {
            mutable,
            read: false,
            known: el.known.clone().filter(|k| !(mutable && k.fresh)),
            fixed: None,
            ro_init: None,
            frozen,
            loose: el.ty == Ty::I64 && self.loose_origin(&whole),
        };
        let (item, body) = self.run_loop(f.span, |s| {
            let done = s.fr().flow.clone();
            let item = s.new_local(el.ty.clone());
            let mut body = vec![];
            if let BindingPattern::BindingIdentifier(b) = p {
                s.declare(b, item, &new);
                s.note_origin(b, Some(whole.clone()));
            } else {
                let x = Expr::new(Kind::Local(item), el.ty.clone(), p.span());
                let from = From::item(x.with(el.known.clone()), whole.clone(), frozen);
                let r = s.bind(p, from, mutable, &mut body);
                s.told(r);
                s.no_names(p);
            }
            body.extend(s.block(&f.body));
            s.join_continues();
            ((item, body), done)
        });
        Ok(StmtKind::Each(Box::new(ForOf {
            list,
            item,
            held,
            at,
            body,
        })))
    }
}
