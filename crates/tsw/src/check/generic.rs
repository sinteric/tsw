use oxc_ast::ast::{
    Class, ClassElement, Expression, FormalParameter, FormalParameters, MethodDefinitionKind,
    PropertyKey, TSInterfaceDeclaration, TSSignature, TSType, TSTypeName, TSTypeOperatorOperator,
    TSTypeParameterDeclaration, TSTypeParameterInstantiation, TSTypeReference,
};
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

use crate::CompileError;
use crate::ir::{Expr, Target};
use crate::types::{ClassDef, Num, ResDef, Ro, Ty};

use super::equal::MISSING;
use super::flow::Fact;
use super::infer::Code;
use super::objects::{Body, parts_of};
use super::rest::{Args, element_type};
use super::undo::Made;
use super::{C, Check, Fail, fail, fail_fix};

pub(crate) const MAX_DEPTH: usize = 64;
const MAX_TRIALS: usize = 4;

pub(crate) type Early = Vec<Option<Expr>>;

#[derive(Clone, Default)]
pub(crate) struct GenCx<'s> {
    pub(crate) subst: Vec<(&'s str, Ty)>,
    pub(crate) label: Option<String>,
    pub(crate) depth: usize,
}

impl GenCx<'_> {
    pub(crate) fn get(&self, n: &str) -> Option<&Ty> {
        self.subst.iter().find(|(p, _)| *p == n).map(|(_, t)| t)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum GenKind<'s> {
    Alias(&'s TSType<'s>),
    Iface(&'s TSInterfaceDeclaration<'s>),
    Class(&'s Class<'s>),
    Res(&'s Class<'s>),
}

#[derive(Clone)]
pub(crate) struct GenDecl<'s> {
    pub(crate) params: Vec<&'s str>,
    pub(crate) kind: GenKind<'s>,
}

pub(crate) struct Pending<'s> {
    class: usize,
    c: &'s Class<'s>,
    gcx: GenCx<'s>,
}

#[derive(Clone)]
pub(crate) struct GenFn<'s> {
    pub(crate) code: Code<'s>,
    pub(crate) params: Vec<&'s str>,
    pub(crate) host: bool,
}

fn is_object(e: &Expression<'_>) -> bool {
    match e {
        Expression::ParenthesizedExpression(p) => is_object(&p.expression),
        e => matches!(e, Expression::ObjectExpression(_)),
    }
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
struct Bound {
    ty: Ty,
    near: Option<Fact>,
}

#[derive(Clone, Copy)]
struct Pat<'s> {
    ty: Option<&'s TSType<'s>>,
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

struct Pats<'s> {
    each: Vec<Pat<'s>>,
    rest: Option<&'s TSType<'s>>,
}

impl<'s> Pats<'s> {
    fn none() -> Pats<'s> {
        Pats {
            each: vec![],
            rest: None,
        }
    }

    fn of(ps: &'s FormalParameters<'s>) -> Pats<'s> {
        let rest = ps.rest.as_ref().and_then(|r| r.type_annotation.as_ref());
        Pats {
            each: ps.items.iter().map(Pat::of).collect(),
            rest: rest.map(|t| &t.type_annotation),
        }
    }

    fn at(&self, i: usize, spread: bool) -> Option<Pat<'s>> {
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

pub(crate) struct Takes<'a, 's> {
    name: &'a str,
    params: &'a [&'s str],
    pats: Pats<'s>,
    gives: Option<&'s TSType<'s>>,
}

impl Takes<'_, '_> {
    fn shows(&self, p: &str) -> bool {
        let called = self.pats.each.iter().filter_map(|p| p.ty);
        let called = called.filter(|t| matches!(t, TSType::TSFunctionType(_)));
        self.gives.is_none_or(|t| mentions(t, &[p]))
            || called.into_iter().any(|t| mentions(t, &[p]))
    }
}

