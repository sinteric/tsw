use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, ObjectPropertyKind, UnaryOperator,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::syntax::{builtin, unparen};
use crate::types::Ty;

use super::decl::taken_name;
use super::resolve::Alias;
use super::{C, Check, Fail, Frame, fail};

#[derive(Clone)]
pub(crate) struct ConstDef<'s> {
    pub(crate) init: &'s Expression<'s>,
    pub(crate) ty: Ty,
    pub(crate) lit: Option<&'s str>,
}

impl<'s> Check<'s> {
    pub(crate) fn module_consts(&mut self, decls: &[&'s VariableDeclaration<'s>]) {
        for v in decls {
            for d in &v.declarations {
                if let BindingPattern::BindingIdentifier(b) = &d.id {
                    self.later_consts.push(b.name.as_str());
                }
            }
        }
        for v in decls {
            if v.kind != VariableDeclarationKind::Const {
                let r = fail(
                    v.span,
                    "no-module-variables",
                    "a variable outside functions does not survive the call: pass the value in and return the new one, or make it a `const`",
                );
                self.told::<()>(r);
                continue;
            }
            for d in &v.declarations {
                let r = self.module_const(d);
                self.told(r);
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
        let def = self.const_def(d, b.span, name);
        if self.const_names.contains_key(name) {
            return def.map(|_| ());
        }
        let (def, r) = match def {
            Ok(def) => (Some(def), Ok(())),
            Err(e) => (None, Err(e)),
        };
        self.const_names.insert(name, self.consts.len());
        self.consts.push(def);
        r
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
            || matches!(self.aliases.get(name), Some(Alias::Res(_)))
            || matches!(self.aliases.get(name), Some(Alias::Struct(i)) if self.t.structs[*i].cls.is_some());
        if taken {
            return taken_name(span, name);
        }
        self.const_shape(init, name)?;
        let ty = match &d.type_annotation {
            Some(ta) => {
                let t = self.resolve(&ta.type_annotation)?;
                self.apart(init, Some(&t), true)?;
                t
            }
            None => match self.apart(init, None, true)? {
                Ty::NullLit => {
                    return fail(
                        d.span,
                        "null-with-a-type",
                        "`null` needs a type: `const X: T | null = null`",
                    );
                }
                t => t.value(),
            },
        };
        if let Ty::Fn(_) | Ty::Res(_) | Ty::Void = ty {
            return fail(
                d.span,
                "constants-from-literals",
                "a module constant holds a value made of literals",
            );
        }
        let lit = match (&d.type_annotation, unparen(init)) {
            (None, Expression::StringLiteral(s)) => s.value.as_str(),
            _ => None,
        };
        Ok(ConstDef { init, ty, lit })
    }

    pub(crate) fn apart(
        &mut self,
        init: &'s Expression<'s>,
        want: Option<&Ty>,
        in_const: bool,
    ) -> C<Ty> {
        self.frames.push(Frame::new());
        let outer = std::mem::replace(&mut self.in_const, in_const);
        let r = match want {
            Some(t) => self.expr_as(init, t),
            None => self.expr(init, None),
        };
        self.in_const = outer;
        self.frames.pop();
        r.map(|e| e.ty)
    }

    pub(crate) fn const_shape(&self, e: &'s Expression<'s>, me: &str) -> C<()> {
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
                    fail(
                        id.span,
                        "constants-above",
                        format!("`{n}` cannot use itself"),
                    )
                } else if self.const_names.contains_key(n) {
                    Ok(())
                } else if self.later_consts.contains(&n) {
                    fail(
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

    pub(crate) fn const_use(&mut self, k: usize, exp: Option<&Ty>, span: Span) -> C<Expr> {
        let Some(def) = self.consts[k].clone() else {
            return Err(Fail::Told);
        };
        if let Some(e) = self.lit_use(def.lit, exp, span) {
            return Ok(e);
        }
        let outer = std::mem::replace(&mut self.in_const, true);
        let r = self.expr_as(def.init, &def.ty);
        self.in_const = outer;
        let mut e = r?;
        if !outer {
            e.ty = def.ty.deep();
        }
        Ok(e)
    }
}

fn not_constant<T>(span: Span) -> C<T> {
    fail(
        span,
        "constants-from-literals",
        "a module constant is built from literals and the constants above it: compute other values inside a function",
    )
}
