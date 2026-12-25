use oxc_ast::ast::{
    ArrayPatternElement, BindingPattern, Expression, PropertyKey, VariableDeclarator,
};
use oxc_span::GetSpan;

use crate::ir::{Expr, Kind, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::Ty;

use super::stmt::NewVar;
use super::{C, Check, fail, fail_fix};

impl<'s> Check<'s> {
    pub(crate) fn destructure(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        mutable: bool,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let BindingPattern::ObjectPattern(op) = &d.id else {
            return self.array_pattern(d);
        };
        let Some(init) = &d.init else {
            return fail(
                d.span,
                "start-with-a-value",
                "a variable needs an initial value",
            );
        };
        if let Some(r) = &op.rest {
            return fail(
                r.span,
                "destructure-names",
                "`...rest` in a pattern is not supported: name each field, `const { a, b } = p`",
            );
        }
        let written = match &d.type_annotation {
            Some(ta) => Some(self.resolve(&ta.type_annotation)?),
            None => None,
        };
        let from = self.initial(init, written.as_ref(), out)?;
        if !matches!(from.ty, Ty::Struct(..) | Ty::Variant(..)) {
            return fail(
                init.span(),
                "destructure-names",
                format!(
                    "`{{ ... }}` takes fields from a record, not {}",
                    self.name(&from.ty)
                ),
            );
        }
        let ot = from.ty.clone();
        let src = self.new_local(ot.clone());
        out.push(Stmt {
            kind: StmtKind::Let(src, from),
            span: d.span,
        });
        for p in &op.properties {
            let PropertyKey::StaticIdentifier(k) = &p.key else {
                return fail(
                    p.key.span(),
                    "destructure-names",
                    "name the field: `const { a } = p`",
                );
            };
            let key = k.name.as_str();
            let BindingPattern::BindingIdentifier(b) = &p.value else {
                return fail(
                    p.value.span(),
                    "destructure-names",
                    format!(
                        "a pattern names fields one level deep, with no defaults: `const {{ {key} }} = p`, then read deeper fields or use `??`"
                    ),
                );
            };
            let (i, ft) = self.readable(&ot, key, p.span)?;
            let ty = if mutable {
                ft.clone().value()
            } else {
                ft.clone()
            };
            let whole = Expr::new(Kind::Local(src), ot.clone(), p.span);
            let x = Expr::new(Kind::Field(Box::new(whole), i), ft, p.span);
            let new = NewVar {
                mutable,
                read: false,
                known: None,
                fixed: None,
                ro_init: None,
                frozen: self.alias_frozen(init, &ty)?,
            };
            self.let_value(x, &ty, b, &new, p.span, out);
        }
        Ok(())
    }

    fn array_pattern(&self, d: &'s VariableDeclarator<'s>) -> C<()> {
        let BindingPattern::ArrayPattern(ap) = &d.id else {
            return fail(
                d.span,
                "destructure-names",
                "this pattern is not supported: name the variable",
            );
        };
        let fix = match d.init.as_ref().map(unparen) {
            Some(Expression::Identifier(src)) if ap.rest.is_none() => {
                let mut parts = vec![];
                for (i, el) in ap.elements.iter().enumerate() {
                    match el {
                        ArrayPatternElement::Elision(_) => {}
                        ArrayPatternElement::BindingIdentifier(b) => {
                            parts.push(format!("{} = {}[{i}]", b.name, src.name));
                        }
                        _ => {
                            parts.clear();
                            break;
                        }
                    }
                }
                (!parts.is_empty()).then(|| (d.span, parts.join(", ")))
            }
            _ => None,
        };
        fail_fix(
            ap.span,
            "no-array-destructuring",
            "an array can be shorter than the pattern, so `[a, b] = xs` is not checked: read each element, `const a = xs[0];`, which is `T | null`",
            fix,
        )
    }
}
