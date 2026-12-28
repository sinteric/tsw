use oxc_ast::ast::{
    ArrayExpressionElement, Expression, FormalParameter, FormalParameters, PropertyKey,
    TSFunctionType, TSLiteral, TSSignature, TSTupleType, TSType, TSTypeName,
    TSTypeOperatorOperator, TSTypeParameterInstantiation, TSTypeReference,
};
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

use crate::fits::part;
use crate::ir::Expr;
use crate::known::{Known, Value};
use crate::library::PREFIX;
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::awaits::write_async;
use super::collections::kind_named;
use super::flow::Fact;
use super::generic::{GenCx, GenDecl, GenKind};
use super::holes::{Written, has_hole};
use super::infer::Code;
use super::objects::parts_of;
use super::params::{Params, param_named};
use super::records::sole_index;
use super::rest::{Args, element_type};
use super::tuples::value_type;
use super::widen::Origin;
use super::{C, Check, fail, fail_fix};

const MAX_TRIALS: usize = 4;

pub(crate) type Early = Vec<Option<Expr>>;

fn is_object(e: &Expression<'_>) -> bool {
    match e {
        Expression::ParenthesizedExpression(p) => is_object(&p.expression),
        e => matches!(e, Expression::ObjectExpression(_)),
    }
}

fn is_list(e: &Expression<'_>) -> bool {
    matches!(unparen(e), Expression::ArrayExpression(_))
}

fn skip_arg(e: &Expression<'_>) -> bool {
    match e {
        Expression::ParenthesizedExpression(p) => skip_arg(&p.expression),
        Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::NullLiteral(_) => true,
        Expression::ArrayExpression(a) => a.elements.is_empty(),
        _ => false,
    }
}

#[derive(Clone)]
pub(crate) struct Bound {
    ty: Ty,
    near: Option<Fact>,
    literal: Option<Known>,
    exact: Option<Known>,
    weak: bool,
    held: bool,
}

impl Bound {
    fn held(ty: Ty) -> Bound {
        Bound {
            ty,
            near: None,
            literal: None,
            exact: None,
            weak: false,
            held: true,
        }
    }
}

pub(crate) type Binds = Vec<Option<Bound>>;

type Near = Vec<Option<Ty>>;

fn env<'s>(params: &[&'s str], binds: &Binds, near: &[Option<Ty>]) -> Vec<(&'s str, Ty)> {
    let all = params.iter().zip(binds).enumerate();
    all.map(|(i, (p, b))| {
        let held = b.as_ref().filter(|b| b.held).map(|b| b.ty.clone());
        let near = near.get(i).cloned().flatten();
        (*p, held.or(near).unwrap_or(Ty::Open))
    })
    .collect()
}

fn near(placed: &Binds) -> Near {
    let types = placed.iter();
    types.map(|b| b.as_ref().map(|b| b.ty.clone())).collect()
}

#[derive(Clone, Copy)]
pub(crate) struct Pat<'s> {
    pub(crate) ty: Option<&'s TSType<'s>>,
    left_out: bool,
}

impl<'s> Pat<'s> {
    fn of(p: &'s FormalParameter<'s>) -> Pat<'s> {
        Pat {
            ty: p.type_annotation.as_ref().map(|t| &t.type_annotation),
            left_out: p.optional,
        }
    }

    fn typed(ty: Option<&'s TSType<'s>>) -> Pat<'s> {
        Pat {
            ty,
            left_out: false,
        }
    }
}

pub(crate) struct Pats<'s> {
    each: Vec<Pat<'s>>,
    rest: Option<&'s TSType<'s>>,
}

