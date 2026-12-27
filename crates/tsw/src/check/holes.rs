use std::rc::Rc;

use oxc_ast::ast::{
    ArrayExpression, ArrowFunctionExpression, Expression, ObjectExpression, ObjectPropertyKind,
    PropertyKey, TSLiteral, TSSignature, TSType, TSTypeName, TSTypeOperatorOperator,
    TSTypeReference,
};
use oxc_span::Span;

use crate::syntax::unparen;
use crate::types::Ty;

use super::flow::Fact;
use super::generic::{GenDecl, GenKind};
use super::objlit::key_name;
use super::targs::{Binds, mentions};
use super::{C, Check};

#[derive(Clone, Copy)]
pub(crate) struct Written<'p, 's> {
    pub(crate) pat: &'s TSType<'s>,
    pub(crate) params: &'p [&'s str],
    pub(crate) span: Span,
}

pub(crate) fn has_hole(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NullLiteral(_) => true,
        Expression::ArrayExpression(l) => {
            let mut each = l.elements.iter().filter_map(|x| x.as_expression());
            l.elements.is_empty() || each.any(has_hole)
        }
        Expression::ObjectExpression(o) => values(o).any(has_hole),
        _ => false,
    }
}

fn has_empty(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::ArrayExpression(l) => {
            let mut each = l.elements.iter().filter_map(|x| x.as_expression());
            l.elements.is_empty() || each.any(has_empty)
        }
        Expression::ObjectExpression(o) => values(o).any(has_empty),
        _ => false,
    }
}

fn values<'b, 's>(o: &'b ObjectExpression<'s>) -> impl Iterator<Item = &'b Expression<'s>> {
    o.properties.iter().filter_map(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) => Some(&p.value),
        _ => None,
    })
}

fn value_of<'s>(o: &'s ObjectExpression<'s>, name: &str) -> Option<&'s Expression<'s>> {
    o.properties.iter().find_map(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => {
            (key_name(&p.key) == Some(name)).then_some(&p.value)
        }
        _ => None,
    })
}

fn fields<'s>(members: &'s [TSSignature<'s>]) -> impl Iterator<Item = (&'s str, &'s TSType<'s>)> {
    members.iter().filter_map(|m| match m {
        TSSignature::TSPropertySignature(p) => {
            let PropertyKey::StaticIdentifier(k) = &p.key else {
                return None;
            };
            Some((
                k.name.as_str(),
                &p.type_annotation.as_ref()?.type_annotation,
            ))
        }
        _ => None,
    })
}

