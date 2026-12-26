use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, ChainElement, Expression, IfStatement, ReturnStatement,
    Statement, UnaryOperator, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, LocalId, Stmt, StmtKind};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::Ty;

use super::cond::Test;
use super::flow::{Fact, Path, Root};
use super::infer::Code;
use super::widen::Origin;
use super::{C, Check, Goal, Name, Returns, Var, fail};

pub(crate) struct NewVar {
    pub(crate) mutable: bool,
    pub(crate) read: bool,
    pub(crate) known: Option<Known>,
    pub(crate) fixed: Option<Value>,
    pub(crate) ro_init: Option<Span>,
    pub(crate) frozen: bool,
    pub(crate) loose: bool,
}

impl NewVar {
    pub(crate) fn constant() -> NewVar {
        NewVar {
            mutable: false,
            read: false,
            known: None,
            fixed: None,
            ro_init: None,
            frozen: false,
            loose: false,
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn fn_body(
        &mut self,
        ss: &'s [Statement<'s>],
        want: Option<&Ty>,
        span: Span,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        let returns = self.returns(want, false);
        self.body_of(ss, returns, span)
    }

    pub(crate) fn returns(&self, want: Option<&Ty>, arrow: bool) -> Returns<'s> {
        let (hint, want) = want
            .cloned()
            .map_or((None, None), |t| match self.t.open(&t) {
                true => (Some(t), None),
                false => (None, Some(t)),
            });
        Returns {
            want,
            hint,
            found: None,
            gives: None,
            lam: self.fr().closure.is_some(),
            arrow,
            goal: Goal::Value,
            from: vec![],
            last: None,
        }
    }