impl<'s> Pats<'s> {
    pub(crate) fn none() -> Pats<'s> {
        Pats {
            each: vec![],
            rest: None,
        }
    }

    pub(crate) fn of(ps: &'s FormalParameters<'s>) -> Pats<'s> {
        let rest = ps.rest.as_ref().and_then(|r| r.type_annotation.as_ref());
        Pats {
            each: ps.items.iter().map(Pat::of).collect(),
            rest: rest.map(|t| &t.type_annotation),
        }
    }

    pub(crate) fn at(&self, i: usize, spread: bool) -> Option<Pat<'s>> {
        self.each.get(i).copied().or_else(|| {
            let whole = self.rest?;
            Some(Pat::typed(if spread {
                Some(whole)
            } else {
                element_type(whole)
            }))
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Gives<'s> {
    Nothing,
    Type(&'s TSType<'s>),
    New(&'s str),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Around<'a> {
    pub(crate) on: Option<&'a Expr>,
    pub(crate) exp: Option<&'a Ty>,
}

pub(crate) struct Takes<'a, 's> {
    pub(crate) keeps: Vec<bool>,
    pub(crate) own: &'a Params<'s>,
    pub(crate) walks: bool,
    pub(crate) name: &'a str,
    pub(crate) pats: Pats<'s>,
    pub(crate) gives: Gives<'s>,
    pub(crate) around: Around<'a>,
}

impl<'s> Takes<'_, 's> {
    pub(crate) fn names(&self) -> &[&'s str] {
        &self.own.names
    }

    fn unbound(&self) -> Binds {
        let around = self.own.around.iter().cloned().map(Bound::held).map(Some);
        let own = std::iter::repeat_n(None, self.own.own());
        own.chain(around).collect()
    }

    fn shows(&self, p: &str) -> bool {
        let called = self.pats.each.iter().filter_map(|p| p.ty);
        let called = called.filter(|t| matches!(t, TSType::TSFunctionType(_)));
        let given = match self.gives {
            Gives::Type(t) => mentions(t, &[p]),
            _ => true,
        };
        given || called.into_iter().any(|t| mentions(t, &[p]))
    }
}

pub(crate) fn mentions(t: &TSType<'_>, params: &[&str]) -> bool {
    match t {
        TSType::TSParenthesizedType(p) => mentions(&p.type_annotation, params),
        TSType::TSArrayType(a) => mentions(&a.element_type, params),
        TSType::TSTupleType(l) => {
            let mut all = l.element_types.iter().filter_map(value_type);
            all.any(|t| mentions(t, params))
        }
        TSType::TSTypeOperatorType(o) => mentions(&o.type_annotation, params),
        TSType::TSIndexedAccessType(x) => {
            mentions(&x.object_type, params) || mentions(&x.index_type, params)
        }
        TSType::TSUnionType(u) => u.types.iter().any(|m| mentions(m, params)),
        TSType::TSFunctionType(f) => {
            f.params.items.iter().any(|p| {
                p.type_annotation
                    .as_ref()
                    .is_some_and(|ta| mentions(&ta.type_annotation, params))
            }) || mentions(&f.return_type.type_annotation, params)
        }
        TSType::TSTypeLiteral(l) => l.members.iter().any(|m| match m {
            TSSignature::TSPropertySignature(p) => {
                let ta = p.type_annotation.as_ref();
                ta.is_some_and(|ta| mentions(&ta.type_annotation, params))
            }
            TSSignature::TSIndexSignature(p) => {
                mentions(&p.type_annotation.type_annotation, params)
            }
            _ => false,
        }),
        TSType::TSTypeReference(r) => {
            let named = match &r.type_name {
                TSTypeName::IdentifierReference(id) => params.contains(&id.name.as_str()),
                _ => false,
            };
            named
                || r.type_arguments
                    .as_ref()
                    .is_some_and(|ta| ta.params.iter().any(|p| mentions(p, params)))
        }
        _ => false,
    }
}

pub(crate) fn bare<'a, 's>(t: &'a TSType<'s>) -> &'a TSType<'s> {
    match t {
        TSType::TSParenthesizedType(p) => bare(&p.type_annotation),
        t => t,
    }
}

pub(crate) fn promised<'s>(t: &'s TSType<'s>) -> Option<&'s TSType<'s>> {
    let TSType::TSTypeReference(r) = t else {
        return None;
    };
    match &r.type_name {
        TSTypeName::IdentifierReference(id) if id.name.as_str() == "Promise" => {
            r.type_arguments.as_ref()?.params.first()
        }
        _ => None,
    }
}

fn gives_void(gives: &TSType<'_>, params: &[&str], binds: &mut Binds) -> bool {
    let place = params.iter().position(|p| is_param(gives, p));
    let free = place.filter(|i| binds[*i].is_none());
    if let Some(i) = free {
        binds[i] = Some(Bound::held(Ty::Void));
    }
    free.is_some()
}

fn is_param(t: &TSType<'_>, p: &str) -> bool {
    match bare(t) {
        TSType::TSTypeReference(r) => {
            matches!(&r.type_name, TSTypeName::IdentifierReference(id) if id.name == p)
        }
        _ => false,
    }
}

fn open<'s>(params: &[&'s str], binds: &Binds, also: fn(&Bound) -> bool) -> Vec<&'s str> {
    let all = params.iter().zip(binds);
    all.filter(|(_, b)| b.as_ref().is_none_or(also))
        .map(|(p, _)| *p)
        .collect()
}

fn bound(binds: Binds) -> Vec<Ty> {
    binds.into_iter().flatten().map(|b| b.ty).collect()
}

pub(crate) fn always_throws<T>(span: Span) -> C<T> {
    fail(
        span,
        "write-types",
        "this function always throws, so what it gives has no type: write it, `(x): T => ...`",
    )
}

impl<'s> Check<'s> {
    fn alone(&mut self, a: &'s Expression<'s>, hint: Option<&Ty>) -> C<Option<Expr>> {
        if !is_object(a) {
            return self.expr(a, hint).map(Some);
        }
        if self.trials == MAX_TRIALS {
            return Ok(None);
        }
        self.trials += 1;
        let got = self.tried(|s| s.expr(a, None));
        self.trials -= 1;
        Ok(got)
    }

