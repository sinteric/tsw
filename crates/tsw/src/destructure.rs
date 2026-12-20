use oxc_ast::ast::{
    ArrayPatternElement, BindingPattern, Expression, PropertyKey, VariableDeclarator,
};
use oxc_span::GetSpan;
use wasm_encoder::{Instruction as I, ValType};

use crate::cx::Cx;
use crate::syntax::unparen;
use crate::types::{Local, Ty};
use crate::{R, err, err_rule, err_rule_fix};

impl<'s> Cx<'s> {
    pub(crate) fn destructure(&mut self, d: &'s VariableDeclarator<'s>, mutable: bool) -> R<()> {
        let BindingPattern::ObjectPattern(op) = &d.id else {
            return self.array_pattern(d);
        };
        let Some(init) = &d.init else {
            return err(d.span, "a variable needs an initial value");
        };
        if let Some(r) = &op.rest {
            return err_rule(
                r.span,
                "destructure-names",
                "`...rest` in a pattern is not supported: name each field, `const { a, b } = p`",
            );
        }
        if let Expression::AwaitExpression(a) = init {
            self.await_span = Some(a.span);
        }
        let ot = match &d.type_annotation {
            Some(ta) => {
                let t = self.resolve(&ta.type_annotation)?;
                self.expr_as(init, &t)?;
                t
            }
            None => self.expr(init, None)?,
        };
        if !matches!(ot, Ty::Struct(..) | Ty::Variant(..)) {
            return err(
                init.span(),
                format!(
                    "`{{ ... }}` takes fields from a record, not {}",
                    self.ty_name(&ot)
                ),
            );
        }
        let src = self.tmp(ValType::I32);
        self.e(I::LocalSet(src));
        for p in &op.properties {
            let key = match &p.key {
                PropertyKey::StaticIdentifier(k) => k.name.as_str(),
                _ => return err(p.key.span(), "name the field: `const { a } = p`"),
            };
            let BindingPattern::BindingIdentifier(b) = &p.value else {
                return err_rule(
                    p.value.span(),
                    "destructure-names",
                    format!(
                        "a pattern names fields one level deep, with no defaults: `const {{ {key} }} = p`, then read deeper fields or use `??`"
                    ),
                );
            };
            self.member_checks(&ot, key, p.span)?;
            let (off, ft) = self.field(&ot, key, p.span)?;
            self.e(I::LocalGet(src));
            self.load(&ft, off);
            let ty = if mutable { ft.value() } else { ft };
            if self.sharing.cells.contains(&b.span.start) {
                self.bind_cell(b.name.as_str(), ty);
                continue;
            }
            let idx = self.new_local(&ty);
            self.set_vals(idx, &ty);
            self.freeze_alias(init, idx, &ty);
            self.var_types.insert(idx, ty.clone().value());
            self.scopes.last_mut().unwrap().insert(
                b.name.to_string(),
                Local {
                    ty,
                    idx,
                    mutable,
                    lam: None,
                    cell: false,
                    lit: None,
                },
            );
        }
        Ok(())
    }

    fn member_checks(&self, ot: &Ty, key: &str, span: oxc_span::Span) -> R<()> {
        if key == "kind" && matches!(ot, Ty::Variant(..)) {
            return err_rule(
                span,
                "kind-is-not-a-value",
                "compare `.kind` with a string literal (`x.kind === \"...\"`) or switch on it; kinds are not values",
            );
        }
        let Some(ci) = self.class_of(ot) else {
            return Ok(());
        };
        if self.classes[ci].methods.iter().any(|m| m.name == key) {
            return err_rule(
                span,
                "no-detached-method",
                format!("methods cannot be taken as values: call it, `x.{key}(...)`"),
            );
        }
        let st = self.classes[ci].st;
        if let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == key)
            && self.classes[ci].private[p]
            && self.cur_class != Some(ci)
        {
            return err_rule(
                span,
                "private-stays-inside",
                format!("`{key}` is private to {}", self.ty_name(ot)),
            );
        }
        Ok(())
    }

    fn array_pattern(&self, d: &'s VariableDeclarator<'s>) -> R<()> {
        let BindingPattern::ArrayPattern(ap) = &d.id else {
            return err(d.span, "this pattern is not supported: name the variable");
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
        err_rule_fix(
            ap.span,
            "no-array-destructuring",
            "an array can be shorter than the pattern, so `[a, b] = xs` is not checked: read each element, `const a = xs[0];`, which is `T | null`",
            fix,
        )
    }
}
