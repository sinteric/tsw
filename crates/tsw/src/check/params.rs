use oxc_ast::ast::{
    TSType, TSTypeName, TSTypeOperatorOperator, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation,
};
use oxc_span::Span;
use std::rc::Rc;

use crate::types::{Num, Shape, Ty};

use super::generic::GenCx;
use super::objects::bare;
use super::rigid::RULE;
use super::targs::mentions;
use super::{C, Check, fail};

const COUNT_RULE: &str = "type-argument-count";

#[derive(Clone, Default)]
pub(crate) struct Params<'s> {
    pub(crate) names: Rc<[&'s str]>,
    pub(crate) decl: Option<&'s TSTypeParameterDeclaration<'s>>,
    pub(crate) around: Rc<[Ty]>,
}

impl<'s> Params<'s> {
    pub(crate) fn needs(&self, i: usize) -> Option<&'s TSType<'s>> {
        self.decl?.params.get(i)?.constraint.as_ref()
    }

    pub(crate) fn otherwise(&self, i: usize) -> Option<&'s TSType<'s>> {
        self.decl?.params.get(i)?.default.as_ref()
    }

    pub(crate) fn own(&self) -> usize {
        self.names.len() - self.around.len()
    }

    pub(crate) fn within(mut self, around: &GenCx<'s>) -> Params<'s> {
        let kept = around.subst.iter().filter(|(n, _)| !self.names.contains(n));
        let (names, types): (Vec<&'s str>, Vec<Ty>) = kept.cloned().unzip();
        self.names = self.names.iter().copied().chain(names).collect();
        self.around = types.into();
        self
    }

    fn fewest(&self) -> usize {
        let all = 0..self.own();
        all.filter(|i| self.otherwise(*i).is_none()).count()
    }
}

pub(crate) struct Ask<'s> {
    params: Params<'s>,
    name: String,
    args: Vec<Ty>,
    inside: GenCx<'s>,
    from: GenCx<'s>,
    span: Span,
}

pub(crate) fn param_named<'s>(t: &'s TSType<'s>, names: &[&'s str]) -> Option<usize> {
    let TSType::TSTypeReference(r) = bare(t) else {
        return None;
    };
    let TSTypeName::IdentifierReference(id) = &r.type_name else {
        return None;
    };
    names.iter().position(|n| *n == id.name.as_str())
}