    pub(crate) fn type_args(
        &mut self,
        takes: &Takes<'_, 's>,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        span: Span,
    ) -> C<(Vec<Ty>, Early)> {
        let mut early: Early = args.after(0).map(|_| None).collect();
        let mut binds = self.receiver_types(takes, span)?;
        if let Some(ta) = explicit {
            self.written_args(takes, ta, &mut binds)?;
            if takes.walks {
                early[0] = self.walked_arg(takes, args, &binds)?;
            }
            return Ok((bound(binds), early));
        }
        let placed = self.place_types(takes, span);
        let near = near(&placed);
        self.mark_templates(takes, args);
        let (mut arrows, mut skipped) = (vec![], false);
        for (k, (a, spread)) in args.after(0).enumerate() {
            let at = k + usize::from(takes.around.on.is_some());
            let Some(pat) = takes.pats.at(at, spread) else {
                break;
            };
            let left_out = pat.left_out;
            let Some(pat) = pat.ty else {
                continue;
            };
            if !mentions(pat, &open(takes.names(), &binds, |b| !b.held)) {
                continue;
            }
            if let (TSType::TSFunctionType(f), Expression::ArrowFunctionExpression(x)) =
                (bare(pat), unparen(a))
            {
                let asy = promised(&f.return_type.type_annotation).is_some();
                let code = Code::placed(x, asy);
                if asy && !code.asy() {
                    return write_async(x.span, "this place wants an async function");
                }
                arrows.push((k, &**f, code));
                continue;
            }
            if skip_arg(a) {
                skipped = true;
                continue;
            }
            if let Some((i, texts)) = self.listed_texts(takes, pat, a) {
                self.bind_type(takes.names()[i], &mut binds[i], &texts, a.span())?;
                continue;
            }
            let hint = self.pattern_hint(pat, &env(takes.names(), &binds, &near));
            let asked = match hint {
                None => self.placed_literal(takes, pat, a, &near),
                Some(_) => None,
            };
            let asks = asked.is_some();
            if asks && self.asking {
                continue;
            }
            let hint = match self.needed(takes, pat, a, &binds) {
                Some(need) => Some(need),
                None if matches!(unparen(a), Expression::CallExpression(_)) => {
                    hint.or_else(|| self.call_hint(pat, &env(takes.names(), &binds, &near)))
                }
                None => hint.or(asked),
            };
            let inside = asks || self.asking;
            let before = std::mem::replace(&mut self.asking, inside);
            let got = hint.and_then(|t| self.tried(|s| s.expr(a, Some(&t))));
            self.asking = before;
            let got = match got {
                Some(x) => Some(x),
                None => {
                    let hint = self.pattern_hint(pat, &env(takes.names(), &binds, &[]));
                    if hint.is_none() && has_hole(a) {
                        let (params, span) = (takes.names(), a.span());
                        self.unify_written(Written { pat, params, span }, a, &mut binds)?;
                        continue;
                    }
                    self.alone(a, hint.as_ref())?
                }
            };
            let Some(mut got) = got else {
                continue;
            };
            if spread {
                got = self.spread_list(got)?;
            } else if takes.walks && k == 0 {
                got = self.listed(got)?;
            }
            let fact = self.exact(&got.ty.clone().every_case(), &got);
            let fact = if left_out { fact.not_null() } else { fact };
            self.unify(pat, &fact, takes.names(), &mut binds, a.span())?;
            early[k] = Some(got);
        }
        let told = !skipped && arrows.is_empty();
        self.take_placed(takes, &mut binds, (placed, told));
        for (k, f, code) in arrows {
            early[k] = self.arrow_types(takes, (f, code), &mut binds, &near)?;
            if early[k].is_none() {
                early[k] = self.wider_type(takes, (f, code), &mut binds, (args, &mut early));
            }
        }
        Ok((self.all_known(takes, binds, span)?, early))
    }

    fn listed_texts(
        &self,
        takes: &Takes<'_, 's>,
        pat: &'s TSType<'s>,
        a: &'s Expression<'s>,
    ) -> Option<(usize, Fact)> {
        let i = param_named(element_type(pat)?, takes.names())?;
        let Expression::ArrayExpression(list) = unparen(a) else {
            return None;
        };
        let text = |e: &'s ArrayExpressionElement<'s>| match unparen(e.as_expression()?) {
            Expression::StringLiteral(s) => Some(Value::Str(s.value.as_str()?.into())),
            _ => None,
        };
        let all: Option<Vec<Value>> = list.elements.iter().map(text).collect();
        let mut all = all.filter(|_| takes.keeps[i])?;
        all.sort_unstable();
        all.dedup();
        let known = Known::of(all, true);
        let ty = Ty::Str;
        Some((
            i,
            Fact {
                ty,
                known: Some(known),
            },
        ))
    }

    fn needed(
        &mut self,
        takes: &Takes<'_, 's>,
        pat: &'s TSType<'s>,
        a: &'s Expression<'s>,
        binds: &Binds,
    ) -> Option<Ty> {
        let i = param_named(pat, takes.names())?;
        let needs = takes.own.needs(i)?;
        let written = matches!(
            unparen(a),
            Expression::ObjectExpression(_)
                | Expression::ArrayExpression(_)
                | Expression::TemplateLiteral(_)
        );
        if !written || binds[i].is_some() || mentions(needs, &open(takes.names(), binds, |_| false))
        {
            return None;
        }
        let known = binds
            .iter()
            .map(|b| b.as_ref().map_or(Ty::Open, |b| b.ty.clone()));
        let known: Vec<Ty> = known.collect();
        let need = self.tried(|s| s.resolved_with(takes.own, &known, needs))?;
        let alone = self.tried(|s| s.alone(a, None)).flatten();
        match alone {
            Some(x) if self.is_among(&x.ty.clone().every_case(), &need) => None,
            _ => Some(need),
        }
    }

