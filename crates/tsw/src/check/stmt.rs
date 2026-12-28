use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, ChainElement, Expression, IfStatement, ReturnStatement,
    Statement, UnaryOperator, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, LocalId, Stmt, StmtKind};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Nil, Ty};

use super::assign::Gives;
use super::chosen::alone;
use super::cond::Test;
use super::destructure::Holds;
use super::flow::{Fact, Path, Root};
use super::infer::Code;
use super::resolve::is_never;
use super::unknown::is_unknown;
use super::widen::Origin;
use super::{C, Check, Goal, Name, Returns, Unset, Var, fail};

pub(crate) struct NewVar {
    pub(crate) mutable: bool,
    pub(crate) read: bool,
    pub(crate) known: Option<Known>,
    pub(crate) fixed: Option<Value>,
    pub(crate) ro_init: Option<Span>,
    pub(crate) frozen: bool,
    pub(crate) loose: bool,
    pub(crate) unset: Option<Unset>,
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
            unset: None,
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
            steps: false,
            told: None,
        }
    }

    pub(crate) fn stmts(&mut self, ss: &'s [Statement<'s>]) -> Vec<Stmt> {
        let mut out = vec![];
        let mut later = self.local_order(ss);
        for (i, s) in ss.iter().enumerate() {
            self.define_locals(&mut later, i, &mut out);
            if self.never_runs() {
                continue;
            }
            let doubts = self.doubts.len();
            let r = self.stmt(s, &mut out);
            self.told(r);
            let end = ss.last().map_or(0, |s| s.span().end);
            self.doubt_until(doubts, end);
        }
        self.define_locals(&mut later, ss.len(), &mut out);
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
        if r.is_err() {
            self.doubt(e.span());
        }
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
                self.chooses(es)?;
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
            Statement::BreakStatement(b) => self.leave_loop(true, b.label.as_ref(), span)?,
            Statement::ContinueStatement(c) => self.leave_loop(false, c.label.as_ref(), span)?,
            Statement::LabeledStatement(l) => self.labelled_stmt(l)?,
            Statement::ThrowStatement(t) => self.throw_stmt(t)?,
            Statement::TryStatement(t) => self.try_stmt(t)?,
            other => return refused(other),
        };
        out.push(Stmt { kind, span });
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
            .and_then(|()| self.returned(r));
        self.stop_here();
        let kind = StmtKind::Return(done?);
        out.push(Stmt { kind, span: r.span });
        Ok(())
    }

    fn returned(&mut self, r: &'s ReturnStatement<'s>) -> C<Option<Expr>> {
        let entry = self.fr().returns.last();
        let entry = entry.expect("a body is being checked");
        let (want, found) = (entry.want.clone(), entry.found.clone());
        let (lam, goal) = (entry.lam, entry.goal);
        if entry.steps {
            return Self::nothing_returned(r);
        }
        if self.fr().ctor {
            return fail(
                r.span,
                "no-constructor-return",
                "a constructor does not return: it makes `this`",
            );
        }
        let Some(want) = want else {
            return self.found_return(r, found);
        };
        let Some(a) = &r.argument else {
            return match want {
                Ty::Void => Ok(None),
                _ => fail(r.span, "every-path-returns", "missing return value"),
            };
        };
        if self.holds_nothing(&want) {
            let msg = if goal == Goal::Nothing {
                "a forEach callback returns nothing: write `return;`"
            } else if lam {
                "this function returns nothing"
            } else {
                "void function returns a value"
            };
            return fail(a.span(), "void-is-not-a-value", msg);
        }
        if let Some(told) = self.fr().returns.last().and_then(|r| r.told.clone()) {
            return self.told_answer(a, &told).map(Some);
        }
        if goal == Goal::Test {
            return self.tested(a).map(Some);
        }
        self.initial(a, Some(&want)).map(Some)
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
                unset: new.unset,
                pending: false,
            },
        );
    }

    pub(crate) fn is_set(&self, b: &BindingIdentifier<'s>) -> bool {
        self.sharing.last.contains_key(&b.span.start)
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
        for d in &v.declarations {
            let name = d.id.get_binding_identifier();
            if name.is_some_and(|b| self.moved.contains(&b.span.start)) {
                continue;
            }
            if let Ok(mutable) = mutable {
                let r = match &d.id {
                    BindingPattern::BindingIdentifier(b) => self.one_var(d, b, mutable, out),
                    _ => self.destructure(d, Holds::of(mutable), out),
                };
                self.told(r);
            }
            self.no_names(&d.id);
        }
        mutable.map(|_| ())
    }

    pub(crate) fn one_var(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        b: &'s BindingIdentifier<'s>,
        mutable: bool,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let Some(init) = &d.init else {
            return self.empty_var(d, b, out);
        };
        let written = match &d.type_annotation {
            Some(ta) if mutable => Some(self.resolve(&ta.type_annotation)?),
            Some(ta) => Some(self.result_type(&ta.type_annotation)?),
            None => None,
        };
        if let Expression::ArrowFunctionExpression(f) = unparen(init)
            && !(mutable && written.is_some())
        {
            let typed = self.arrow_place(d, written.as_ref())?;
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
        let x = self.initial(init, written.as_ref())?;
        let ty = match written.clone().unwrap_or_else(|| x.ty.clone()) {
            Ty::NullLit => {
                return fail(
                    d.span,
                    "null-with-a-type",
                    "`null` needs a type: `let x: T | null = null`",
                );
            }
            t if self.holds_nothing(&t) => {
                return fail(d.span, "void-is-not-a-value", "void value");
            }
            t => t,
        };
        let assigned = self.assigned(&ty, &x);
        let known = x.known.clone().filter(|k| !(mutable && k.fresh));
        let new = NewVar {
            mutable,
            read: written.is_none() && self.is_an_element(&x),
            known: known.filter(|_| written.is_none()),
            fixed: if mutable || written.is_some() {
                None
            } else {
                self.constant(init)
            },
            ro_init: (written.is_none() && ty.readonly()).then(|| init.span()),
            frozen: self.alias_frozen(init, &ty)?,
            loose: written.is_none() && self.loose(init, &x),
            unset: None,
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

    pub(crate) fn written_place(&mut self, d: &'s VariableDeclarator<'s>) -> C<Option<usize>> {
        let written = match &d.type_annotation {
            Some(ta) => Some(self.resolve(&ta.type_annotation)?),
            None => None,
        };
        self.arrow_place(d, written.as_ref())
    }

    fn arrow_place(&self, d: &'s VariableDeclarator<'s>, written: Option<&Ty>) -> C<Option<usize>> {
        match written {
            None => Ok(None),
            Some(Ty::Fn(k)) => Ok(Some(*k)),
            Some(t) if is_unknown(t) => {
                self.function_kept(d.init.as_ref().map_or(d.span, GetSpan::span))
            }
            Some(t) => fail(
                d.span,
                "type-mismatch",
                format!("a function is not {}", self.name(t)),
            ),
        }
    }

    fn empty_var(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        b: &'s BindingIdentifier<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let Some(ta) = &d.type_annotation else {
            let n = b.name.as_str();
            return fail(
                d.span,
                "write-types",
                format!("a variable that gets its value later needs its type: `let {n}: T;`"),
            );
        };
        let ty = self.resolve(&ta.type_annotation)?;
        let null = ty.nil() == Some(Nil::Null) || self.holds_unknown(&ty);
        let unset = Unset {
            null_goes: null.then_some(ta.span.end),
        };
        let new = NewVar {
            mutable: true,
            unset: Some(unset),
            ..NewVar::constant()
        };
        let none = Expr::new(Kind::Null, ty.clone(), d.span);
        self.let_value(none, &ty, b, &new, d.span, out);
        Ok(())
    }

    pub(crate) fn initial(&mut self, init: &'s Expression<'s>, written: Option<&Ty>) -> C<Expr> {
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
            Expression::AssignmentExpression(a) => {
                return self.assign(a, Gives::Nothing, out).map(|_| ());
            }
            Expression::UpdateExpression(u) => {
                return self.update(u, Gives::Nothing, out).map(|_| ());
            }
            Expression::SequenceExpression(s) => {
                for x in &s.expressions {
                    self.expr_stmt_into(x, out)?;
                }
                return Ok(());
            }
            x @ Expression::AwaitExpression(a) => {
                self.note_places(a, vec![]);
                self.expr(x, None)?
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
            Expression::YieldExpression(y) => {
                let kind = self.yielded(y)?;
                out.push(Stmt { kind, span: y.span });
                return Ok(());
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
            x @ Expression::NewExpression(n) => self.made_alone(n, x)?,
            x @ Expression::TSSatisfiesExpression(s) if is_never(&s.type_annotation) => {
                self.expr(x, None)?
            }
            other => return alone(other.span()),
        };
        self.not_ignored(&x.ty, e.span())?;
        self.not_unasked(&x, e.span())?;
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
        Statement::ForInStatement(_) => fail(
            span,
            "known-statement",
            "`for ... in` is not part of the language: go through the values with `for (const x of xs)`, and through the keys of a `Record` with `for (const k of Object.keys(r))`",
        ),
        _ => fail(span, "known-statement", "statement not supported"),
    }
}
