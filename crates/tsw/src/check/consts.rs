use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, Expression,
    IdentifierReference, NewExpression, ObjectExpression, ObjectPropertyKind, UnaryOperator,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use std::rc::Rc;

use crate::ir::{Expr, Func, FuncId, Kind, Shape, Stmt, StmtKind};
use crate::known::Known;
use crate::syntax::{builtin, ident_of, unparen};
use crate::types::{FnSig, Num, Ty};
use crate::widenings;

use super::decl::{const_fn, taken_name};
use super::frozen::const_inner;
use super::resolve::Alias;
use super::statics::called_only;
use super::widen::Origin;
use super::{C, Check, Fail, Frame, fail};

type Me<'s> = Option<&'s VariableDeclarator<'s>>;

fn name_of<'s>(d: &'s VariableDeclarator<'s>) -> Option<&'s str> {
    match &d.id {
        BindingPattern::BindingIdentifier(b) => Some(b.name.as_str()),
        _ => None,
    }
}

#[derive(Clone)]
pub(crate) struct ConstDef<'s> {
    pub(crate) init: &'s Expression<'s>,
    pub(crate) ty: Ty,
    pub(crate) written: bool,
    pub(crate) known: Option<Known>,
    held: Option<FuncId>,
}

fn holds_object(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => holds_object(t),
        t => matches!(
            t,
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Array(..)
        ),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn note_consts(&mut self, decls: &[&'s VariableDeclaration<'s>]) {
        for v in decls {
            for d in v.declarations.iter().filter(|d| const_fn(v, d).is_none()) {
                if let BindingPattern::BindingIdentifier(b) = &d.id {
                    self.const_decls.entry(b.name.as_str()).or_insert(d);
                }
            }
        }
    }

    pub(crate) fn module_consts(&mut self, decls: &[&'s VariableDeclaration<'s>], late: bool) {
        for v in decls {
            if v.kind != VariableDeclarationKind::Const {
                if late {
                    continue;
                }
                let r = fail(
                    v.span,
                    "no-module-variables",
                    "a variable outside functions does not survive the call: pass the value in and return the new one, or make it a `const`",
                );
                self.told::<()>(r);
                continue;
            }
            for d in v.declarations.iter().filter(|d| const_fn(v, d).is_none()) {
                if d.init.as_ref().is_some_and(|e| self.holds_function(e)) == late {
                    let r = self.module_const(d);
                    self.told(r);
                }
            }
        }
    }

    fn module_const(&mut self, d: &'s VariableDeclarator<'s>) -> C<()> {
        let BindingPattern::BindingIdentifier(b) = &d.id else {
            return fail(
                d.span,
                "destructure-names",
                "destructuring is not supported in a module constant: give the constant one name",
            );
        };
        let name = b.name.as_str();
        let first = self
            .const_decls
            .get(name)
            .is_some_and(|x| std::ptr::eq(*x, d));
        if first && self.const_names.contains_key(name) {
            return Ok(());
        }
        self.defining.push(d);
        let def = self.const_def_with_needs(d, b.span, name);
        self.defining.pop();
        if self.const_names.contains_key(name) {
            return def.map(|_| ());
        }
        let (def, r) = match def {
            Ok(def) => (Some(def), Ok(())),
            Err(e) => (None, Err(e)),
        };
        if let Some(def) = def.as_ref().filter(|def| !def.written) {
            self.note_origin(b, Some(Origin::of(def.init)));
        }
        self.const_names.insert(name, self.consts.len());
        self.consts.push(def);
        r
    }

    pub(crate) fn const_named(&mut self, name: &str, span: Span) -> C<Option<usize>> {
        if let Some(d) = self.const_decls.get(name).copied()
            && !self.const_names.contains_key(name)
        {
            if self.defining.iter().any(|x| std::ptr::eq(*x, d)) {
                return fail(
                    span,
                    "type-depth",
                    format!("the type of `{name}` needs itself here: write its type"),
                );
            }
            self.module_const(d)?;
        }
        Ok(self.const_names.get(name).copied())
    }

    fn const_def_with_needs(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        span: Span,
        name: &'s str,
    ) -> C<ConstDef<'s>> {
        let before = std::mem::take(&mut self.needs);
        let def = loop {
            let def = self.const_def(d, span, name);
            let needs = std::mem::take(&mut self.needs);
            let jobs = needs.iter().filter_map(|f| self.open.get(f).copied());
            let jobs: Vec<usize> = jobs.collect();
            if def.is_ok() || jobs.is_empty() {
                break def;
            }
            for job in jobs {
                self.run_with_needs(job);
            }
        };
        self.needs = before;
        def
    }

    fn holds_function(&self, e: &Expression<'s>) -> bool {
        match unparen(e) {
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => true,
            Expression::Identifier(id) => self.fn_from.contains_key(id.name.as_str()),
            Expression::ArrayExpression(a) => a.elements.iter().any(|el| match el {
                ArrayExpressionElement::SpreadElement(s) => self.holds_function(&s.argument),
                el => el.as_expression().is_some_and(|e| self.holds_function(e)),
            }),
            Expression::ObjectExpression(o) => o.properties.iter().any(|p| match p {
                ObjectPropertyKind::ObjectProperty(p) => self.holds_function(&p.value),
                ObjectPropertyKind::SpreadProperty(s) => self.holds_function(&s.argument),
                ObjectPropertyKind::MethodProperty(_) => true,
            }),
            Expression::TSAsExpression(a) => self.holds_function(&a.expression),
            Expression::TSSatisfiesExpression(s) => self.holds_function(&s.expression),
            Expression::ConditionalExpression(c) => {
                self.holds_function(&c.consequent) || self.holds_function(&c.alternate)
            }
            Expression::NewExpression(n) => {
                let mut args = n.arguments.iter().filter_map(Argument::as_expression);
                args.any(|e| self.holds_function(e))
            }
            _ => false,
        }
    }

    pub(crate) fn literal_with_functions(
        &self,
        e: &'s Expression<'s>,
    ) -> Option<&'s ObjectExpression<'s>> {
        match unparen(e) {
            Expression::ObjectExpression(o) if self.holds_function(e) => Some(o),
            Expression::TSAsExpression(a) => self.literal_with_functions(const_inner(a)?),
            Expression::TSSatisfiesExpression(s) => self.literal_with_functions(&s.expression),
            _ => None,
        }
    }

    fn const_def(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        span: Span,
        name: &'s str,
    ) -> C<ConstDef<'s>> {
        let Some(init) = &d.init else {
            return fail(
                d.span,
                "constants-from-literals",
                "a constant needs a value",
            );
        };
        let taken = self.const_names.contains_key(name)
            || self.host_fns.contains_key(name)
            || builtin(name)
            || matches!(self.aliases.get(name), Some(Alias::Made(Ty::Res(_))))
            || matches!(self.aliases.get(name), Some(Alias::Made(t)) if self.t.class_of(t).is_some());
        if taken {
            return taken_name(span, name);
        }
        self.const_shape(init, Some(d))?;
        let want = match &d.type_annotation {
            Some(ta) => Some(self.resolve(&ta.type_annotation)?),
            None => None,
        };
        let (frame, x) = self.apart(init, want.as_ref(), true)?;
        if want.is_none() && x.ty == Ty::NullLit {
            return fail(
                d.span,
                "null-with-a-type",
                "`null` needs a type: `const X: T | null = null`",
            );
        }
        let written = want.is_some();
        let ty = want.unwrap_or_else(|| x.ty.clone().value());
        let held = holds_object(&ty);
        if matches!(ty, Ty::Fn(_) | Ty::Res(_) | Ty::Void) || !held && self.holds_function(init) {
            return fail(
                d.span,
                "constants-from-literals",
                "a module constant holds a value made of literals",
            );
        }
        widenings::in_expr(&self.t, &x, &mut self.widenings);
        let known = x.known.clone().filter(|_| !written);
        let held = held.then(|| self.held_const(name, d.span, frame, x, ty.deep()));
        Ok(ConstDef {
            init,
            ty,
            written,
            known,
            held,
        })
    }

    fn held_const(&mut self, name: &str, span: Span, fr: Frame<'s>, x: Expr, ret: Ty) -> FuncId {
        let func = self.reserve(Rc::new(FnSig {
            params: vec![],
            ret: ret.clone(),
            asy: false,
        }));
        let kind = StmtKind::Return(Some(self.convert(x, &ret)));
        self.done[func] = Some(Func {
            name: name.to_owned(),
            span,
            shape: Shape::Constant,
            locals: fr.locals,
            lams: fr.lams,
            params: vec![],
            ret,
            asy: false,
            body: vec![Stmt { kind, span }],
        });
        func
    }

    pub(crate) fn apart(
        &mut self,
        init: &'s Expression<'s>,
        want: Option<&Ty>,
        in_const: bool,
    ) -> C<(Frame<'s>, Expr)> {
        self.frames.push(Frame::new());
        let outer = std::mem::replace(&mut self.in_const, in_const);
        let r = loop {
            let m = self.mark();
            let r = match want {
                Some(t) => self.expr_as(init, t),
                None => self.expr(init, None),
            };
            if self.widened.is_empty() || !self.keep_widened_in(init.span()) {
                break r;
            }
            self.undo(&m);
        };
        self.in_const = outer;
        let frame = self.frames.pop().expect("the frame pushed above");
        r.map(|x| (frame, x))
    }

    pub(crate) fn const_shape(&mut self, e: &'s Expression<'s>, me: Me<'s>) -> C<()> {
        match unparen(e) {
            Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::NullLiteral(_) => Ok(()),
            Expression::TemplateLiteral(t) => t
                .expressions
                .iter()
                .try_for_each(|x| self.const_shape(x, me)),
            Expression::UnaryExpression(u) => match u.operator {
                UnaryOperator::UnaryNegation
                | UnaryOperator::LogicalNot
                | UnaryOperator::BitwiseNot => self.const_shape(&u.argument, me),
                _ => not_constant(u.span),
            },
            Expression::BinaryExpression(b) => {
                self.const_shape(&b.left, me)?;
                self.const_shape(&b.right, me)
            }
            Expression::LogicalExpression(l) => {
                self.const_shape(&l.left, me)?;
                self.const_shape(&l.right, me)
            }
            Expression::ConditionalExpression(c) => {
                self.const_shape(&c.test, me)?;
                self.const_shape(&c.consequent, me)?;
                self.const_shape(&c.alternate, me)
            }
            e if self.own_constant(e) => Ok(()),
            Expression::StaticMemberExpression(m) => {
                self.only_called(m)?;
                self.const_shape(&m.object, me)
            }
            Expression::ComputedMemberExpression(c) => {
                self.const_shape(&c.object, me)?;
                self.const_shape(&c.expression, me)
            }
            Expression::ArrayExpression(a) => {
                for el in &a.elements {
                    match el {
                        ArrayExpressionElement::SpreadElement(s) => {
                            self.const_shape(&s.argument, me)?
                        }
                        ArrayExpressionElement::Elision(x) => return not_constant(x.span),
                        x => self.const_shape(x.to_expression(), me)?,
                    }
                }
                Ok(())
            }
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => self.const_shape(&p.value, me)?,
                        ObjectPropertyKind::SpreadProperty(s) => {
                            self.const_shape(&s.argument, me)?
                        }
                        ObjectPropertyKind::MethodProperty(m) => return not_constant(m.span),
                    }
                }
                Ok(())
            }
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => Ok(()),
            Expression::Identifier(id) => self.const_above(id, me),
            Expression::TSAsExpression(a) => self.const_shape(&a.expression, me),
            Expression::TSSatisfiesExpression(s) => self.const_shape(&s.expression, me),
            Expression::CallExpression(c) if decimal_text(c) => Ok(()),
            Expression::NewExpression(n)
                if ident_of(&n.callee).is_some_and(|n| Some(n) == me.and_then(name_of)) =>
            {
                self.const_shape(&n.callee, me)
            }
            Expression::NewExpression(n) if self.collection_made(n) => {
                self.const_args(&n.arguments, me)
            }
            Expression::CallExpression(c) if let Some(on) = self.lists_constant(c) => {
                self.const_shape(on, me)
            }
            Expression::CallExpression(c) if converts(c) => self.const_args(&c.arguments, me),
            other => not_constant(other.span()),
        }
    }

    fn const_above(&mut self, id: &'s IdentifierReference<'s>, me: Me<'s>) -> C<()> {
        let n = id.name.as_str();
        if Some(n) == me.and_then(name_of) {
            return fail(
                id.span,
                "constants-above",
                format!("`{n}` cannot use itself"),
            );
        }
        let function = self.fn_from.get(n).copied();
        let at = self.const_decls.get(n).map(|d| d.span.start);
        let at = at.or(function.flatten());
        if at.zip(me).is_some_and(|(at, me)| at > me.span.start) {
            return fail(
                id.span,
                "constants-above",
                format!(
                    "`{n}` is declared further down: a constant uses only the constants above it"
                ),
            );
        }
        if function.is_some() {
            return Ok(());
        }
        match self.const_named(n, id.span)? {
            Some(_) => Ok(()),
            None if builtin(n) => called_only(n, id.span),
            None => not_constant(id.span),
        }
    }

    fn const_args(&mut self, args: &'s [Argument<'s>], me: Me<'s>) -> C<()> {
        args.iter().try_for_each(|a| match a.as_expression() {
            Some(e) => self.const_shape(e, me),
            None => not_constant(a.span()),
        })
    }

    fn collection_made(&self, n: &NewExpression<'_>) -> bool {
        ident_of(&n.callee).is_some_and(|n| self.library_type(n).is_some())
    }

    pub(crate) fn texts_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Option<Expr>> {
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(None);
        };
        let Ty::Array(el, seal, _) = want else {
            return Ok(None);
        };
        if !seal.readonly() || !matches!(**el, Ty::Str | Ty::Lits(_)) || self.in_const {
            return Ok(None);
        }
        if self.lookup(id)?.is_some() {
            return Ok(None);
        }
        let Some(k) = self.const_named(id.name.as_str(), id.span)? else {
            return Ok(None);
        };
        let Some(def) = self.consts[k].clone() else {
            return Err(Fail::Told);
        };
        let texts = matches!(&def.ty, Ty::Array(own, ..) if matches!(**own, Ty::Str | Ty::Lits(_)));
        if !texts || self.t.assignable(&def.ty.deep(), want) {
            return Ok(None);
        }
        let key = (k, want.clone());
        let made = match self.restated.get(&key) {
            Some(made) => *made,
            None => {
                let (frame, x) = self.apart(written_list(def.init), Some(want), true)?;
                let held = self.held_const(&id.name, id.span, frame, x, want.deep());
                self.consts.push(Some(ConstDef {
                    ty: want.clone(),
                    written: true,
                    known: None,
                    held: Some(held),
                    ..def
                }));
                self.restated.insert(key, self.consts.len() - 1);
                self.consts.len() - 1
            }
        };
        self.const_use(made, None, e.span()).map(Some)
    }

    pub(crate) fn const_use(&mut self, k: usize, exp: Option<&Ty>, span: Span) -> C<Expr> {
        let Some(def) = self.consts[k].clone() else {
            return Err(Fail::Told);
        };
        if let Some(func) = def.held {
            let ty = if self.in_const { def.ty } else { def.ty.deep() };
            return Ok(Expr::new(Kind::Call(func, vec![]), ty, span).with(def.known));
        }
        let outer = std::mem::replace(&mut self.in_const, true);
        let r = self.expr_as(def.init, &def.ty);
        self.in_const = outer;
        let mut e = r?;
        let (ty, own) = def.ty.deep().opened();
        if !outer {
            e.ty = ty;
        }
        if def.written {
            e.known = own;
        }
        e.loose = !def.written && self.loose(def.init, &e);
        if let Kind::Cast(..) = e.kind {
            let (ty, known, loose) = (e.ty.clone(), e.known.clone(), e.loose);
            let whole = Expr::new(Kind::Fit(Box::new(e)), ty, span).with(known);
            e = Expr { loose, ..whole };
        }
        e.span = span;
        Ok(self.as_lits(e, exp))
    }
}

fn written_list<'s>(e: &'s Expression<'s>) -> &'s Expression<'s> {
    match unparen(e) {
        Expression::TSAsExpression(a) => written_list(&a.expression),
        Expression::TSSatisfiesExpression(s) => written_list(&s.expression),
        e => e,
    }
}

fn decimal_text(c: &CallExpression<'_>) -> bool {
    ident_of(&c.callee) == Some("decimal")
        && matches!(&c.arguments[..], [Argument::StringLiteral(_)])
}

fn converts(c: &CallExpression<'_>) -> bool {
    ident_of(&c.callee).is_some_and(|name| Num::ALL.iter().any(|n| n.conv() == name))
}

pub(crate) fn not_constant<T>(span: Span) -> C<T> {
    fail(
        span,
        "constants-from-literals",
        "a module constant is built from literals and the constants above it: compute other values inside a function",
    )
}