    fn placed_literal(
        &mut self,
        takes: &Takes<'_, 's>,
        pat: &'s TSType<'s>,
        a: &'s Expression<'s>,
        near: &Near,
    ) -> Option<Ty> {
        if !is_object(a) && !is_list(a) {
            return None;
        }
        let near: Option<Vec<Ty>> = near
            .iter()
            .map(|t| t.as_ref().map(|t| t.there().clone()))
            .collect();
        let near = near.filter(|all| !all.iter().any(|t| self.t.open(t)))?;
        if !near.iter().any(|t| self.names_members(t)) {
            return None;
        }
        self.tried(|s| s.resolved_with(takes.own, &near, pat))
    }

    fn names_members(&self, t: &Ty) -> bool {
        match t.there() {
            Ty::Lits(_) | Ty::Nums(..) | Ty::Forms(_) | Ty::Union(..) => true,
            Ty::Struct(st, _) => self.t.structs[*st].cls.is_none(),
            Ty::Array(el, ..) => self.names_members(el),
            _ => false,
        }
    }

    fn walked_arg(
        &mut self,
        takes: &Takes<'_, 's>,
        args: &Args<'s>,
        binds: &Binds,
    ) -> C<Option<Expr>> {
        let first = args.plain.first().filter(|a| !skip_arg(a));
        let first = first.filter(|a| !matches!(unparen(a), Expression::ArrayExpression(_)));
        let (Some(a), Some(pat)) = (first, takes.pats.at(0, false).and_then(|p| p.ty)) else {
            return Ok(None);
        };
        let hint = self.pattern_hint(pat, &env(takes.names(), binds, &[]));
        let got = self.expr(a, hint.as_ref())?;
        self.listed(got).map(Some)
    }

    fn receiver_types(&self, takes: &Takes<'_, 's>, span: Span) -> C<Binds> {
        let mut binds = takes.unbound();
        let (Some(on), Some(pat)) = (takes.around.on, takes.pats.at(0, false)) else {
            return Ok(binds);
        };
        let Some(pat) = pat.ty else {
            return Ok(binds);
        };
        self.unify(pat, &Fact::of(on), takes.names(), &mut binds, span)?;
        for b in binds.iter_mut().flatten() {
            let ty = b.near.take().map_or(b.ty.clone(), |f| f.ty);
            *b = Bound::held(ty);
        }
        if mentions(pat, &open(takes.names(), &binds, |_| false)) {
            return self.no_method(&on.ty, takes.name, span);
        }
        Ok(binds)
    }

    fn written_args(
        &mut self,
        takes: &Takes<'_, 's>,
        ta: &'s TSTypeParameterInstantiation<'s>,
        binds: &mut Binds,
    ) -> C<()> {
        let free = binds.iter().filter(|b| b.is_none()).count();
        let given = self.written_types(ta)?;
        let given = if free == takes.own.own() {
            self.with_defaults(takes.name, takes.own, given, ta.span)?
        } else if given.len() == free {
            given
        } else {
            return fail(
                ta.span,
                "type-argument-count",
                format!(
                    "`{}` takes {free} type argument(s), got {}",
                    takes.name,
                    given.len()
                ),
            );
        };
        for (b, t) in binds.iter_mut().filter(|b| b.is_none()).zip(given) {
            *b = Some(Bound::held(t));
        }
        Ok(())
    }

    fn place_types(&self, takes: &Takes<'_, 's>, span: Span) -> Binds {
        let none = takes.unbound();
        let Some(want) = takes.around.exp else {
            return none;
        };
        let mut placed = none.clone();
        match takes.gives {
            Gives::Nothing => {}
            Gives::Type(t) => {
                let want = Fact::bare(want.clone());
                let done = self.unify(t, &want, takes.names(), &mut placed, span);
                if done.is_err() {
                    return none;
                }
            }
            Gives::New(n) => {
                let made = self.inst_args.get(&want.there().plain());
                if let Some((_, args)) = made.filter(|(g, _)| *g == n) {
                    placed = args.iter().cloned().map(Bound::held).map(Some).collect();
                }
            }
        }
        placed
    }

    fn take_placed(&self, takes: &Takes<'_, 's>, binds: &mut Binds, (placed, told): (Binds, bool)) {
        let itself = match takes.gives {
            Gives::Type(t) if told => param_named(t, takes.names()),
            _ => None,
        };
        for (i, (b, p)) in binds.iter_mut().zip(placed).enumerate() {
            if b.is_some() && takes.keeps[i] {
                continue;
            }
            let Some(p) = p.filter(|p| !self.t.open(&p.ty)) else {
                continue;
            };
            let gives_way = b.as_ref().is_none_or(|b| {
                let whole = *p.ty.there() == Ty::F64 && b.ty.there().int().is_some();
                let only_null = itself == Some(i) && b.ty == *p.ty.there();
                let named = self.among(&p.ty, b.literal.as_ref()).is_some();
                !b.held && !only_null && (whole || named || self.t.assignable(&b.ty, &p.ty))
            });
            if gives_way {
                *b = Some(Bound::held(p.ty));
            }
        }
    }

