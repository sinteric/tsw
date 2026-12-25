use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, IfStatement, ReturnStatement, Statement,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, LocalId, Stmt, StmtKind};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::Ty;

use super::cond::Test;
use super::flow::Path;
use super::{C, Check, Name, Returns, Var, fail};

pub(crate) struct NewVar {
    pub(crate) mutable: bool,
    pub(crate) read: bool,
    pub(crate) known: Option<Known>,
    pub(crate) fixed: Option<Value>,
    pub(crate) ro_init: Option<Span>,
    pub(crate) frozen: bool,
}

impl<'s> Check<'s> {
    pub(crate) fn fn_body(&mut self, ss: &'s [Statement<'s>], ret: &Ty, span: Span) -> Vec<Stmt> {
        let lam = self.fr().closure.is_some();
        self.f().returns.push(Returns {
            want: Some(ret.clone()),
            gives: None,
            lam,
            each: false,
        });
        let told = self.diags.len();
        let body = self.stmts(ss);
        self.f().returns.pop();
        if *ret != Ty::Void && self.live() && self.diags.len() == told {
            let r = fail::<()>(span, "every-path-returns", "not every path returns a value");
            self.told(r);
        }
        body
    }

    pub(crate) fn stmts(&mut self, ss: &'s [Statement<'s>]) -> Vec<Stmt> {
        let mut out = vec![];
        for s in ss {
            let r = self.stmt(s, &mut out);
            self.told(r);
        }
        out
    }

    pub(crate) fn block(&mut self, s: &'s Statement<'s>) -> Vec<Stmt> {
        match s {
            Statement::BlockStatement(b) => self.stmts(&b.body),
            s => self.stmts(std::slice::from_ref(s)),
        }
    }

    pub(crate) fn test(&mut self, e: &'s Expression<'s>) -> Test {
        let r = self.cond(e);
        self.told(r).unwrap_or_else(|| {
            let flow = self.fr().flow.clone();
            let x = Expr::new(Kind::Bool(true), Ty::Bool, e.span());
            Test {
                x,
                yes: flow.clone(),
                no: flow,
            }
        })
    }

    fn stmt(&mut self, s: &'s Statement<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let span = s.span();
        let kind = match s {
            Statement::EmptyStatement(_) => return Ok(()),
            Statement::VariableDeclaration(v) => return self.var_decl(v, out),
            Statement::ExpressionStatement(es) => {
                out.extend(self.expr_stmt(&es.expression)?);
                return Ok(());
            }
            Statement::ReturnStatement(r) => return self.return_stmt(r, out),
            Statement::SwitchStatement(sw) => return self.switch(sw, out),
            Statement::BlockStatement(b) => StmtKind::Block(self.stmts(&b.body)),
            Statement::IfStatement(i) => self.if_stmt(i)?,
            Statement::WhileStatement(w) => self.while_stmt(w),
            Statement::ForStatement(f) => self.for_stmt(f)?,
            Statement::ForOfStatement(f) => self.for_of(f)?,
            Statement::BreakStatement(b) => {
                self.no_label(b.label.is_some(), span)?;
                self.leave_loop(true, span)?;
                StmtKind::Break
            }
            Statement::ContinueStatement(c) => {
                self.no_label(c.label.is_some(), span)?;
                self.leave_loop(false, span)?;
                StmtKind::Continue
            }
            other => return refused(other),
        };
        out.push(Stmt { kind, span });
        Ok(())
    }

    fn no_label(&self, label: bool, span: Span) -> C<()> {
        if label {
            return fail(span, "no-labels", "labels are not supported");
        }
        Ok(())
    }

    fn if_stmt(&mut self, i: &'s IfStatement<'s>) -> C<StmtKind> {
        if let Statement::EmptyStatement(e) = &i.consequent {
            return fail(
                e.span,
                "valid-syntax",
                "this `;` ends the `if`, so it does nothing: drop the `;`",
            );
        }
        let Test { x: test, yes, no } = self.test(&i.test);
        self.f().flow = yes;
        let then = self.block(&i.consequent);
        let after = std::mem::replace(&mut self.f().flow, no);
        let or = i
            .alternate
            .as_ref()
            .map_or_else(Vec::new, |s| self.block(s));
        self.join_flow(after);
        Ok(StmtKind::If(test, then, or))
    }

    fn return_stmt(&mut self, r: &'s ReturnStatement<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let done = self.returned(r, out);
        self.stop_here();
        let kind = StmtKind::Return(done?);
        out.push(Stmt { kind, span: r.span });
        Ok(())
    }

    fn returned(&mut self, r: &'s ReturnStatement<'s>, out: &mut Vec<Stmt>) -> C<Option<Expr>> {
        let entry = self.fr().returns.last();
        let entry = entry.expect("a body is being checked");
        let (want, lam, each) = (entry.want.clone(), entry.lam, entry.each);
        if self.fr().ctor {
            return fail(
                r.span,
                "no-constructor-return",
                "a constructor does not return: it makes `this`",
            );
        }
        let Some(a) = &r.argument else {
            return match want {
                None => {
                    self.returns(Ty::Void);
                    Ok(None)
                }
                Some(Ty::Void) => Ok(None),
                Some(_) => fail(r.span, "every-path-returns", "missing return value"),
            };
        };
        if want == Some(Ty::Void) {
            let msg = if each {
                "a forEach callback returns nothing: write `return;`"
            } else if lam {
                "this function returns nothing"
            } else {
                "void function returns a value"
            };
            return fail(a.span(), "void-is-not-a-value", msg);
        }
        if let Some(t) = &want {
            if let Expression::AwaitExpression(w) = a {
                let got = self.await_into(w, out)?;
                return self.fit(got, t, a.span()).map(Some);
            }
            self.note_slot(a, false);
            let x = self.expr_as(a, t)?;
            self.gives(t, &x);
            return Ok(Some(x));
        }
        let x = self.expr(a, None)?;
        let ty = match x.ty.clone() {
            Ty::NullLit => {
                return fail(
                    a.span(),
                    "null-with-a-type",
                    "this function returns `null` first: give it a return type, `(...): T | null => ...`",
                );
            }
            Ty::Void => return fail(a.span(), "void-is-not-a-value", "void value"),
            t => t.value(),
        };
        let first = self.exact(&ty, &x);
        self.f()
            .returns
            .last_mut()
            .expect("a body is being checked")
            .gives = Some(first);
        self.returns(ty.clone());
        Ok(Some(self.convert(x, &ty)))
    }

    fn gives(&mut self, ty: &Ty, x: &Expr) {
        let entry = self.f().returns.last_mut();
        let Some(all) = entry.expect("a body is being checked").gives.take() else {
            return;
        };
        let all = self.both(all, &self.exact(ty, x));
        let entry = self.f().returns.last_mut();
        entry.expect("a body is being checked").gives = Some(all);
    }

    fn returns(&mut self, t: Ty) {
        let entry = self.f().returns.last_mut();
        entry.expect("a body is being checked").want = Some(t);
    }

    pub(crate) fn declare(&mut self, b: &'s BindingIdentifier<'s>, id: LocalId, new: &NewVar) {
        self.f().locals[id].cell = self.sharing.cells.contains(&b.span.start);
        self.bind_var(
            b,
            Var {
                id,
                mutable: new.mutable,
                last: self.sharing.last.get(&b.span.start).copied().unwrap_or(0),
                read: new.read.then_some(b.span.end),
                known: new.known.clone(),
                fixed: new.fixed.clone(),
                ro_init: new.ro_init,
                frozen: new.frozen,
            },
        );
    }

    pub(crate) fn no_names(&mut self, p: &'s BindingPattern<'s>) {
        for b in p.get_binding_identifiers() {
            if let Some(sym) = b.symbol_id.get() {
                self.f().names.entry(sym).or_insert(Name::Bad);
            }
        }
    }

    pub(crate) fn declared_kind(v: &VariableDeclaration<'_>) -> C<bool> {
        match v.kind {
            VariableDeclarationKind::Let => Ok(true),
            VariableDeclarationKind::Const => Ok(false),
            _ => fail(v.span, "let-or-const", "use let or const"),
        }
    }

    pub(crate) fn var_decl(
        &mut self,
        v: &'s VariableDeclaration<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let mutable = Self::declared_kind(v);
        let awaited = v.declarations.iter().find_map(|d| match &d.init {
            Some(Expression::AwaitExpression(a)) if v.declarations.len() > 1 => Some(a.span),
            _ => None,
        });
        let mutable = match (mutable, awaited) {
            (Ok(_), Some(span)) => fail(
                span,
                "await-alone",
                "an `await` declares one variable: `const a = await f(...);` on its own line, then the others",
            ),
            (m, _) => m,
        };
        for d in &v.declarations {
            if let Ok(mutable) = mutable {
                let r = match &d.id {
                    BindingPattern::BindingIdentifier(b) => self.one_var(d, b, mutable, out),
                    _ => self.destructure(d, mutable, out),
                };
                self.told(r);
            }
            self.no_names(&d.id);
        }
        mutable.map(|_| ())
    }

    fn one_var(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        b: &'s BindingIdentifier<'s>,
        mutable: bool,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let Some(init) = &d.init else {
            return fail(
                d.span,
                "start-with-a-value",
                "a variable needs an initial value",
            );
        };
        let written = match &d.type_annotation {
            Some(ta) => Some(self.resolve(&ta.type_annotation)?),
            None => None,
        };
        if let Expression::ArrowFunctionExpression(f) = unparen(init)
            && !(mutable && written.is_some())
        {
            let typed = match &written {
                None => None,
                Some(Ty::Fn(k)) => Some(*k),
                Some(t) => {
                    return fail(
                        d.span,
                        "type-mismatch",
                        format!("a function is not {}", self.name(t)),
                    );
                }
            };
            if !typed.is_some_and(|k| self.t.fns[k].asy) {
                return self.define_local(b, f, mutable, typed, d.span);
            }
        }
        let x = self.initial(init, written.as_ref(), out)?;
        let ty = match x.ty.clone() {
            Ty::NullLit => {
                return fail(
                    d.span,
                    "null-with-a-type",
                    "`null` needs a type: `let x: T | null = null`",
                );
            }
            Ty::Void => return fail(d.span, "void-is-not-a-value", "void value"),
            t => t,
        };
        let assigned = self.assigned(&ty, &x);
        let known = x.known.clone().filter(|k| !(mutable && k.fresh));
        let new = NewVar {
            mutable,
            read: written.is_none() && matches!(x.kind, Kind::Index(..)),
            known: known.filter(|_| written.is_none()),
            fixed: if mutable || written.is_some() {
                None
            } else {
                self.constant(init)
            },
            ro_init: (written.is_none() && ty.readonly()).then(|| init.span()),
            frozen: self.alias_frozen(init, &ty)?,
        };
        let id = self.let_value(x, &ty, b, &new, d.span, out);
        let path = Path {
            root: id,
            names: vec![],
        };
        if let Some(f) = assigned {
            self.f().flow.learn(&path, f);
        }
        Ok(())
    }

    pub(crate) fn initial(
        &mut self,
        init: &'s Expression<'s>,
        written: Option<&Ty>,
        out: &mut Vec<Stmt>,
    ) -> C<Expr> {
        if let Expression::AwaitExpression(a) = init {
            let got = self.await_into(a, out)?;
            return match written {
                Some(t) => self.fit(got, t, init.span()),
                None => Ok(got),
            };
        }
        self.note_slot(init, false);
        match written {
            Some(t) => self.expr_as(init, t),
            None => self.expr(init, None),
        }
    }

    pub(crate) fn let_value(
        &mut self,
        x: Expr,
        ty: &Ty,
        b: &'s BindingIdentifier<'s>,
        new: &NewVar,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> LocalId {
        let waited = match (&x.kind, out.last()) {
            (
                Kind::Local(id),
                Some(Stmt {
                    kind: StmtKind::Wait(Some(at), _),
                    ..
                }),
            ) if id == at && x.ty == *ty => Some(*id),
            _ => None,
        };
        if let Some(id) = waited.filter(|_| !self.sharing.cells.contains(&b.span.start)) {
            self.declare(b, id, new);
            return id;
        }
        let id = self.new_local(ty.clone());
        self.declare(b, id, new);
        let kind = StmtKind::Let(id, self.convert(x, ty));
        out.push(Stmt { kind, span });
        id
    }

    pub(crate) fn expr_stmt(&mut self, e: &'s Expression<'s>) -> C<Vec<Stmt>> {
        let mut out = vec![];
        self.expr_stmt_into(e, &mut out)?;
        Ok(out)
    }

    fn expr_stmt_into(&mut self, e: &'s Expression<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let x = match unparen(e) {
            Expression::AssignmentExpression(a) => return self.assign(a, out),
            Expression::UpdateExpression(u) => return self.update(u, out),
            Expression::SequenceExpression(s) => {
                for x in &s.expressions {
                    self.no_await_here(x)?;
                    self.expr_stmt_into(x, out)?;
                }
                return Ok(());
            }
            Expression::AwaitExpression(a) => {
                let x = self.await_into(a, out)?;
                return self.not_ignored(&x.ty, e.span());
            }
            x @ Expression::CallExpression(_) => {
                self.note_slot(x, true);
                self.expr(x, None)?
            }
            Expression::ChainExpression(ch) => return self.optional_chain(ch),
            other => {
                return fail(
                    other.span(),
                    "statement-does-something",
                    "this expression does nothing as a statement",
                );
            }
        };
        self.not_ignored(&x.ty, e.span())?;
        out.push(Stmt {
            kind: StmtKind::Expr(x),
            span: e.span(),
        });
        Ok(())
    }

    pub(crate) fn not_ignored(&self, t: &Ty, span: Span) -> C<()> {
        let (Ty::Union(u, _) | Ty::Variant(u, ..) | Ty::Cases(u, ..)) = t else {
            return Ok(());
        };
        let def = &self.t.unions[*u];
        if !def.variants.iter().any(|v| v.kind == "err") {
            return Ok(());
        }
        fail(
            span,
            "no-ignored-result",
            format!(
                "this {} may be an error and is ignored: handle it (`switch (r.kind)` or `if (r.kind === \"err\")`)",
                def.name
            ),
        )
    }
}

fn refused(s: &Statement<'_>) -> C<()> {
    let span = s.span();
    match s {
        Statement::LabeledStatement(_) => fail(
            span,
            "no-labels",
            "labels are not supported: `break` and `continue` act on the nearest loop; to leave an outer loop, move the inner loop into a function and return",
        ),
        Statement::ThrowStatement(_) => fail(span, "no-throw", "throw is not supported"),
        Statement::TryStatement(_) => fail(span, "no-try", "try is not supported"),
        Statement::FunctionDeclaration(_) => fail(
            span,
            "known-statement",
            "nested functions are not supported yet",
        ),
        Statement::ForInStatement(_) => fail(span, "known-statement", "for-in is not allowed"),
        Statement::DoWhileStatement(_) => {
            fail(span, "known-statement", "do-while is not supported yet")
        }
        _ => fail(span, "known-statement", "statement not supported"),
    }
}
