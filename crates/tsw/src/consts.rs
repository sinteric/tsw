use std::collections::HashMap;

use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, ObjectPropertyKind, UnaryOperator,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_span::{GetSpan, Span};

use crate::cx::Cx;
use crate::syntax::{builtin, unparen};
use crate::types::Ty;
use crate::{R, err, err_rule};

#[derive(Clone)]
pub(crate) struct ConstDef<'s> {
    pub(crate) init: &'s Expression<'s>,
    pub(crate) ty: Ty,
    pub(crate) lit: Option<&'s str>,
}

impl<'s> Cx<'s> {
    pub(crate) fn module_consts(&mut self, decls: &[&'s VariableDeclaration<'s>]) -> R<()> {
        for v in decls {
            for d in &v.declarations {
                if let BindingPattern::BindingIdentifier(b) = &d.id {
                    self.later_consts.push(b.name.as_str());
                }
            }
        }
        for v in decls {
            self.module_const(v)?;
        }
        Ok(())
    }

    fn module_const(&mut self, v: &'s VariableDeclaration<'s>) -> R<()> {
        if v.kind != VariableDeclarationKind::Const {
            return err_rule(
                v.span,
                "no-module-variables",
                "a variable outside functions does not survive the call: pass the value in and return the new one, or make it a `const`",
            );
        }
        for d in &v.declarations {
            let BindingPattern::BindingIdentifier(b) = &d.id else {
                return err(d.span, "destructuring is not supported");
            };
            let Some(init) = &d.init else {
                return err(d.span, "a constant needs a value");
            };
            let name = b.name.as_str();
            let class = self
                .structs
                .iter()
                .any(|s| s.cls.is_some() && s.name == name)
                || self.resources.iter().any(|r| r.name == name);
            if self.const_names.contains_key(name)
                || self.host_fns.contains_key(name)
                || builtin(name)
                || class
            {
                return err(b.span, format!("`{name}` is already defined"));
            }
            self.const_shape(init, name)?;
            let ty = match &d.type_annotation {
                Some(ta) => {
                    let t = self.resolve(&ta.type_annotation)?;
                    self.const_value(init, Some(&t))?;
                    t
                }
                None => match self.const_value(init, None)? {
                    Ty::NullLit => {
                        return err(d.span, "`null` needs a type: `const X: T | null = null`");
                    }
                    t => t.value(),
                },
            };
            if let Ty::Fn(_) | Ty::Res(_) | Ty::Void = ty {
                return err(d.span, "a module constant holds a value made of literals");
            }
            self.const_names.insert(name, self.consts.len());
            let lit = match (&d.type_annotation, unparen(init)) {
                (None, Expression::StringLiteral(s)) => s.value.as_str(),
                _ => None,
            };
            self.consts.push(ConstDef { init, ty, lit });
        }
        Ok(())
    }

    pub(crate) fn const_value(&mut self, init: &'s Expression<'s>, want: Option<&Ty>) -> R<Ty> {
        self.apart(init, want, true)
    }

    pub(crate) fn apart(
        &mut self,
        init: &'s Expression<'s>,
        want: Option<&Ty>,
        in_const: bool,
    ) -> R<Ty> {
        let code = std::mem::take(&mut self.code);
        let locals = std::mem::take(&mut self.locals);
        let ck = self.ck.take();
        let n_params = std::mem::replace(&mut self.n_params, 0);
        let scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        let outer = std::mem::replace(&mut self.in_const, in_const);
        let r = self.unit(|s| match want {
            Some(t) => s.expr_as(init, t).map(|()| t.clone()),
            None => s.expr(init, None),
        });
        self.code = code;
        self.locals = locals;
        self.ck = ck;
        self.n_params = n_params;
        self.scopes = scopes;
        self.in_const = outer;
        r
    }

    pub(crate) fn const_shape(&self, e: &'s Expression<'s>, me: &str) -> R<()> {
        match unparen(e) {
            Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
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
            Expression::StaticMemberExpression(m) => self.const_shape(&m.object, me),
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
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                if n == me {
                    err(id.span, format!("`{n}` cannot use itself"))
                } else if self.const_names.contains_key(n) {
                    Ok(())
                } else if self.later_consts.contains(&n) {
                    err_rule(
                        id.span,
                        "constants-above",
                        format!(
                            "`{n}` is declared further down: a constant uses only the constants above it"
                        ),
                    )
                } else {
                    not_constant(id.span)
                }
            }
            other => not_constant(other.span()),
        }
    }

    pub(crate) fn const_use(&mut self, name: &str, exp: Option<&Ty>, span: Span) -> Option<R<Ty>> {
        let k = *self.const_names.get(name)?;
        if let Some(r) = self.lit_use(self.consts[k].lit, exp, span) {
            return Some(r);
        }
        let (init, ty) = (self.consts[k].init, self.consts[k].ty.clone());
        let scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        let outer = std::mem::replace(&mut self.in_const, true);
        let r = self.expr_as(init, &ty);
        self.in_const = outer;
        self.scopes = scopes;
        Some(r.map(|()| if outer { ty } else { ty.deep() }))
    }
}

fn not_constant<T>(span: Span) -> R<T> {
    err_rule(
        span,
        "constants-from-literals",
        "a module constant is built from literals and the constants above it: compute other values inside a function",
    )
}
