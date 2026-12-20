use std::collections::HashMap;

use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BinaryOperator, BindingPattern,
    ComputedMemberExpression, Expression, ForOfStatement, ForStatement, ForStatementInit,
    ForStatementLeft, IdentifierReference, IfStatement, NewExpression, ReturnStatement,
    SimpleAssignmentTarget, Statement, StaticMemberExpression, SwitchStatement, UpdateOperator,
    VariableDeclaration, VariableDeclarationKind, WhileStatement,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::ma;
use crate::syntax::{
    and_nonnull, count_awaits, count_awaits_switch, ident_of, is_await_stmt, jumps_out, kind_test,
    or_isnull, unparen,
};
use crate::types::{Label, Local, Ro, Ty};
use crate::{R, err, err_rule};

impl<'s> Cx<'s> {
    pub(crate) fn new_expr(&mut self, x: &'s NewExpression<'s>) -> R<Ty> {
        let Expression::Identifier(id) = &x.callee else {
            return err(x.span, "`new` needs a class name");
        };
        let name = id.name.as_str();
        let mut args = vec![];
        for a in &x.arguments {
            let Some(e) = a.as_expression() else {
                return err(x.span, "spread arguments are not supported");
            };
            args.push(e);
        }
        let generic = self.generic_new(name, x.type_arguments.as_deref(), &args, x.span)?;
        let found = match generic {
            Some(Ty::Struct(st, _)) => Some(st),
            _ => self
                .structs
                .iter()
                .position(|s| s.name == name && s.cls.is_some()),
        };
        let Some(st) = found else {
            return err_rule(
                x.span,
                "no-new-resource",
                format!("`{name}` is not a class"),
            );
        };
        if generic.is_none() && x.type_arguments.is_some() {
            return err(
                x.span,
                format!("`{name}` has no type parameters: write `new {name}(...)`"),
            );
        }
        let ci = self.structs[st].cls.unwrap();
        let params = self.classes[ci].ctor_params.clone();
        let ctor = self.classes[ci].ctor;
        if !self.args_fit(Some(ctor), args.len(), params.len()) {
            return err(
                x.span,
                format!("`new {name}` takes {} argument(s)", params.len()),
            );
        }
        for (e, p) in args.iter().zip(&params) {
            self.expr_as(e, p)?;
        }
        self.fill_defaults(Some(ctor), args.len(), &params, x.span)?;
        self.e(I::Call(ctor));
        Ok(Ty::Struct(st, Ro::Mut))
    }

    pub(crate) fn class_of(&self, t: &Ty) -> Option<usize> {
        match t {
            Ty::Struct(i, _) => self.structs[*i].cls,
            _ => None,
        }
    }

    pub(crate) fn must_use(&self, t: &Ty) -> Option<String> {
        let u = match t {
            Ty::Union(u, _) | Ty::Variant(u, _, _) => *u,
            _ => return None,
        };
        if self.unions[u].variants.iter().any(|v| v.kind == "err") {
            Some(self.unions[u].name.clone())
        } else {
            None
        }
    }