    fn arrow_types(
        &mut self,
        takes: &Takes<'_, 's>,
        (f, code): (&'s TSFunctionType<'s>, Code<'s>),
        binds: &mut Binds,
        near: &[Option<Ty>],
    ) -> C<Option<Expr>> {
        let unbound = |binds: &Binds| open(takes.names(), binds, |_| false);
        let own = &code.params().items;
        if f.params.rest.is_none() && own.len() > f.params.items.len() {
            return Ok(None);
        }
        for (p, own) in f.params.items.iter().zip(own) {
            if let (Some(pat), Some(ta)) = (&p.type_annotation, &own.type_annotation)
                && mentions(&pat.type_annotation, &unbound(binds))
            {
                let t = Fact::bare(self.resolve(&ta.type_annotation)?);
                self.unify(&pat.type_annotation, &t, takes.names(), binds, own.span)?;
            }
        }
        if let (Some(pat), Some(own)) = (&f.params.rest, &code.params().rest)
            && let (Some(pat), Some(ta)) = (&pat.type_annotation, &own.type_annotation)
        {
            let t = Fact::bare(self.resolve(&ta.type_annotation)?);
            self.unify(&pat.type_annotation, &t, takes.names(), binds, own.span)?;
        }
        let gives = &f.return_type.type_annotation;
        let gives = match promised(gives) {
            Some(t) if code.asy() => t,
            None if !code.asy() => gives,
            _ => return Ok(None),
        };
        if !mentions(gives, &unbound(binds)) {
            return Ok(None);
        }
        let Some(params) = self.arrow_params(takes, f, binds)? else {
            return Ok(None);
        };
        let hint = self.pattern_hint(gives, &env(takes.names(), binds, near));
        let x = self.inferred_value(code, (params, f.params.rest.is_some()), hint)?;
        let ret = self.gives_of(&x);
        if ret == Ty::Never {
            return always_throws(code.span());
        }
        if ret != Ty::Void || !gives_void(gives, takes.names(), binds) {
            self.unify(gives, &Fact::bare(ret), takes.names(), binds, code.span())?;
        }
        Ok(Some(x))
    }

    fn arrow_params(
        &mut self,
        takes: &Takes<'_, 's>,
        f: &'s TSFunctionType<'s>,
        binds: &Binds,
    ) -> C<Option<Vec<Ty>>> {
        let left = open(takes.names(), binds, |_| false);
        let named = f.params.items.iter().map(|p| p.type_annotation.as_ref());
        let rest = f.params.rest.iter().map(|r| r.type_annotation.as_ref());
        let pats = named.chain(rest);
        let pats: Option<Vec<_>> = pats.collect();
        let Some(pats) = pats.filter(|ps| ps.iter().all(|p| !mentions(&p.type_annotation, &left)))
        else {
            return Ok(None);
        };
        let known = takes.names().iter().zip(binds);
        let known = known.filter_map(|(p, b)| Some((*p, b.as_ref()?.ty.clone())));
        let inside = GenCx {
            subst: known.collect(),
            ..self.gcx.clone()
        };
        let params = self.in_gen(inside, |s| {
            pats.iter().map(|p| s.resolve(&p.type_annotation)).collect()
        })?;
        Ok(Some(params))
    }

    fn gives_of(&self, arrow: &Expr) -> Ty {
        let Ty::Fn(k) = arrow.ty else {
            unreachable!("an arrow is a function")
        };
        self.t.fns[k].ret.clone()
    }

    fn wider_type(
        &mut self,
        takes: &Takes<'_, 's>,
        (f, code): (&'s TSFunctionType<'s>, Code<'s>),
        binds: &mut Binds,
        (args, early): (&Args<'s>, &mut Early),
    ) -> Option<Expr> {
        let gives = &f.return_type.type_annotation;
        let p = takes.names().iter().position(|p| is_param(gives, p))?;
        let have = binds[p].as_ref().filter(|b| !b.held)?.ty.clone();
        have.there().int()?;
        if code.asy() || code.params().items.len() > f.params.items.len() {
            return None;
        }
        let params = self.tried(|s| s.arrow_params(takes, f, binds))??;
        let x = self.tried(|s| s.inferred_value(code, (params, f.params.rest.is_some()), None))?;
        let ret = self.gives_of(&x);
        let first = usize::from(takes.around.on.is_some());
        for (i, (a, spread)) in args.after(0).enumerate() {
            let pat = takes.pats.at(i + first, spread).and_then(|p| p.ty);
            let starts = pat.is_some_and(|t| is_param(t, takes.names()[p]));
            if starts && self.widen(&Origin::of(a), &have, &ret) {
                binds[p] = Some(Bound::held(ret.clone()));
                early[i] = None;
            }
        }
        Some(x)
    }

    fn all_known(&mut self, takes: &Takes<'_, 's>, binds: Binds, span: Span) -> C<Vec<Ty>> {
        let free = open(takes.names(), &binds, |b| !b.held);
        let mut out = vec![];
        for (i, (p, b)) in takes.names().iter().zip(binds).enumerate() {
            match b {
                Some(b) if !b.held && takes.keeps[i] => {
                    out.push(self.known_type(&b.ty, b.exact.as_ref()));
                }
                Some(Bound { near: Some(f), .. }) if takes.shows(p) => {
                    return self.too_near(takes, &out, &f, span);
                }
                Some(b) => out.push(b.ty),
                None => {
                    if let Some(t) = self.untold(takes, i, &out)? {
                        out.push(t);
                        continue;
                    }
                    return fail(
                        span,
                        "write-type-arguments",
                        format!(
                            "cannot tell `{p}` from the arguments of `{n}`: write the type arguments, `{n}<{}>(...)`",
                            free.join(", "),
                            n = takes.name,
                        ),
                    );
                }
            }
        }
        Ok(out)
    }

    fn untold(&mut self, takes: &Takes<'_, 's>, i: usize, before: &[Ty]) -> C<Option<Ty>> {
        if let Some(t) = takes.own.otherwise(i) {
            return self.resolved_with(takes.own, before, t).map(Some);
        }
        let left = &takes.names()[before.len()..takes.own.own()];
        let needs = takes.own.needs(i).filter(|t| !mentions(t, left));
        let Some(needs) = needs else { return Ok(None) };
        let t = self.resolved_with(takes.own, before, needs)?;
        Ok(Some(t).filter(|t| *t != Ty::Unknown))
    }

    fn too_near<T>(&self, takes: &Takes<'_, 's>, before: &[Ty], f: &Fact, span: Span) -> C<T> {
        let at = span.start + takes.name.len() as u32;
        let written = self.text(Span::new(span.start, at)) == takes.name;
        let wide = f.ty.clone().value();
        let fix = (written && before.is_empty() && takes.own.own() == 1)
            .then(|| (Span::new(at, at), format!("<{}>", self.name(&wide))));
        let holds = match &f.known {
            Some(k) => k.shown(" or "),
            None => self.name(&f.ty),
        };
        fail_fix(
            span,
            "write-type-arguments",
            format!(
                "the value here is known to be {holds}, and `{}` would be made for only that: write the type arguments, `{}<{}>(...)`",
                takes.name,
                takes.name,
                self.name(&wide)
            ),
            fix,
        )
    }

    pub(crate) fn unify(
        &self,
        pat: &'s TSType<'s>,
        got: &Fact,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        match pat {
            TSType::TSParenthesizedType(p) => {
                self.unify(&p.type_annotation, got, params, binds, span)
            }
            TSType::TSArrayType(a) => match &got.ty {
                Ty::Array(..) => {
                    let el = Fact::element(&got.ty);
                    self.unify(&a.element_type, &el, params, binds, span)
                }
                _ => Ok(()),
            },
            TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Readonly => {
                self.unify(&o.type_annotation, got, params, binds, span)
            }
            TSType::TSUnionType(u) => {
                let rest: Vec<&'s TSType<'s>> = u
                    .types
                    .iter()
                    .filter(|m| !matches!(m, TSType::TSNullKeyword(_)))
                    .collect();
                match (rest.as_slice(), &got.ty) {
                    (_, Ty::NullLit) => Ok(()),
                    ([one], _) => self.unify(one, &got.clone().not_null(), params, binds, span),
                    _ => self.unify_kinds(&rest, got.ty.there(), params, binds, span),
                }
            }
            TSType::TSTypeReference(r) => self.unify_ref(r, got, params, binds, span),
            TSType::TSTupleType(l) => self.unify_tuple(l, &got.ty, params, binds, span),
            TSType::TSTypeLiteral(l) if let Some(one) = sole_index(&l.members) => {
                match self.t.record(got.ty.there()) {
                    Some(own) => {
                        let value = Fact::bare(own.args[1].clone());
                        self.unify(
                            &one.type_annotation.type_annotation,
                            &value,
                            params,
                            binds,
                            span,
                        )
                    }
                    None => Ok(()),
                }
            }
            TSType::TSTypeLiteral(l) => self.unify_fields(&l.members, &got.ty, params, binds, span),
            TSType::TSFunctionType(f) => self.unify_fn(f, &got.ty, params, binds, span),
            _ => Ok(()),
        }
    }

    fn unify_tuple(
        &self,
        l: &'s TSTupleType<'s>,
        got: &Ty,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let Some((st, ro)) = self.t.tuple(got) else {
            return Ok(());
        };
        for (i, (el, (_, ty))) in l.element_types.iter().zip(self.t.fields(st)).enumerate() {
            if let Some(pat) = value_type(el) {
                let own = Fact {
                    ty: part(ty, ro),
                    known: self.t.field_known(st, i).cloned(),
                };
                self.unify(pat, &own, params, binds, span)?;
            }
        }
        Ok(())
    }

    fn unify_fn(
        &self,
        f: &'s TSFunctionType<'s>,
        got: &Ty,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let Ty::Fn(k) = got else {
            return Ok(());
        };
        let sig = Rc::clone(&self.t.fns[*k]);
        for (p, t) in f.params.items.iter().zip(sig.fixed()) {
            if let Some(ta) = &p.type_annotation {
                let t = Fact::bare(t.clone());
                self.unify(&ta.type_annotation, &t, params, binds, span)?;
            }
        }
        if let (Some(r), true) = (&f.params.rest, sig.rest)
            && let (Some(ta), Some(t)) = (&r.type_annotation, sig.params.last())
        {
            let t = Fact::bare(t.clone());
            self.unify(&ta.type_annotation, &t, params, binds, span)?;
        }
        let gives = &f.return_type.type_annotation;
        let gives = promised(gives).filter(|_| sig.asy).unwrap_or(gives);
        if sig.ret == Ty::Void {
            gives_void(gives, params, binds);
            return Ok(());
        }
        self.unify(gives, &Fact::bare(sig.ret.clone()), params, binds, span)
    }

    fn unify_ref(
        &self,
        r: &'s TSTypeReference<'s>,
        got: &Fact,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return Ok(());
        };
        let n = id.name.as_str();
        match &r.type_arguments {
            Some(ta) if n == "Readonly" && ta.params.len() == 1 => {
                self.unify(&ta.params[0], got, params, binds, span)
            }
            Some(ta) if n == "ReadonlyArray" && ta.params.len() == 1 => match &got.ty {
                Ty::Array(..) => {
                    let el = Fact::element(&got.ty);
                    self.unify(&ta.params[0], &el, params, binds, span)
                }
                _ => Ok(()),
            },
            None => match params.iter().position(|p| *p == n) {
                Some(k) => self.bind_type(params[k], &mut binds[k], got, span),
                None => Ok(()),
            },
            Some(ta) if self.plain_alias(n).is_some() => {
                let Some((body, aps)) = self.plain_alias(n) else {
                    unreachable!()
                };
                let mut inner: Vec<Option<Bound>> = vec![None; aps.names.len()];
                self.unify(body, got, &aps.names, &mut inner, span)?;
                self.unify_args(&ta.params, inner, params, binds, span)
            }
            Some(ta) if n == "Partial" && ta.params.len() == 1 && self.free_name(n) => {
                self.unify_weak(&ta.params[0], got, params, binds, span)
            }
            Some(ta) if n == "Record" && self.free_name(n) => {
                let own = self.t.record(got.ty.there());
                if own.is_none() {
                    return self.unify_entries(&ta.params, &got.ty, params, binds, span);
                }
                for (p, a) in ta.params.iter().zip(own.iter().flat_map(|own| &own.args)) {
                    self.unify(p, &Fact::bare(a.clone()), params, binds, span)?;
                }
                Ok(())
            }
            Some(ta) if self.library_type(n).is_some() || kind_named(n).is_some() => {
                let family =
                    |k: &'s str| k.trim_start_matches(PREFIX).trim_start_matches("Readonly");
                let own = self
                    .t
                    .own(got.ty.there())
                    .or_else(|| self.t.record(got.ty.there()))
                    .filter(|own| own.family() == family(n));
                for (p, a) in ta.params.iter().zip(own.iter().flat_map(|own| &own.args)) {
                    self.unify(p, &Fact::bare(a.clone()), params, binds, span)?;
                }
                Ok(())
            }
            Some(ta) => {
                let whole = got.ty.plain().value();
                let made = |t: &Ty| self.inst_args.get(t).filter(|(g, _)| *g == n);
                let within = |st: usize| {
                    let mut unions = self.t.unions_with(st).into_iter();
                    unions.find_map(|u| made(&Ty::Union(u, Ro::Mut)))
                };
                let found = made(&whole).or_else(|| match whole {
                    Ty::Struct(st, _) => within(st),
                    _ => None,
                });
                if let Some((_, gargs)) = found {
                    for (p, a) in ta.params.iter().zip(gargs) {
                        self.unify(p, &Fact::bare(a.clone()), params, binds, span)?;
                    }
                    return Ok(());
                }
                let Some(GenDecl { params: aps, kind }) = self.gtypes.get(n) else {
                    return Ok(());
                };
                let aps = &aps.names;
                let mut inner: Vec<Option<Bound>> = vec![None; aps.len()];
                match kind {
                    GenKind::Iface(d) => {
                        self.unify_fields(&d.body.body, &got.ty, aps, &mut inner, span)?;
                    }
                    GenKind::Alias(TSType::TSTypeLiteral(l)) => {
                        self.unify_fields(&l.members, &got.ty, aps, &mut inner, span)?;
                    }
                    GenKind::Alias(TSType::TSUnionType(u)) => {
                        let kinds: Vec<&'s TSType<'s>> = u.types.iter().collect();
                        self.unify_kinds(&kinds, &got.ty, aps, &mut inner, span)?;
                    }
                    _ => return Ok(()),
                }
                self.unify_args(&ta.params, inner, params, binds, span)
            }
        }
    }

    fn unify_weak(
        &self,
        pat: &'s TSType<'s>,
        got: &Fact,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let Some(k) = param_named(pat, params) else {
            return self.unify(pat, got, params, binds, span);
        };
        if binds[k].is_some() {
            return Ok(());
        }
        self.unify(pat, got, params, binds, span)?;
        if let Some(b) = &mut binds[k] {
            b.weak = true;
        }
        Ok(())
    }

    fn unify_entries(
        &self,
        pats: &'s [TSType<'s>],
        got: &Ty,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let (Ty::Struct(st, _), [key, value]) = (got.there(), pats) else {
            return Ok(());
        };
        let fields = self.t.fields(*st);
        let names = fields.iter().map(|(n, _)| Value::Str(n.as_str().into()));
        let names = Fact {
            ty: Ty::Str,
            known: Some(Known::of(names.collect(), true)),
        };
        if !fields.is_empty() {
            self.unify_weak(key, &names, params, binds, span)?;
        }
        for (_, t) in fields {
            self.unify(value, &Fact::bare(t.clone()), params, binds, span)?;
        }
        Ok(())
    }

    pub(crate) fn unify_args(
        &self,
        pats: &'s [TSType<'s>],
        inner: Vec<Option<Bound>>,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        for (p, a) in pats.iter().zip(inner) {
            if let Some(a) = a {
                let a = a.near.unwrap_or(Fact::bare(a.ty));
                self.unify(p, &a, params, binds, span)?;
            }
        }
        Ok(())
    }