    pub(crate) fn stmts(&mut self, ss: &'s [Statement<'s>]) -> Vec<Stmt> {
        let mut out = vec![];
        let later = self.local_order(ss);
        for (i, s) in ss.iter().enumerate() {
            self.define_locals(&later, i, &mut out);
            if self.never_runs() {
                continue;
            }
            let r = self.stmt(s, &mut out);
            self.told(r);
        }
        self.define_locals(&later, ss.len(), &mut out);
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
            Statement::EmptyStatement(_) | Statement::FunctionDeclaration(_) => return Ok(()),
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
            Statement::DoWhileStatement(w) => self.do_while(w),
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
            Statement::ThrowStatement(t) => self.throw_stmt(t)?,
            Statement::TryStatement(t) => self.try_stmt(t)?,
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
        let done = self
            .stays_in_finally(r.span)
            .and_then(|()| self.returned(r, out));
        self.stop_here();
        let kind = StmtKind::Return(done?);
        out.push(Stmt { kind, span: r.span });
        Ok(())
    }

    fn returned(&mut self, r: &'s ReturnStatement<'s>, out: &mut Vec<Stmt>) -> C<Option<Expr>> {
        let entry = self.fr().returns.last();
        let entry = entry.expect("a body is being checked");
        let (want, found) = (entry.want.clone(), entry.found.clone());
        let (lam, goal) = (entry.lam, entry.goal);
        if self.fr().ctor {
            return fail(
                r.span,
                "no-constructor-return",
                "a constructor does not return: it makes `this`",
            );
        }
        let Some(want) = want else {
            return self.found_return(r, found, out);
        };
        let Some(a) = &r.argument else {
            return match want {
                Ty::Void => Ok(None),
                _ => fail(r.span, "every-path-returns", "missing return value"),
            };
        };
        if want == Ty::Void {
            let msg = if goal == Goal::Nothing {
                "a forEach callback returns nothing: write `return;`"
            } else if lam {
                "this function returns nothing"
            } else {
                "void function returns a value"
            };
            return fail(a.span(), "void-is-not-a-value", msg);
        }
        if goal == Goal::Test && !matches!(a, Expression::AwaitExpression(_)) {
            return self.tested(a).map(Some);
        }
        self.initial(a, Some(&want), out).map(Some)
    }

    pub(crate) fn declare(&mut self, b: &'s BindingIdentifier<'s>, id: LocalId, new: &NewVar) {
        self.f().locals[id].cell = self.sharing.cells.contains(&b.span.start);
        self.f().declared.push((id, b.span.start));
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
                loose: new.loose,
            },
        );
    }

    pub(crate) fn no_names(&mut self, p: &'s BindingPattern<'s>) {
        for b in p.get_binding_identifiers() {
            self.no_name(b);
        }
    }

    pub(crate) fn no_name(&mut self, b: &BindingIdentifier<'s>) {
        if let Some(sym) = b.symbol_id.get() {
            self.f().names.entry(sym).or_insert(Name::Bad);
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
            if mutable {
                let name = b.name.as_str();
                return fail(
                    d.span,
                    "local-function-const",
                    format!(
                        "a `let` that holds a function needs its type, `let {name}: (x: i64) => i64 = ...`; a local function that does not change is a const, `const {name} = (...) => ...`"
                    ),
                );
            }
            return self.define_local(b, Code::Arrow(f, None), typed, out);
        }
        let x = self.initial(init, written.as_ref(), out)?;
        let ty = match written.clone().unwrap_or_else(|| x.ty.clone()) {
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
            loose: written.is_none() && self.loose(init, &x),
        };
        if written.is_none() {
            self.note_origin(b, Some(Origin::of(init)));
        }
        let parts = match written {
            Some(_) => vec![],
            None => self.given_parts(&x),
        };
        let id = self.let_value(x, &ty, b, &new, d.span, out);
        let path = Path {
            root: Root::Local(id),
            names: vec![],
        };
        if let Some(f) = assigned {
            self.f().flow.learn(&path, f);
        }
        for (name, f) in parts {
            let path = Path {
                root: Root::Local(id),
                names: vec![&name],
            };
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
            Some(t) if !self.t.open(t) => self.expr_as(init, t),
            hint => self.expr(init, hint),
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
            Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)) => {
                return self.super_call(c, out);
            }
            x @ Expression::CallExpression(_) => {
                self.note_slot(x, true);
                self.expr(x, None)?
            }
            x @ Expression::ChainExpression(ch)
                if matches!(ch.expression, ChainElement::CallExpression(_)) =>
            {
                self.note_slot(x, true);
                self.expr(x, None)?
            }
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::Delete => {
                if self.record_delete(u, out)? {
                    return Ok(());
                }
                return fail(
                    u.span,
                    "known-operator",
                    "`delete` is not allowed: an object keeps its fields. Give the field a type with `| null` and set it to `null`",
                );
            }
            other => {
                return fail(
                    other.span(),
                    "statement-does-something",
                    "this expression does nothing as a statement",
                );
            }
        };
        self.not_ignored(&x.ty, e.span())?;
        let ends = self.ends_here(&x, e)?;
        out.push(Stmt {
            kind: StmtKind::Expr(x),
            span: e.span(),
        });
        if ends {
            self.stop_here();
        }
        Ok(())
    }

    pub(crate) fn not_ignored(&self, t: &Ty, span: Span) -> C<()> {
        let (Ty::Union(u, _) | Ty::Cases(u, ..)) = t else {
            return Ok(());
        };
        let def = &self.t.unions[*u];
        let err = Some(Value::Str("err".into()));
        if !(0..def.variants.len()).any(|v| self.t.kind_of(*u, v) == err) {
            return Ok(());
        }
        let tag = &def.tag;
        fail(
            span,
            "no-ignored-result",
            format!(
                "this {} may be an error and is ignored: handle it (`switch (r.{tag})` or `if (r.{tag} === \"err\")`)",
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
        Statement::ForInStatement(_) => fail(
            span,
            "known-statement",
            "`for ... in` is not part of the language: go through the values with `for (const x of xs)`, and through the keys of a `Record` with `for (const k of Object.keys(r))`",
        ),
        _ => fail(span, "known-statement", "statement not supported"),
    }
}