    pub(crate) fn stmts(&mut self, ss: &'s [Statement<'s>]) -> R<()> {
        let base = self.scopes.len();
        self.scopes.push(HashMap::new());
        let group = self.asy.is_some() && !self.guarded;
        let mut open = false;
        for s in ss {
            if group {
                let n = count_awaits(s);
                if n == 0 && !open {
                    self.guard_open();
                    open = true;
                } else if n > 0 && open {
                    self.guard_close();
                    open = false;
                }
            }
            self.stmt(s)?;
            if let Statement::IfStatement(i) = s
                && i.alternate.is_none()
                && jumps_out(&i.consequent)
            {
                self.narrow_after(i);
            }
        }
        if open {
            self.guard_close();
        }
        self.scopes.truncate(base);
        Ok(())
    }

    fn narrow_after(&mut self, i: &IfStatement<'_>) {
        let mut names = vec![];
        let null_hit = or_isnull(&i.test, &mut names) && !names.is_empty();
        let kind_hit = kind_test(&i.test);
        if !null_hit && kind_hit.is_none() {
            return;
        }
        self.scopes.push(HashMap::new());
        if null_hit {
            self.narrow_null(&names);
        }
        if let Some((n, k, eq)) = kind_hit {
            self.narrow_kind(n, &k, !eq);
        }
        if self.scopes.last().is_some_and(HashMap::is_empty) {
            self.scopes.pop();
        }
    }

    pub(crate) fn narrow_kind(&mut self, name: &str, kind: &str, to_it: bool) {
        let Some(l) = self.lookup(name).cloned() else {
            return;
        };
        if l.mutable {
            return;
        }
        let (u, r) = match l.ty {
            Ty::Union(u, r) => (u, r),
            _ => return,
        };
        let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == kind) else {
            return;
        };
        let target = if to_it {
            Some(v)
        } else if self.unions[u].variants.len() == 2 {
            Some(1 - v)
        } else {
            None
        };
        if let Some(t) = target {
            let nl = Local {
                ty: Ty::Variant(u, t, r),
                ..l
            };
            self.scopes.last_mut().unwrap().insert(name.to_owned(), nl);
        }
    }

    pub(crate) fn label_depth(&self, want: Label, span: Span) -> R<u32> {
        match self.labels.iter().rev().position(|l| *l == want) {
            Some(d) => Ok(d as u32),
            None => err(span, "break/continue outside a loop"),
        }
    }

    pub(crate) fn cond(&mut self, e: &'s Expression<'s>) -> R<()> {
        let t = self.expr(e, Some(&Ty::Bool))?;
        if t != Ty::Bool {
            return err(
                e.span(),
                format!(
                    "condition must be boolean, got {} (no truthiness)",
                    self.ty_name(&t)
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn stmt(&mut self, s: &'s Statement<'s>) -> R<()> {
        let prev = std::mem::replace(&mut self.cur_span, s.span());
        let r = self.stmt_at(s);
        self.cur_span = prev;
        r
    }

    fn stmt_at(&mut self, s: &'s Statement<'s>) -> R<()> {
        if self.asy.is_some() && !self.guarded && count_awaits(s) == 0 {
            self.guard_open();
            let r = self.stmt_inner(s);
            self.guard_close();
            return r;
        }
        if self.asy.is_some() && is_await_stmt(s) {
            let lo = self.next_state();
            let n = count_awaits(s);
            self.rs_zero();
            self.in_range(lo, n);
            self.e(I::I32Or);
            self.e(I::If(BlockType::Empty));
            self.labels.push(Label::Other);
            let r = self.stmt_inner(s);
            self.labels.pop();
            self.e(I::End);
            return r;
        }
        self.stmt_inner(s)
    }

    pub(crate) fn stmt_inner(&mut self, s: &'s Statement<'s>) -> R<()> {
        let nawait = if self.asy.is_some() {
            count_awaits(s)
        } else {
            0
        };
        match s {
            Statement::BlockStatement(b) => self.stmts(&b.body),
            Statement::EmptyStatement(_) => Ok(()),
            Statement::VariableDeclaration(v) => self.var_decl(v),
            Statement::ExpressionStatement(es) => self.expr_stmt(&es.expression),
            Statement::ReturnStatement(r) => self.return_stmt(r),
            Statement::IfStatement(i) => self.if_stmt(i, nawait),
            Statement::WhileStatement(w) => self.while_stmt(w, nawait),
            Statement::ForStatement(f) => self.for_stmt(f, nawait),
            Statement::BreakStatement(b) => {
                if b.label.is_some() {
                    return err(b.span, "labels are not supported");
                }
                let d = self.label_depth(Label::Break, b.span)?;
                self.e(I::Br(d));
                Ok(())
            }
            Statement::ContinueStatement(c) => {
                if c.label.is_some() {
                    return err(c.span, "labels are not supported");
                }
                let d = self.label_depth(Label::Continue, c.span)?;
                self.e(I::Br(d));
                Ok(())
            }
            Statement::SwitchStatement(sw) => self.switch(sw),
            Statement::LabeledStatement(ls) => err_rule(
                ls.span,
                "no-labels",
                "labels are not supported: `break` and `continue` act on the nearest loop; to leave an outer loop, move the inner loop into a function and return",
            ),
            Statement::FunctionDeclaration(f) => {
                err(f.span, "nested functions are not supported yet")
            }
            Statement::ThrowStatement(t) => err_rule(t.span, "no-throw", "throw is not supported"),
            Statement::TryStatement(t) => err_rule(t.span, "no-try", "try is not supported"),
            Statement::ForOfStatement(f) => self.for_of(f, nawait),
            Statement::ForInStatement(f) => err(f.span, "for-in is not allowed"),
            Statement::DoWhileStatement(d) => err(d.span, "do-while is not supported yet"),
            other => err(other.span(), "statement not supported"),
        }
    }

    fn return_stmt(&mut self, r: &'s ReturnStatement<'s>) -> R<()> {
        if !self.lam_stack.is_empty() {
            return self.lambda_return(r);
        }
        if self.in_ctor {
            return err(r.span, "a constructor does not return: it makes `this`");
        }
        let rt = self.ret.clone();
        match &r.argument {
            Some(Expression::AwaitExpression(a)) => self.await_span = Some(a.span),
            Some(Expression::CallExpression(c)) => self.await_slot = Some((c.span, false)),
            _ => {}
        }
        let fp = self.asy.as_ref().map(|a| a.fp);
        if let (Some(fp), Some(_)) = (fp, &r.argument) {
            self.e(I::LocalGet(fp));
        }
        match (&r.argument, &rt) {
            (None, Ty::Void) => {}
            (None, _) => return err(r.span, "missing return value"),
            (Some(a), Ty::Void) => return err(a.span(), "void function returns a value"),
            (Some(a), rt) => self.expr_as(a, rt)?,
        }
        if fp.is_some() {
            if r.argument.is_some() {
                self.store(&rt, 8);
            }
            self.set_state(-1);
        }
        self.e(I::Return);
        Ok(())
    }

    fn if_stmt(&mut self, i: &'s IfStatement<'s>, nawait: i64) -> R<()> {
        if nawait > 0 {
            let lo = self.next_state();
            let nthen = count_awaits(&i.consequent);
            self.rewind_cond(lo, nthen, |me| me.cond(&i.test))?;
        } else {
            self.cond(&i.test)?;
        }
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        let mut nn = vec![];
        and_nonnull(&i.test, &mut nn);
        self.scopes.push(HashMap::new());
        self.narrow_null(&nn);
        if let Some((n, k, eq)) = kind_test(&i.test) {
            self.narrow_kind(n, &k, eq);
        }
        self.stmt(&i.consequent)?;
        self.scopes.pop();
        if let Some(alt) = &i.alternate {
            self.e(I::Else);
            let mut isn = vec![];
            self.scopes.push(HashMap::new());
            if or_isnull(&i.test, &mut isn) {
                self.narrow_null(&isn);
            }
            if let Some((n, k, eq)) = kind_test(&i.test) {
                self.narrow_kind(n, &k, !eq);
            }
            self.stmt(alt)?;
            self.scopes.pop();
        }
        self.labels.pop();
        self.e(I::End);
        Ok(())
    }

    fn while_stmt(&mut self, w: &'s WhileStatement<'s>, nawait: i64) -> R<()> {
        let lo = self.next_state();
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels.push(Label::Continue);
        if nawait > 0 {
            self.rewind_cond(lo, nawait, |me| me.cond(&w.test))?;
        } else {
            self.cond(&w.test)?;
        }
        self.e(I::I32Eqz);
        self.e(I::BrIf(1));
        self.stmt(&w.body)?;
        self.e(I::Br(0));
        self.labels.pop();
        self.e(I::End);
        self.labels.pop();
        self.e(I::End);
        Ok(())
    }

    fn for_stmt(&mut self, f: &'s ForStatement<'s>, nawait: i64) -> R<()> {
        let lo = self.next_state();
        self.scopes.push(HashMap::new());
        if nawait > 0 && f.init.is_some() {
            self.guard_open();
        }
        match &f.init {
            None => {}
            Some(ForStatementInit::VariableDeclaration(v)) => self.var_decl(v)?,
            Some(other) => {
                let e = other.as_expression().unwrap();
                self.no_await_here(e)?;
                self.expr_stmt(e)?
            }
        }
        if nawait > 0 && f.init.is_some() {
            self.guard_close();
        }
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels.push(Label::Other);
        if let Some(t) = &f.test {
            if nawait > 0 {
                self.rewind_cond(lo, nawait, |me| me.cond(t))?;
            } else {
                self.cond(t)?;
            }
            self.e(I::I32Eqz);
            self.e(I::BrIf(1));
        } else if nawait > 0 {
            self.rewind_cond(lo, nawait, |me| {
                me.e(I::I32Const(1));
                Ok(())
            })?;
            self.e(I::I32Eqz);
            self.e(I::BrIf(1));
        }
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Continue);
        self.stmt(&f.body)?;
        self.labels.pop();
        self.e(I::End);
        if let Some(u) = &f.update {
            self.no_await_here(u)?;
            if nawait > 0 {
                self.guard_open();
            }
            self.expr_stmt(u)?;
            if nawait > 0 {
                self.guard_close();
            }
        }
        self.e(I::Br(0));
        self.labels.pop();
        self.e(I::End);
        self.labels.pop();
        self.e(I::End);
        self.scopes.pop();
        Ok(())
    }

    fn for_of_var(&self, f: &'s ForOfStatement<'s>) -> R<(&'s str, bool)> {
        if f.r#await {
            return err_rule(
                f.span,
                "no-for-await",
                "`for await` is not supported: loop with `for (const x of xs)` and write `const v = await f(x);` inside",
            );
        }
        let ForStatementLeft::VariableDeclaration(v) = &f.left else {
            return err(
                f.left.span(),
                "for-of declares its variable: `for (const x of xs)`",
            );
        };
        let mutable = match v.kind {
            VariableDeclarationKind::Let => true,
            VariableDeclarationKind::Const => false,
            _ => return err(v.span, "use let or const"),
        };
        let [d] = v.declarations.as_slice() else {
            return err(v.span, "for-of declares one variable");
        };
        let BindingPattern::BindingIdentifier(b) = &d.id else {
            return err(d.span, "destructuring is not supported");
        };
        Ok((b.name.as_str(), mutable))
    }

    fn for_of_items(&mut self, e: &'s Expression<'s>) -> R<(Ty, bool)> {
        match self.expr(e, None)? {
            Ty::Array(el, ro) => Ok((*el, ro)),
            Ty::Str => err_rule(
                e.span(),
                "for-of-arrays",
                "for-of loops over arrays, and a string is not one: there is no loop over its characters, so use `s.length` or keep the parts in a `string[]`",
            ),
            t => err(
                e.span(),
                format!(
                    "for-of loops over arrays, and this is {}: loop with an index, `for (let i = 0; i < n; i++)`",
                    self.ty_name(&t)
                ),
            ),
        }
    }

    fn for_of(&mut self, f: &'s ForOfStatement<'s>, nawait: i64) -> R<()> {
        let (name, mutable) = self.for_of_var(f)?;
        let lo = self.next_state();
        self.scopes.push(HashMap::new());
        if nawait > 0 {
            self.guard_open();
        }
        let (el, ro) = self.for_of_items(&f.right)?;
        let arr_ty = Ty::Array(Box::new(el.clone()), ro);
        let arr = self.new_local(&arr_ty);
        self.e(I::LocalSet(arr));
        let i = self.new_local(&Ty::I64);
        self.e(I::I64Const(0));
        self.e(I::LocalSet(i));
        self.bind(&format!(" of{arr}"), arr_ty, arr, false);
        self.bind(&format!(" at{i}"), Ty::I64, i, false);
        if nawait > 0 {
            self.guard_close();
        }
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels.push(Label::Other);
        let more = |me: &mut Self| {
            me.e(I::LocalGet(i));
            me.e(I::LocalGet(arr));
            me.e(I::I32Load(ma(0, 2)));
            me.e(I::I64ExtendI32U);
            me.e(I::I64LtU);
            Ok(())
        };
        if nawait > 0 {
            self.rewind_cond(lo, nawait, more)?;
        } else {
            more(self)?;
        }
        self.e(I::I32Eqz);
        self.e(I::BrIf(1));
        self.scopes.push(HashMap::new());
        let x = self.new_local(&el);
        if nawait > 0 {
            self.guard_open();
        }
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(i));
        self.e(I::I32WrapI64);
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
        self.load(&el, 0);
        self.set_vals(x, &el);
        if nawait > 0 {
            self.guard_close();
        }
        self.freeze_alias(&f.right, x, &el);
        self.bind(name, el, x, mutable);
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Continue);
        self.stmt(&f.body)?;
        self.labels.pop();
        self.e(I::End);
        self.scopes.pop();
        self.e(I::LocalGet(i));
        self.e(I::I64Const(1));
        self.e(I::I64Add);
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.labels.pop();
        self.e(I::End);
        self.labels.pop();
        self.e(I::End);
        self.scopes.pop();
        Ok(())
    }

    fn switch_on(&self, sw: &'s SwitchStatement<'s>) -> R<(&'s str, Local, usize, Ro)> {
        let disc = unparen(&sw.discriminant);
        let Expression::StaticMemberExpression(m) = disc else {
            return err(sw.span, "switch only works on `x.kind` of a union");
        };
        if m.property.name.as_str() != "kind" {
            return err(sw.span, "switch only works on `x.kind` of a union");
        }
        let Some(name) = ident_of(&m.object) else {
            return err(
                m.span,
                "switch on `name.kind` where name is a const or parameter",
            );
        };
        let Some(l) = self.lookup(name).cloned() else {
            return err(m.span, format!("unknown `{name}`"));
        };
        let Ty::Union(u, ro) = l.ty else {
            return err(
                m.span,
                format!("`{name}` is {}, not a union", self.ty_name(&l.ty)),
            );
        };
        if l.mutable {
            return err(
                m.span,
                "switch on `.kind` needs a const or a parameter, so it can narrow",
            );
        }
        Ok((name, l, u, ro))
    }

    fn case_kind(&self, u: usize, t: &'s Expression<'s>, seen: &[usize]) -> R<usize> {
        let Expression::StringLiteral(s) = unparen(t) else {
            return err(t.span(), "case must be a string literal kind");
        };
        let k = s.value.as_str().unwrap_or("");
        let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == k) else {
            return err_rule(
                t.span(),
                "known-kind",
                format!("\"{k}\" is not a kind of {}", self.unions[u].name),
            );
        };
        if seen.contains(&v) {
            return err(t.span(), format!("case \"{k}\" appears twice"));
        }
        Ok(v)
    }

    fn case_test(&mut self, sw_n: i64, case_n: i64, tag: u32, group: &[usize], any: bool) {
        if sw_n > 0 {
            self.rs_zero();
            self.e(I::If(BlockType::Result(ValType::I32)));
            self.labels.push(Label::Other);
        }
        if any {
            self.e(I::I32Const(1));
        } else {
            for (n, v) in group.iter().enumerate() {
                self.e(I::LocalGet(tag));
                self.e(I::I32Const(*v as i32));
                self.e(I::I32Eq);
                if n > 0 {
                    self.e(I::I32Or);
                }
            }
        }
        if sw_n > 0 {
            let lo = self.next_state();
            self.e(I::Else);
            self.in_range(lo, case_n);
            self.labels.pop();
            self.e(I::End);
        }
    }

    fn lits_switch(&mut self, sw: &'s SwitchStatement<'s>) -> R<Option<usize>> {
        let disc = unparen(&sw.discriminant);
        if let Expression::StaticMemberExpression(m) = disc
            && m.property.name.as_str() == "kind"
            && let Some(name) = ident_of(&m.object)
            && let Some(l) = self.lookup(name)
            && matches!(l.ty, Ty::Union(..))
        {
            return Ok(None);
        }
        let Ok(Ty::Lits(set)) = self.expr_type_of_code(disc) else {
            return Ok(None);
        };
        if self.asy.is_some() && ident_of(disc).is_none() {
            return err(
                disc.span(),
                "in an async function, switch on a const or a parameter: `const k = ...;` then `switch (k)`",
            );
        }
        Ok(Some(set))
    }

    pub(crate) fn switch(&mut self, sw: &'s SwitchStatement<'s>) -> R<()> {
        let lits = self.lits_switch(sw)?;
        let (name, l, u, ro) = match lits {
            Some(_) => ("", None, 0, Ro::Mut),
            None => {
                let (name, l, u, ro) = self.switch_on(sw)?;
                (name, Some(l), u, ro)
            }
        };
        let tag = self.tmp(ValType::I32);
        match &l {
            Some(l) => {
                self.e(I::LocalGet(l.idx));
                self.e(I::I32Load(ma(0, 2)));
            }
            None => {
                self.expr(&sw.discriminant, None)?;
            }
        }
        self.e(I::LocalSet(tag));
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        let sw_n = if self.asy.is_some() {
            count_awaits_switch(sw)
        } else {
            0
        };
        let mut seen: Vec<usize> = vec![];
        let mut group: Vec<usize> = vec![];
        let mut has_default = false;
        for c in &sw.cases {
            if has_default {
                return err_rule(
                    c.span,
                    "default-last",
                    "`default` is the last case of a switch: move it after the others",
                );
            }
            match &c.test {
                None if !group.is_empty() => {
                    return err(c.span, "default cannot share a body with cases");
                }
                None => has_default = true,
                Some(t) => {
                    let v = match lits {
                        Some(set) => self.lit_case(set, t, &seen)?,
                        None => self.case_kind(u, t, &seen)?,
                    };
                    seen.push(v);
                    group.push(v);
                }
            }
            let Some(last) = c.consequent.last() else {
                continue;
            };
            if !jumps_out(last) {
                return err(c.span, "each case must end with break, return or continue");
            }
            let case_n: i64 = c.consequent.iter().map(count_awaits).sum();
            self.case_test(sw_n, case_n, tag, &group, has_default);
            self.e(I::If(BlockType::Empty));
            self.labels.push(Label::Other);
            self.scopes.push(HashMap::new());
            if let (1, Some(l)) = (group.len(), &l) {
                let nl = Local {
                    ty: Ty::Variant(u, group[0], ro),
                    ..l.clone()
                };
                self.scopes.last_mut().unwrap().insert(name.to_owned(), nl);
            }
            self.stmts(&c.consequent)?;
            self.scopes.pop();
            self.labels.pop();
            self.e(I::End);
            group.clear();
        }
        if !group.is_empty() {
            return err(sw.span, "trailing case without a body");
        }
        if !has_default {
            let all: Vec<String> = match lits {
                Some(set) => self.lits[set].members.clone(),
                None => self.unions[u]
                    .variants
                    .iter()
                    .map(|v| v.kind.clone())
                    .collect(),
            };
            switch_missing(sw, &all, &seen)?;
        }
        self.labels.pop();
        self.e(I::End);
        Ok(())
    }

    pub(crate) fn var_decl(&mut self, v: &'s VariableDeclaration<'s>) -> R<()> {
        let mutable = match v.kind {
            VariableDeclarationKind::Let => true,
            VariableDeclarationKind::Const => false,
            _ => return err(v.span, "use let or const"),
        };
        if v.declarations.len() > 1
            && let Some(a) = v.declarations.iter().find_map(|d| match &d.init {
                Some(Expression::AwaitExpression(a)) => Some(a),
                _ => None,
            })
        {
            return err_rule(
                a.span,
                "await-alone",
                "an `await` declares one variable: `const a = await f(...);` on its own line, then the others",
            );
        }
        for d in &v.declarations {
            let BindingPattern::BindingIdentifier(b) = &d.id else {
                self.destructure(d, mutable)?;
                continue;
            };
            let Some(init) = &d.init else {
                return err(d.span, "a variable needs an initial value");
            };
            if let Expression::ArrowFunctionExpression(f) = unparen(init)
                && !(mutable && d.type_annotation.is_some())
            {
                let typed = match &d.type_annotation {
                    Some(ta) => match self.resolve(&ta.type_annotation)? {
                        Ty::Fn(k) => Some(k),
                        t => {
                            return err(d.span, format!("a function is not {}", self.ty_name(&t)));
                        }
                    },
                    None => None,
                };
                if !typed.is_some_and(|k| self.fn_types[k].asy) {
                    self.define_lambda(b.name.as_str(), f, mutable, typed, d.span)?;
                    continue;
                }
            }
            match init {
                Expression::AwaitExpression(a) => self.await_span = Some(a.span),
                Expression::CallExpression(c) => self.await_slot = Some((c.span, false)),
                _ => {}
            }
            let ty = match &d.type_annotation {
                Some(ta) => {
                    let t = self.resolve(&ta.type_annotation)?;
                    self.expr_as(init, &t)?;
                    t
                }
                None => {
                    let t = self.expr(init, None)?;
                    match t {
                        Ty::NullLit => {
                            return err(d.span, "`null` needs a type: `let x: T | null = null`");
                        }
                        Ty::Void => return err(d.span, "void value"),
                        t if mutable => t.value(),
                        t => t,
                    }
                }
            };
            let lit = match (mutable, &d.type_annotation, unparen(init)) {
                (false, None, Expression::StringLiteral(s)) => s.value.as_str().map(Into::into),
                _ => None,
            };
            if self.sharing.cells.contains(&b.span.start) {
                self.bind_cell(b.name.as_str(), ty.clone().value());
                continue;
            }
            let idx = self.new_local(&ty);
            self.freeze_alias(init, idx, &ty);
            if d.type_annotation.is_none() && ty.readonly() {
                self.ro_init.insert(idx, init.span());
            }
            let n = ty.vals().len() as u32;
            for k in (0..n).rev() {
                self.e(I::LocalSet(idx + k));
            }
            let decl = ty.clone().value();
            self.var_types.insert(idx, decl);
            self.scopes.last_mut().unwrap().insert(
                b.name.to_string(),
                Local {
                    ty,
                    idx,
                    mutable,
                    lam: None,
                    cell: false,
                    lit,
                },
            );
        }
        Ok(())
    }

    fn no_await_here(&self, e: &Expression<'_>) -> R<()> {
        let a = match unparen(e) {
            Expression::AwaitExpression(a) => a,
            Expression::AssignmentExpression(x) => match &x.right {
                Expression::AwaitExpression(a) => a,
                _ => return Ok(()),
            },
            _ => return Ok(()),
        };
        err_rule(
            a.span,
            "await-alone",
            "await must be the whole value of a statement: `const x = await f(...)`, `x = await f(...)`, `await f(...);` or `return await f(...);`; put the value in a `const` first, then use it",
        )
    }

    pub(crate) fn expr_stmt(&mut self, e: &'s Expression<'s>) -> R<()> {
        match unparen(e) {
            Expression::AssignmentExpression(a) => self.assign(a),
            Expression::UpdateExpression(u) => {
                let op = if u.operator == UpdateOperator::Increment {
                    BinaryOperator::Addition
                } else {
                    BinaryOperator::Subtraction
                };
                self.rmw(&u.argument, Some(op), None, u.span)
            }
            Expression::SequenceExpression(s) => {
                for x in &s.expressions {
                    self.no_await_here(x)?;
                    self.expr_stmt(x)?;
                }
                Ok(())
            }
            Expression::CallExpression(_) | Expression::AwaitExpression(_) => {
                match unparen(e) {
                    Expression::AwaitExpression(a) => self.await_span = Some(a.span),
                    Expression::CallExpression(c) => self.await_slot = Some((c.span, true)),
                    _ => {}
                }
                let t = self.expr(e, None)?;
                if let Some(n) = self.must_use(&t) {
                    return err_rule(
                        e.span(),
                        "no-ignored-result",
                        format!(
                            "this {n} may be an error and is ignored: handle it (`switch (r.kind)` or `if (r.kind === \"err\")`)"
                        ),
                    );
                }
                for _ in t.vals() {
                    self.e(I::Drop);
                }
                Ok(())
            }
            other => err(other.span(), "this expression does nothing as a statement"),
        }
    }

    pub(crate) fn assign(&mut self, a: &'s AssignmentExpression<'s>) -> R<()> {
        let op = match a.operator {
            AssignmentOperator::Assign => None,
            AssignmentOperator::Addition => Some(BinaryOperator::Addition),
            AssignmentOperator::Subtraction => Some(BinaryOperator::Subtraction),
            AssignmentOperator::Multiplication => Some(BinaryOperator::Multiplication),
            AssignmentOperator::Division => Some(BinaryOperator::Division),
            AssignmentOperator::Remainder => Some(BinaryOperator::Remainder),
            AssignmentOperator::BitwiseAnd => Some(BinaryOperator::BitwiseAnd),
            AssignmentOperator::BitwiseOR => Some(BinaryOperator::BitwiseOR),
            AssignmentOperator::BitwiseXOR => Some(BinaryOperator::BitwiseXOR),
            AssignmentOperator::ShiftLeft => Some(BinaryOperator::ShiftLeft),
            AssignmentOperator::ShiftRight => Some(BinaryOperator::ShiftRight),
            _ => return err(a.span, "this assignment operator is not supported"),
        };
        let target = match &a.left {
            AssignmentTarget::AssignmentTargetIdentifier(_)
            | AssignmentTarget::StaticMemberExpression(_)
            | AssignmentTarget::ComputedMemberExpression(_) => {
                a.left.as_simple_assignment_target().unwrap()
            }
            _ => return err(a.span, "destructuring assignment is not supported"),
        };
        if let Expression::AwaitExpression(w) = &a.right {
            if !matches!(a.left, AssignmentTarget::AssignmentTargetIdentifier(_)) || op.is_some() {
                return err_rule(
                    w.span,
                    "await-into-locals",
                    "await can only be assigned to a plain variable: `x = await f(...)`",
                );
            }
            self.await_span = Some(w.span);
        }
        if let Expression::CallExpression(c) = &a.right
            && matches!(a.left, AssignmentTarget::AssignmentTargetIdentifier(_))
            && op.is_none()
        {
            self.await_slot = Some((c.span, false));
        }
        self.rmw(target, op, Some(&a.right), a.span)
    }

    fn rmw_local(
        &mut self,
        id: &'s IdentifierReference<'s>,
        op: Option<BinaryOperator>,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        let n = id.name.as_str();
        let Some(l) = self.lookup(n).cloned() else {
            return err(id.span, format!("unknown `{n}`"));
        };
        if !l.mutable {
            return err(id.span, format!("`{n}` is const or a parameter"));
        }
        let declared = l.ty.clone();
        match op {
            None => self.expr_as(rhs.unwrap(), &declared)?,
            Some(o) => {
                if l.cell {
                    self.cell_get(&l);
                } else {
                    for k in 0..declared.vals().len() as u32 {
                        self.e(I::LocalGet(l.idx + k));
                    }
                }
                self.arith_rhs(o, &declared, rhs, span)?;
            }
        }
        if l.cell {
            self.cell_set(&l);
            return Ok(());
        }
        for k in (0..declared.vals().len() as u32).rev() {
            self.e(I::LocalSet(l.idx + k));
        }
        Ok(())
    }

    fn rmw_field(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        op: Option<BinaryOperator>,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        self.check_frozen(&m.object)?;
        let raw = if matches!(unparen(&m.object), Expression::ThisExpression(_)) {
            self.this_expr(m.object.span())?
        } else {
            let ot = self.expr_type_of_code(&m.object)?;
            self.writable(&m.object, &ot)?;
            self.expr(&m.object, None)?
        };
        let ot = match raw {
            Ty::Struct(i, _) => Ty::Struct(i, Ro::Mut),
            Ty::Variant(u, v, _) => Ty::Variant(u, v, Ro::Mut),
            t => t,
        };
        let fname = m.property.name.as_str();
        if op.is_some() {
            self.set_before_read(m)?;
        }
        self.field_writable(m.object.span(), &ot, fname, m.span)?;
        self.class_field_writable(&ot, fname, m)?;
        let (off, ft) = self.field(&ot, fname, m.span)?;
        let addr = self.tmp(ValType::I32);
        self.e(I::LocalSet(addr));
        self.e(I::LocalGet(addr));
        if let Some(o) = op {
            self.e(I::LocalGet(addr));
            self.load(&ft, off);
            self.arith_rhs(o, &ft, rhs, span)?;
        } else {
            self.expr_as(rhs.unwrap(), &ft)?;
        }
        self.store(&ft, off);
        Ok(())
    }

    pub(crate) fn set_before_read(&self, m: &StaticMemberExpression<'_>) -> R<()> {
        if self.unset_until.is_empty()
            || !matches!(unparen(&m.object), Expression::ThisExpression(_))
        {
            return Ok(());
        }
        let name = m.property.name.as_str();
        match self.unset_until.get(name) {
            Some(until) if m.span.start < *until => err_rule(
                m.span,
                "field-set-before-read",
                format!(
                    "`this.{name}` is read before the constructor sets it: assign `this.{name} = ...` first, or give the field a value where it is declared"
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn check_this_ready(&self, span: Span) -> R<()> {
        if self.unset_until.is_empty() {
            return Ok(());
        }
        let Some(ci) = self.cur_class else {
            return Ok(());
        };
        let st = self.classes[ci].st;
        for (name, _) in &self.structs[st].fields {
            if let Some(&until) = self.unset_until.get(name)
                && span.start < until
            {
                return err_rule(
                    span,
                    "field-set-before-read",
                    format!(
                        "`this` is used before `this.{name}` is set: assign `this.{name} = ...` first, or give the field a value where it is declared"
                    ),
                );
            }
        }
        Ok(())
    }

    fn rmw_index(
        &mut self,
        c: &'s ComputedMemberExpression<'s>,
        op: Option<BinaryOperator>,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        self.check_frozen(&c.object)?;
        let at = self.expr_type_of_code(&c.object)?;
        self.writable(&c.object, &at)?;
        let at = self.expr(&c.object, None)?;
        let Ty::Array(el, _) = at else {
            return err(c.span, format!("cannot index {}", self.ty_name(&at)));
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr_as(&c.expression, &Ty::I64)?;
        let ix = self.tmp(ValType::I64);
        self.e(I::LocalSet(ix));
        let val = self.new_local(&el);
        if let Some(o) = op {
            self.check_index(arr, ix);
            self.index_addr(arr, ix, &el);
            self.load(&el, 0);
            self.arith_rhs(o, &el, rhs, span)?;
            self.set_vals(val, &el);
        } else {
            self.expr_as(rhs.unwrap(), &el)?;
            self.set_vals(val, &el);
            self.check_index(arr, ix);
        }
        self.index_addr(arr, ix, &el);
        for k in 0..el.vals().len() as u32 {
            self.e(I::LocalGet(val + k));
        }
        self.store(&el, 0);
        Ok(())
    }

    fn check_index(&mut self, arr: u32, ix: u32) {
        self.e(I::LocalGet(ix));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::I64ExtendI32U);
        self.e(I::I64GeU);
        self.e(I::If(BlockType::Empty));
        self.e(I::Unreachable);
        self.e(I::End);
    }

    fn index_addr(&mut self, arr: u32, ix: u32, el: &Ty) {
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(ix));
        self.e(I::I32WrapI64);
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    fn class_field_writable(
        &self,
        ot: &Ty,
        fname: &str,
        m: &'s StaticMemberExpression<'s>,
    ) -> R<()> {
        let Some(ci) = self.class_of(ot) else {
            return Ok(());
        };
        let st = self.classes[ci].st;
        let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == fname) else {
            return Ok(());
        };
        let on_this = matches!(unparen(&m.object), Expression::ThisExpression(_));
        if self.classes[ci].readonly[p] && !(self.in_ctor && on_this && self.cur_class == Some(ci))
        {
            return err_rule(
                m.span,
                "readonly-set-once",
                format!("`{fname}` is readonly: it is set only in the constructor"),
            );
        }
        if self.classes[ci].private[p] && self.cur_class != Some(ci) {
            return err_rule(
                m.span,
                "private-stays-inside",
                format!("`{fname}` is private to {}", self.ty_name(ot)),
            );
        }
        Ok(())
    }

    pub(crate) fn rmw(
        &mut self,
        target: &'s SimpleAssignmentTarget<'s>,
        op: Option<BinaryOperator>,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.rmw_local(id, op, rhs, span)
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => self.rmw_field(m, op, rhs, span),
            SimpleAssignmentTarget::ComputedMemberExpression(c) => self.rmw_index(c, op, rhs, span),
            other => err(other.span(), "cannot assign to this"),
        }
    }

    pub(crate) fn arith_rhs(
        &mut self,
        op: BinaryOperator,
        t: &Ty,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        match rhs {
            Some(r) if op == BinaryOperator::Addition && *t == Ty::Str => {
                let (rt, code) = self.buffered(|s| s.expr(r, Some(t)))?;
                self.mixed_add(t, &rt, span)?;
                self.code.extend(code);
                self.fit(&rt, t, r.span())?;
            }
            Some(r) => self.expr_as(r, t)?,
            None => match t {
                Ty::Num(n) => self.num_const_int(*n, 1),
                _ => return err(span, "++/-- needs a number"),
            },
        }
        self.note_num(span, t);
        self.arith(op, t, span)
    }
}

fn switch_missing(sw: &SwitchStatement<'_>, all: &[String], seen: &[usize]) -> R<()> {
    let missing: Vec<String> = all
        .iter()
        .enumerate()
        .filter(|(i, _)| !seen.contains(i))
        .map(|(_, k)| format!("\"{k}\""))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    err_rule(
        sw.span,
        "every-case",
        format!("switch is not exhaustive: missing {}", missing.join(", ")),
    )
}