    fn unify_kinds(
        &self,
        kinds: &[&'s TSType<'s>],
        got: &Ty,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        for kind in kinds {
            let TSType::TSTypeLiteral(l) = kind else {
                continue;
            };
            for st in self.t.members(got) {
                if self.of_kind(&l.members, st) {
                    let one = Ty::Struct(st, Ro::Mut);
                    self.unify_fields(&l.members, &one, params, binds, span)?;
                }
            }
        }
        Ok(())
    }

    fn of_kind(&self, members: &[TSSignature<'s>], st: usize) -> bool {
        let kind = members.iter().find_map(|m| {
            let TSSignature::TSPropertySignature(p) = m else {
                return None;
            };
            let TSType::TSLiteralType(l) = &p.type_annotation.as_ref()?.type_annotation else {
                return None;
            };
            let value = match &l.literal {
                TSLiteral::StringLiteral(s) => Value::Str(s.value.as_str()?.into()),
                TSLiteral::BooleanLiteral(b) => Value::Bool(b.value),
                _ => return None,
            };
            let PropertyKey::StaticIdentifier(k) = &p.key else {
                return None;
            };
            let own = self.t.type_of_field(st, k.name.as_str())?;
            Some(self.t.only_value(own)? == value)
        });
        kind == Some(true)
    }

    fn unify_fields(
        &self,
        members: &'s [TSSignature<'s>],
        got: &Ty,
        params: &[&'s str],
        binds: &mut Binds,
        span: Span,
    ) -> C<()> {
        let Ty::Struct(st, _) = got else {
            return Ok(());
        };
        for m in members {
            if let TSSignature::TSPropertySignature(p) = m
                && let PropertyKey::StaticIdentifier(k) = &p.key
                && let Some(ta) = &p.type_annotation
                && let Some(i) = self.t.field_named(*st, k.name.as_str())
            {
                let field = Fact::bare(self.t.field(*st, i).1.clone());
                self.unify(&ta.type_annotation, &field, params, binds, span)?;
            }
        }
        Ok(())
    }

    pub(crate) fn plain_alias(&self, n: &str) -> Option<(&'s TSType<'s>, Params<'s>)> {
        let GenDecl { params, kind } = self.gtypes.get(n)?;
        match kind {
            GenKind::Alias(t) if !self.all_objects(&parts_of(t).0) => Some((*t, params.clone())),
            _ => None,
        }
    }

    fn among<'t>(&self, names: &'t Ty, literal: Option<&Known>) -> Option<&'t Ty> {
        let one = |v: &Value| match (names.there(), v) {
            (Ty::Lits(set), Value::Str(s)) => self.t.lit_index(*set, s).is_some(),
            (Ty::Is(is), Value::Bool(b)) => is == b,
            (Ty::Nums(_, all), v @ Value::Num(_)) => all.contains(v),
            (Ty::Forms(all), v) => v.form().is_some_and(|f| all.takes(&f)),
            _ => false,
        };
        literal?.vals.iter().all(one).then_some(names)
    }

    fn bind_type(&self, p: &str, slot: &mut Option<Bound>, got: &Fact, span: Span) -> C<()> {
        let got = &match got.ty.clone().held_to(got.known.as_ref()) {
            ty if ty == got.ty => got.clone(),
            ty => Fact { ty, known: None },
        };
        let ty = match &got.ty {
            Ty::NullLit => return Ok(()),
            t if self.holds_nothing(t) => {
                return fail(
                    span,
                    "void-is-not-a-value",
                    format!("the argument for `{p}` is void: pass a value"),
                );
            }
            t => t.clone().every_case(),
        };
        let only = got.known.is_some() && !got.is_new();
        let near = (only || got.ty != ty).then(|| got.clone());
        if slot.as_ref().is_some_and(|b| b.held) {
            return Ok(());
        }
        let flag = *ty.there() == Ty::Bool;
        let exact = got.known.clone().filter(|k| !k.is_empty());
        let literal = got.known.clone();
        let literal = literal.filter(|k| (k.fresh || flag) && !k.is_empty());
        let Some(b) = slot.take().filter(|b| !b.weak) else {
            *slot = Some(Bound {
                ty,
                near,
                literal,
                exact,
                weak: false,
                held: false,
            });
            return Ok(());
        };
        let named = self.among(&ty, b.literal.as_ref());
        let named = named.or_else(|| self.among(&b.ty, literal.as_ref()));
        if let Some(named) = named {
            let ty = named.clone().or(b.ty.nil()).or(ty.nil());
            *slot = Some(Bound {
                ty,
                near: None,
                literal: None,
                exact: None,
                weak: false,
                held: false,
            });
            return Ok(());
        }
        let near = b
            .near
            .and_then(|b| near.map(|n| self.both(b, &n)))
            .filter(|f| f.known.is_some() || f.ty != b.ty);
        let ty = if self.t.assignable(&ty, &b.ty) {
            b.ty
        } else if self.t.assignable(&b.ty, &ty) {
            ty
        } else {
            return fail(
                span,
                "write-type-arguments",
                format!(
                    "`{p}` is {} from one argument and {} from another: write the type arguments",
                    self.name(&b.ty),
                    self.name(&ty)
                ),
            );
        };
        *slot = Some(Bound {
            literal: b.literal.zip(literal).map(|(a, b)| a.or(&b)),
            exact: b.exact.zip(exact).map(|(a, b)| a.or(&b)),
            weak: false,
            ty,
            near,
            held: false,
        });
        Ok(())
    }
}