impl<'s> Check<'s> {
    pub(crate) fn type_params(
        &self,
        tp: Option<&'s TSTypeParameterDeclaration<'s>>,
    ) -> C<Params<'s>> {
        let Some(tp) = tp else {
            return Ok(Params::default());
        };
        let mut names: Vec<&'s str> = vec![];
        for (i, p) in tp.params.iter().enumerate() {
            let n = p.name.name.as_str();
            if p.r#in || p.out || p.r#const {
                return fail(
                    p.span,
                    "plain-parameters",
                    format!("write the type parameter as plain `{n}`"),
                );
            }
            if names.contains(&n) {
                return fail(
                    p.span,
                    "one-definition",
                    format!("duplicate type parameter `{n}`"),
                );
            }
            let before = tp.params[..i].iter().any(|p| p.default.is_some());
            if before && p.default.is_none() {
                return fail(
                    p.span,
                    COUNT_RULE,
                    format!(
                        "`{n}` comes after a type parameter with a default: give it one too, or write it first"
                    ),
                );
            }
            names.push(n);
        }
        let params = Params {
            names: names.into(),
            decl: Some(tp),
            around: Rc::default(),
        };
        for (i, p) in tp.params.iter().enumerate() {
            let mut at = i;
            for _ in &tp.params {
                let next = params.needs(at).and_then(|t| param_named(t, &params.names));
                let Some(next) = next else { break };
                at = next;
                if at == i {
                    return fail(
                        p.span,
                        RULE,
                        format!(
                            "`{0}` extends itself, which says nothing: write what it needs, or `<{0}>`",
                            p.name.name
                        ),
                    );
                }
            }
        }
        Ok(params)
    }

    pub(crate) fn all_default(&self, n: &str) -> bool {
        self.gtypes.get(n).is_some_and(|g| g.params.fewest() == 0)
    }

    pub(crate) fn with_defaults(
        &mut self,
        n: &str,
        params: &Params<'s>,
        mut args: Vec<Ty>,
        span: Span,
    ) -> C<Vec<Ty>> {
        let (most, fewest) = (params.own(), params.fewest());
        if args.len() > most || args.len() < fewest {
            let takes = if most == fewest {
                format!("{most}")
            } else {
                format!("{fewest} to {most}")
            };
            return fail(
                span,
                COUNT_RULE,
                format!("`{n}` takes {takes} type argument(s), got {}", args.len()),
            );
        }
        for i in args.len()..most {
            let other = params
                .otherwise(i)
                .expect("only the last ones have defaults");
            args.push(self.resolved_with(params, &args, other)?);
        }
        args.extend(params.around.iter().cloned());
        Ok(args)
    }

    pub(crate) fn resolved_with(
        &mut self,
        params: &Params<'s>,
        args: &[Ty],
        t: &'s TSType<'s>,
    ) -> C<Ty> {
        let own = args.iter().take(params.own());
        let around = params.names[params.own()..].iter().zip(&*params.around);
        let subst = params.names.iter().zip(own).chain(around);
        let subst = subst.map(|(n, t)| (*n, t.clone()));
        let inside = GenCx {
            subst: subst.collect(),
            ..self.gcx.clone()
        };
        self.in_gen(inside, |s| s.resolve(t))
    }

    pub(crate) fn ask(
        &mut self,
        params: &Params<'s>,
        key: &(&'s str, Vec<Ty>),
        inside: &GenCx<'s>,
        span: Span,
    ) {
        let needs = (0..params.own()).any(|i| params.needs(i).is_some());
        if !needs || self.for_all.as_ref() == Some(key) {
            return;
        }
        self.asks.push(Ask {
            params: params.clone(),
            name: crate::library::shown(key.0).to_owned(),
            args: key.1.clone(),
            inside: inside.clone(),
            from: self.gcx.clone(),
            span,
        });
    }

    pub(crate) fn asked<T>(&mut self, from: usize, r: C<T>) -> C<T> {
        if r.is_err() {
            self.asks.truncate(from);
            return r;
        }
        if self.asks_wait || !self.filled || !self.filling.is_empty() {
            return r;
        }
        while self.asks.len() > from {
            let a = self.asks.remove(from);
            if let Err(e) = self.answer(&a) {
                self.asks.truncate(from);
                return Err(e);
            }
        }
        r
    }

    pub(crate) fn asked_all(&mut self) {
        for a in std::mem::take(&mut self.asks) {
            let r = self.answer(&a);
            self.told(r);
        }
    }

    fn answer(&mut self, a: &Ask<'s>) -> C<()> {
        for (i, t) in a.args.iter().enumerate() {
            if let Some(needs) = a.params.needs(i) {
                let need = self.in_gen(a.inside.clone(), |s| s.need_type(needs))?;
                let what = format!("{}` of `{}", a.params.names[i], a.name);
                if matches!(bare(needs), TSType::TSObjectKeyword(_)) {
                    self.is_an_object(&what, t, a.span)?;
                    continue;
                }
                self.in_gen(a.from.clone(), |s| s.meets_need(&what, t, &need, a.span))?;
            }
        }
        Ok(())
    }

    pub(crate) fn need_type(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        match bare(t) {
            TSType::TSObjectKeyword(_) => self.literal_type(&[]),
            _ => self.resolve(t),
        }
    }

    fn is_an_object(&self, what: &str, t: &Ty, span: Span) -> C<()> {
        let object = matches!(
            self.t.bound(t),
            Ty::Struct(..)
                | Ty::Union(..)
                | Ty::Cases(..)
                | Ty::Made
                | Ty::Array(..)
                | Ty::Fn(_)
                | Ty::Res(_)
                | Ty::Never
        );
        if object {
            return Ok(());
        }
        fail(
            span,
            "outside-constraint",
            format!("`{what}` extends object, and {} is not one", self.name(t)),
        )
    }

    pub(crate) fn meets_need(&self, what: &str, t: &Ty, need: &Ty, span: Span) -> C<()> {
        if self.is_among(t, need) || self.is_among(t, &need.deep()) {
            return Ok(());
        }
        fail(
            span,
            "outside-constraint",
            format!(
                "`{what}` extends {}, and {} is not one",
                self.name(need),
                self.name(t)
            ),
        )
    }

    pub(crate) fn is_among(&self, t: &Ty, need: &Ty) -> bool {
        match (t, need) {
            (_, Ty::Unknown) => true,
            (Ty::Array(a, ..), Ty::Array(b, ..)) if **b == Ty::Unknown => {
                (need.readonly() || !t.readonly()) && self.is_among(a, b)
            }
            _ => self.t.satisfied(t, need) || self.has_length(t, need),
        }
    }

    fn has_length(&self, t: &Ty, need: &Ty) -> bool {
        let Ty::Struct(st, _) = need else {
            return false;
        };
        let only = match self.t.fields(*st) {
            [(name, Ty::Num(n))] => name == "length" && matches!(n, Num::I64 | Num::F64),
            _ => false,
        };
        let t = self.t.bound(t);
        let long = matches!(t, Ty::Str | Ty::Lits(_) | Ty::Forms(_) | Ty::Array(..))
            || self.t.tuple(&t).is_some();
        only && self.t.structs[*st].shape == Shape::Object && long
    }

    pub(crate) fn keep_literals(&mut self, params: &Params<'s>) -> Vec<bool> {
        let all = 0..params.names.len();
        all.map(|i| {
            let needs = params.needs(i);
            let needed = |k: usize| {
                let own = params.needs(k).and_then(|t| param_named(t, &params.names));
                own == Some(i)
            };
            needs.is_some_and(|t| self.keeps(params, t, 0)) || (0..params.names.len()).any(needed)
        })
        .collect()
    }

    fn keeps(&mut self, params: &Params<'s>, t: &'s TSType<'s>, depth: usize) -> bool {
        if depth > params.names.len() {
            return false;
        }
        match bare(t) {
            TSType::TSTypeOperatorType(o) => o.operator == TSTypeOperatorOperator::Keyof,
            TSType::TSUnionType(u) => u.types.iter().any(|t| self.keeps(params, t, depth)),
            t if let Some(i) = param_named(t, &params.names) => {
                let next = params.needs(i);
                next.is_some_and(|t| self.keeps(params, t, depth + 1))
            }
            t if mentions(t, &params.names) => false,
            t => {
                let need = self.tried(|s| s.need_type(t));
                need.is_some_and(|t| self.t.parts(t.there()).iter().any(plain))
            }
        }
    }

    pub(crate) fn written_types(&mut self, ta: &'s TSTypeParameterInstantiation<'s>) -> C<Vec<Ty>> {
        ta.params.iter().map(|p| self.result_type(p)).collect()
    }
}

fn plain(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Str | Ty::Lits(_) | Ty::Forms(_) | Ty::Num(_) | Ty::Nums(..) | Ty::Bool | Ty::Is(_)
    )
}