fn of_kind<'s>(members: &'s [TSSignature<'s>], o: &'s ObjectExpression<'s>) -> bool {
    let mut kinds = fields(members).filter_map(|(name, t)| match t {
        TSType::TSLiteralType(l) => Some((&l.literal, value_of(o, name)?)),
        _ => None,
    });
    let one = kinds.next();
    one.is_some_and(|(kind, given)| match (kind, unparen(given)) {
        (TSLiteral::StringLiteral(a), Expression::StringLiteral(b)) => a.value == b.value,
        (TSLiteral::BooleanLiteral(a), Expression::BooleanLiteral(b)) => a.value == b.value,
        _ => false,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn unify_written(
        &mut self,
        w: Written<'_, 's>,
        e: &'s Expression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        if !mentions(w.pat, w.params) {
            return Ok(());
        }
        match (w.pat, unparen(e)) {
            (_, Expression::NullLiteral(_)) => Ok(()),
            (_, Expression::ArrayExpression(l)) if l.elements.is_empty() => Ok(()),
            (TSType::TSParenthesizedType(p), _) => {
                let pat = &p.type_annotation;
                self.unify_written(Written { pat, ..w }, e, binds)
            }
            (TSType::TSTypeOperatorType(o), _)
                if o.operator == TSTypeOperatorOperator::Readonly =>
            {
                let pat = &o.type_annotation;
                self.unify_written(Written { pat, ..w }, e, binds)
            }
            (TSType::TSArrayType(a), Expression::ArrayExpression(l)) => {
                let pat = &a.element_type;
                self.elements_written(Written { pat, ..w }, l, binds)
            }
            (TSType::TSTypeLiteral(l), Expression::ObjectExpression(o)) => {
                self.fields_written(&l.members, w, o, binds)
            }
            (TSType::TSUnionType(u), _) => {
                let kinds = u.types.iter();
                let kinds: Vec<&'s TSType<'s>> = kinds
                    .filter(|t| !matches!(t, TSType::TSNullKeyword(_)))
                    .collect();
                match (&kinds[..], unparen(e)) {
                    ([pat], _) => self.unify_written(Written { pat, ..w }, e, binds),
                    (_, Expression::ObjectExpression(o)) => self.kinds_written(&kinds, w, o, binds),
                    _ => self.unify_seen(w, e, binds),
                }
            }
            (TSType::TSTypeReference(r), _) if r.type_arguments.is_some() => {
                self.named_written(r, w, e, binds)
            }
            _ => self.unify_seen(w, e, binds),
        }
    }

    fn unify_seen(
        &mut self,
        w: Written<'_, 's>,
        e: &'s Expression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        if has_hole(e) || matches!(unparen(e), Expression::ArrowFunctionExpression(_)) {
            return Ok(());
        }
        let Some(ty) = self.type_seen(e) else {
            return Ok(());
        };
        self.unify(w.pat, &Fact::bare(ty), w.params, binds, w.span)
    }

    fn type_seen(&mut self, e: &'s Expression<'s>) -> Option<Ty> {
        self.type_only(|s| Ok(s.expr(e, None)?.ty.value().every_case()))
    }

    fn elements_written(
        &mut self,
        w: Written<'_, 's>,
        l: &'s ArrayExpression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        let mut each = l.elements.iter().filter_map(|x| x.as_expression());
        each.try_for_each(|x| self.unify_written(w, x, binds))
    }

    fn fields_written(
        &mut self,
        members: &'s [TSSignature<'s>],
        w: Written<'_, 's>,
        o: &'s ObjectExpression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        for (name, pat) in fields(members) {
            if let Some(x) = value_of(o, name) {
                self.unify_written(Written { pat, ..w }, x, binds)?;
            }
        }
        Ok(())
    }

    fn kinds_written(
        &mut self,
        kinds: &[&'s TSType<'s>],
        w: Written<'_, 's>,
        o: &'s ObjectExpression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        for kind in kinds {
            if let TSType::TSTypeLiteral(l) = kind
                && of_kind(&l.members, o)
            {
                self.fields_written(&l.members, w, o, binds)?;
            }
        }
        Ok(())
    }

    fn named_written(
        &mut self,
        r: &'s TSTypeReference<'s>,
        w: Written<'_, 's>,
        e: &'s Expression<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        let (TSTypeName::IdentifierReference(id), Some(ta)) = (&r.type_name, &r.type_arguments)
        else {
            return Ok(());
        };
        let n = id.name.as_str();
        match (n, &ta.params[..], unparen(e)) {
            ("Readonly", [pat], _) => return self.unify_written(Written { pat, ..w }, e, binds),
            ("ReadonlyArray", [pat], Expression::ArrayExpression(l)) => {
                return self.elements_written(Written { pat, ..w }, l, binds);
            }
            _ => {}
        }
        let Some(GenDecl { params, kind }) = self.gtypes.get(n) else {
            return self.unify_seen(w, e, binds);
        };
        let (names, kind) = (Rc::clone(&params.names), *kind);
        let mut inner: Binds = vec![None; names.len()];
        let own = Written {
            pat: w.pat,
            params: &names,
            span: w.span,
        };
        match (kind, unparen(e)) {
            (GenKind::Iface(d), Expression::ObjectExpression(o)) => {
                self.fields_written(&d.body.body, own, o, &mut inner)?;
            }
            (GenKind::Alias(pat), _) => {
                self.unify_written(Written { pat, ..own }, e, &mut inner)?;
            }
            _ => return self.unify_seen(w, e, binds),
        }
        self.unify_args(&ta.params, inner, w.params, binds, w.span)
    }

    pub(crate) fn told_by_another(&mut self, l: &'s ArrayExpression<'s>) -> Option<Ty> {
        let mut each = l.elements.iter().filter_map(|x| x.as_expression());
        let object = |e: &&Expression<'_>| matches!(unparen(e), Expression::ObjectExpression(_));
        each.next().filter(|e| object(e) && has_empty(e))?;
        let whole = each.find(|e| object(e) && !has_hole(e))?;
        self.type_seen(whole)
    }

    pub(crate) fn told_total(
        &mut self,
        f: &'s Expression<'s>,
        start: &'s Expression<'s>,
    ) -> C<Option<Ty>> {
        let Expression::ArrowFunctionExpression(f) = unparen(f) else {
            return Ok(None);
        };
        if !has_hole(start) {
            return Ok(None);
        }
        match first_type(f) {
            Some(t) => self.resolve(t).map(Some),
            None => Ok(None),
        }
    }
}

fn first_type<'s>(f: &'s ArrowFunctionExpression<'s>) -> Option<&'s TSType<'s>> {
    let first = f.params.items.first()?;
    Some(&first.type_annotation.as_ref()?.type_annotation)
}