fn mentions(t: &TSType<'_>, params: &[&str]) -> bool {
    match t {
        TSType::TSParenthesizedType(p) => mentions(&p.type_annotation, params),
        TSType::TSArrayType(a) => mentions(&a.element_type, params),
        TSType::TSTypeOperatorType(o) => mentions(&o.type_annotation, params),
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

impl<'s> Check<'s> {
    pub(crate) fn type_params(
        &self,
        tp: Option<&'s TSTypeParameterDeclaration<'s>>,
    ) -> C<Vec<&'s str>> {
        let mut out: Vec<&'s str> = vec![];
        let Some(tp) = tp else {
            return Ok(out);
        };
        for p in &tp.params {
            let n = p.name.name.as_str();
            if p.constraint.is_some() {
                return fail(
                    p.span,
                    "no-type-constraints",
                    format!(
                        "type parameter constraints (`{n} extends ...`) are not supported: write `<{n}>`; each use is checked with its own type"
                    ),
                );
            }
            if p.default.is_some() {
                return fail(
                    p.span,
                    "no-default-type-arguments",
                    format!(
                        "default type arguments (`{n} = ...`) are not supported: write `<{n}>` and give the type at each use"
                    ),
                );
            }
            if p.r#in || p.out || p.r#const {
                return fail(
                    p.span,
                    "plain-parameters",
                    format!("write the type parameter as plain `{n}`"),
                );
            }
            if out.contains(&n) {
                return fail(
                    p.span,
                    "one-definition",
                    format!("duplicate type parameter `{n}`"),
                );
            }
            out.push(n);
        }
        Ok(out)
    }

    pub(crate) fn in_gen<T>(&mut self, g: GenCx<'s>, f: impl FnOnce(&mut Self) -> C<T>) -> C<T> {
        let saved = std::mem::replace(&mut self.gcx, g);
        let r = f(self);
        let r = self.told(r).ok_or(Fail::Told);
        self.gcx = saved;
        r
    }

    pub(crate) fn labelled(&self, mut e: CompileError) -> CompileError {
        if let Some(l) = &self.gcx.label
            && e.rule != Some("generic-depth")
        {
            e.msg = format!("in {l}: {}", e.msg);
            if e.rule == Some("type-mismatch") {
                e.rule = Some("checked-per-use");
            }
        }
        e
    }

    fn host_inst_name(&self, n: &str, args: &[Ty]) -> String {
        let a: Vec<String> = args.iter().map(|t| self.t.host_name(t)).collect();
        format!("{n}<{}>", a.join(", "))
    }

    pub(crate) fn inst_name(&self, n: &str, args: &[Ty]) -> String {
        let a: Vec<String> = args.iter().map(|t| self.name(t)).collect();
        format!("{n}<{}>", a.join(", "))
    }

    fn child_gen(
        &self,
        n: &str,
        iname: &str,
        params: &[&'s str],
        args: &[Ty],
        how: &str,
        span: Span,
    ) -> C<GenCx<'s>> {
        if let Some(t) = args.iter().find(|t| matches!(t, Ty::Void | Ty::NullLit)) {
            return fail(
                span,
                "void-is-not-a-value",
                format!("{} is not a type argument", self.name(t)),
            );
        }
        let depth = self.gcx.depth + 1;
        if depth > MAX_DEPTH {
            return fail(
                span,
                "generic-depth",
                format!(
                    "`{n}` uses itself with a type argument that grows each time, more than {MAX_DEPTH} levels deep: a generic can use itself only with type arguments that do not grow"
                ),
            );
        }
        let here = format!("`{iname}` {how} at {}", self.at(span));
        let label = match &self.gcx.label {
            Some(outer) => format!("{here}, from {outer}"),
            None => here,
        };
        Ok(GenCx {
            subst: params.iter().copied().zip(args.iter().cloned()).collect(),
            label: Some(label),
            depth,
        })
    }

    pub(crate) fn inst_type(&mut self, n: &'s str, args: Vec<Ty>, span: Span) -> C<Ty> {
        let (params, kind) = {
            let d = &self.gtypes[n];
            (d.params.clone(), d.kind)
        };
        if args.len() != params.len() {
            return fail(
                span,
                "type-argument-count",
                format!(
                    "`{n}` takes {} type argument(s), got {}",
                    params.len(),
                    args.len()
                ),
            );
        }
        let key = (n, args);
        if let Some(t) = self.ty_insts.get(&key) {
            return Ok(t.clone());
        }
        let iname = self.inst_name(n, &key.1);
        let g = self.child_gen(n, &iname, &params, &key.1, "used", span)?;
        if matches!(kind, GenKind::Res(_)) {
            self.never_missing(&iname, &key.1, span)?;
        }
        let made = match kind {
            GenKind::Iface(_) => Ty::Struct(self.new_struct(&iname, None), Ro::Mut),
            GenKind::Alias(t) => match self.in_gen(g.clone(), |s| Ok(s.object_type(&iname, t)))? {
                Some(made) => made,
                None => {
                    let r = self.in_gen(g, |s| s.resolve(t))?;
                    self.note_type(key, &r);
                    return Ok(r);
                }
            },
            GenKind::Class(c) => return self.inst_class(c, &iname, key, g),
            GenKind::Res(_) => {
                let host_name = self.host_inst_name(n, &key.1);
                Ty::Res(self.new_resource(&iname, host_name))
            }
        };
        self.note_type(key, &made);
        self.in_gen(g, |s| s.fill_type(&iname, &made, kind))?;
        Ok(made)
    }

    fn never_missing(&self, iname: &str, args: &[Ty], span: Span) -> C<()> {
        if !args.iter().any(|t| self.t.names_missing(t)) {
            return Ok(());
        }
        fail(
            span,
            MISSING,
            format!(
                "`{iname}` belongs to the host, which knows only `null`: make the value one that may be `null` first, `x ?? null`"
            ),
        )
    }

    fn note_type(&mut self, key: (&'s str, Vec<Ty>), made: &Ty) {
        self.made.push(Made::Type(key.clone(), made.clone()));
        self.ty_insts.insert(key.clone(), made.clone());
        if matches!(made, Ty::Struct(..) | Ty::Union(..) | Ty::Res(_)) {
            self.inst_args.entry(made.clone()).or_insert(key);
        }
    }

    pub(crate) fn new_resource(&mut self, name: &str, host_name: String) -> usize {
        self.t.resources.push(ResDef {
            name: name.to_owned(),
            host_name,
            methods: vec![],
            drop: 0,
        });
        self.t.resources.len() - 1
    }

    pub(crate) fn new_class(&mut self, name: &str) -> usize {
        let ci = self.t.classes.len();
        let st = self.new_struct(name, Some(ci));
        self.t.classes.push(Rc::new(ClassDef {
            base: None,
            init: None,
            st,
            methods: vec![],
            ctor: 0,
            ctor_params: vec![],
            readonly: vec![],
            private: vec![],
            owner: vec![],
        }));
        st
    }

    fn fill_type(&mut self, name: &str, made: &Ty, kind: GenKind<'s>) -> C<()> {
        match (made, kind) {
            (_, GenKind::Alias(t)) => self.fill_object(name, made, t),
            (Ty::Struct(i, _), GenKind::Iface(d)) => self.fill_struct(*i, Body::Iface(d)),
            (Ty::Res(i), GenKind::Res(c)) => self.res_methods(*i, c),
            _ => unreachable!("inst_type makes the type its kind names"),
        }
    }

    fn inst_class(
        &mut self,
        c: &'s Class<'s>,
        iname: &str,
        key: (&'s str, Vec<Ty>),
        gcx: GenCx<'s>,
    ) -> C<Ty> {
        let class = self.t.classes.len();
        let made = Ty::Struct(self.new_class(iname), Ro::Mut);
        self.note_type(key, &made);
        self.in_gen(gcx.clone(), |s| s.class_fields(class, c))?;
        if self.ready {
            self.in_gen(gcx, |s| s.class_members(class, c))?;
        } else {
            self.pending.push(Pending { class, c, gcx });
        }
        Ok(made)
    }

    pub(crate) fn inst_fn(&mut self, n: &'s str, args: Vec<Ty>, span: Span) -> C<Target> {
        let key = (n, args);
        if let Some(t) = self.fn_insts.get(&key) {
            return Ok(*t);
        }
        let GenFn { code, params, host } = self.gfns[n].clone();
        let iname = self.inst_name(n, &key.1);
        let host_name = self.host_inst_name(n, &key.1);
        let g = self.child_gen(n, &iname, &params, &key.1, "called", span)?;
        let t = self.in_gen(g, |s| {
            if let (true, Code::Fn(f)) = (host, code) {
                s.never_missing(&iname, &key.1, span)?;
                return Ok(Target::Host(s.host_decl(f, &host_name)?));
            }
            let (sig, open) = s.fn_sig(code)?;
            Ok(Target::Func(s.push_fn(code, &iname, sig, open, None)))
        })?;
        self.made.push(Made::Fn(key.clone()));
        self.fn_insts.insert(key, t);
        Ok(t)
    }

    fn alone(&mut self, a: &'s Expression<'s>) -> C<Option<Expr>> {
        if !is_object(a) {
            return self.expr(a, None).map(Some);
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
        let Takes {
            name: n, params, ..
        } = *takes;
        let mut early: Early = args.after(0).map(|_| None).collect();
        if let Some(ta) = explicit {
            if ta.params.len() != params.len() {
                return fail(
                    ta.span,
                    "type-argument-count",
                    format!(
                        "`{n}` takes {} type argument(s), got {}",
                        params.len(),
                        ta.params.len()
                    ),
                );
            }
            let mut out = vec![];
            for p in &ta.params {
                out.push(self.resolve(p)?);
            }
            return Ok((out, early));
        }
        let mut binds: Vec<Option<Bound>> = vec![None; params.len()];
        for (k, (a, spread)) in args.after(0).enumerate() {
            let Some(pat) = takes.pats.at(k, spread) else {
                break;
            };
            let left_out = pat.left_out;
            let Some(pat) = pat.ty else {
                continue;
            };
            if !mentions(pat, params) || skip_arg(a) {
                continue;
            }
            let Some(got) = self.alone(a)? else {
                continue;
            };
            let fact = self.exact(&got.ty.clone().value(), &got);
            let fact = if left_out { fact.not_null() } else { fact };
            self.unify(pat, &fact, params, &mut binds, a.span())?;
            early[k] = Some(got);
        }
        let mut out = vec![];
        for (p, b) in params.iter().zip(binds) {
            match b {
                Some(Bound { near: Some(f), .. }) if takes.shows(p) => {
                    return self.too_near(takes, &out, &f, span);
                }
                Some(b) => out.push(b.ty),
                None => {
                    let ps: Vec<&str> = params.to_vec();
                    return fail(
                        span,
                        "write-type-arguments",
                        format!(
                            "cannot tell `{p}` from the arguments of `{n}`: write the type arguments, `{n}<{}>(...)`",
                            ps.join(", ")
                        ),
                    );
                }
            }
        }
        Ok((out, early))
    }

    fn too_near<T>(&self, takes: &Takes<'_, 's>, before: &[Ty], f: &Fact, span: Span) -> C<T> {
        let at = span.start + takes.name.len() as u32;
        let written = self.text(Span::new(span.start, at)) == takes.name;
        let wide = f.ty.clone().value();
        let fix = (written && before.is_empty() && takes.params.len() == 1)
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

    fn unify(
        &self,
        pat: &'s TSType<'s>,
        got: &Fact,
        params: &[&'s str],
        binds: &mut [Option<Bound>],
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
                    _ => Ok(()),
                }
            }
            TSType::TSTypeReference(r) => self.unify_ref(r, got, params, binds, span),
            TSType::TSTypeLiteral(l) => self.unify_fields(&l.members, &got.ty, params, binds, span),
            _ => Ok(()),
        }
    }

    fn unify_ref(
        &self,
        r: &'s TSTypeReference<'s>,
        got: &Fact,
        params: &[&'s str],
        binds: &mut [Option<Bound>],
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
                let mut inner: Vec<Option<Bound>> = vec![None; aps.len()];
                self.unify(body, got, &aps, &mut inner, span)?;
                self.unify_args(&ta.params, inner, params, binds, span)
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
                let members = match kind {
                    GenKind::Iface(d) => &d.body.body,
                    GenKind::Alias(TSType::TSTypeLiteral(l)) => &l.members,
                    _ => return Ok(()),
                };
                let mut inner: Vec<Option<Bound>> = vec![None; aps.len()];
                self.unify_fields(members, &got.ty, aps, &mut inner, span)?;
                self.unify_args(&ta.params, inner, params, binds, span)
            }
        }
    }

    fn unify_args(
        &self,
        pats: &'s [TSType<'s>],
        inner: Vec<Option<Bound>>,
        params: &[&'s str],
        binds: &mut [Option<Bound>],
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

    fn unify_fields(
        &self,
        members: &'s [TSSignature<'s>],
        got: &Ty,
        params: &[&'s str],
        binds: &mut [Option<Bound>],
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
                let field = Fact::bare(self.t.fields(*st)[i].1.clone());
                self.unify(&ta.type_annotation, &field, params, binds, span)?;
            }
        }
        Ok(())
    }

    fn plain_alias(&self, n: &str) -> Option<(&'s TSType<'s>, Vec<&'s str>)> {
        let GenDecl { params, kind } = self.gtypes.get(n)?;
        match kind {
            GenKind::Alias(t) if !self.all_objects(&parts_of(t).0) => Some((*t, params.clone())),
            _ => None,
        }
    }

    fn bind_type(&self, p: &str, slot: &mut Option<Bound>, got: &Fact, span: Span) -> C<()> {
        let ty = match &got.ty {
            Ty::NullLit => return Ok(()),
            Ty::Void => {
                return fail(
                    span,
                    "void-is-not-a-value",
                    format!("the argument for `{p}` is void: pass a value"),
                );
            }
            t => t.clone().value(),
        };
        let only = got.known.is_some() && !got.is_new();
        let near = (only || got.ty != ty).then(|| got.clone());
        let Some(b) = slot.take() else {
            *slot = Some(Bound { ty, near });
            return Ok(());
        };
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
        *slot = Some(Bound { ty, near });
        Ok(())
    }

    pub(crate) fn generic_call(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        span: Span,
    ) -> C<(Target, Early)> {
        let (code, params) = {
            let g = &self.gfns[n];
            (g.code, g.params.clone())
        };
        let pats = Pats::of(code.params());
        let takes = Takes {
            name: n,
            params: &params,
            pats,
            gives: code.ret().map(|t| &t.type_annotation),
        };
        let (targs, early) = self.type_args(&takes, explicit, args, span)?;
        Ok((self.inst_fn(n, targs, span)?, early))
    }

    pub(crate) fn generic_new(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        span: Span,
    ) -> C<Option<(Ty, Early)>> {
        let (c, params) = match self.gtypes.get(n) {
            Some(GenDecl {
                params,
                kind: GenKind::Class(c),
            }) => (*c, params.clone()),
            _ => return Ok(None),
        };
        let ctor = c.body.body.iter().find_map(|el| match el {
            ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
                Some(m)
            }
            _ => None,
        });
        let pats = ctor.map_or_else(Pats::none, |m| Pats::of(&m.value.params));
        let shown = format!("new {n}");
        let takes = Takes {
            name: &shown,
            params: &params,
            pats,
            gives: None,
        };
        let (targs, early) = self.type_args(&takes, explicit, args, span)?;
        Ok(Some((self.inst_type(n, targs, span)?, early)))
    }

    pub(crate) fn alias_of(&self, n: &str) -> bool {
        self.aliases.contains_key(n) || Num::of(n).is_some()
    }

    pub(crate) fn generic_ref(
        &mut self,
        n: &'s str,
        ta: Option<&'s TSTypeParameterInstantiation<'s>>,
        span: Span,
    ) -> C<Option<Ty>> {
        if let Some(t) = self.gcx.get(n) {
            if ta.is_some() {
                return fail(
                    span,
                    "type-argument-count",
                    format!("`{n}` is a type parameter and takes no type arguments"),
                );
            }
            return Ok(Some(t.clone()));
        }
        match (ta, self.gtypes.contains_key(n)) {
            (Some(ta), true) => {
                let mut args = vec![];
                for p in &ta.params {
                    args.push(self.resolve(p)?);
                }
                Ok(Some(self.inst_type(n, args, span)?))
            }
            (Some(_), false) if self.alias_of(n) => fail(
                span,
                "type-argument-count",
                format!("`{n}` takes no type arguments"),
            ),
            (Some(_), false) => fail(span, "known-name", format!("unknown type `{n}`")),
            (None, true) => fail(
                span,
                "generic-needs-arguments",
                format!("`{n}` is generic: write its type arguments, `{n}<...>`"),
            ),
            (None, false) => Ok(None),
        }
    }

    pub(crate) fn flush_classes(&mut self) {
        self.ready = true;
        while let Some(Pending { class, c, gcx }) = self.pending.pop() {
            let r = self.in_gen(gcx, |s| s.class_members(class, c));
            self.told(r);
        }
    }
}
