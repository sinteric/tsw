use oxc_ast::ast::{
    Class, ClassElement, Expression, Function, MethodDefinitionKind, TSInterfaceDeclaration,
    TSType, TSTypeName, TSTypeOperatorOperator, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, TSTypeReference,
};
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

use crate::cx::Cx;
use crate::types::{Alias, ClassDef, FnSig, Import, ResDef, Ro, StructDef, Ty, UnionDef};
use crate::{R, err, err_rule};

pub(crate) const MAX_DEPTH: usize = 64;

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

#[derive(Clone)]
pub(crate) struct GenFn<'s> {
    pub(crate) f: &'s Function<'s>,
    pub(crate) params: Vec<&'s str>,
    pub(crate) host: bool,
}

fn skip_arg(e: &Expression<'_>) -> bool {
    match e {
        Expression::ParenthesizedExpression(p) => skip_arg(&p.expression),
        Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ObjectExpression(_)
        | Expression::NullLiteral(_) => true,
        Expression::ArrayExpression(a) => a.elements.is_empty(),
        _ => false,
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

impl<'s> Cx<'s> {
    pub(crate) fn at(&self, span: Span) -> String {
        let pre = &self.src[..span.start as usize];
        let line = pre.matches('\n').count() + 1;
        let col = pre.len() - pre.rfind('\n').map_or(0, |p| p + 1) + 1;
        format!("{line}:{col}")
    }

    pub(crate) fn type_params(
        &self,
        tp: Option<&'s TSTypeParameterDeclaration<'s>>,
    ) -> R<Vec<&'s str>> {
        let mut out: Vec<&'s str> = vec![];
        let Some(tp) = tp else {
            return Ok(out);
        };
        for p in &tp.params {
            let n = p.name.name.as_str();
            if p.constraint.is_some() {
                return err_rule(
                    p.span,
                    "no-type-constraints",
                    format!(
                        "type parameter constraints (`{n} extends ...`) are not supported: write `<{n}>`; each use is checked with its own type"
                    ),
                );
            }
            if p.default.is_some() {
                return err_rule(
                    p.span,
                    "no-default-type-arguments",
                    format!(
                        "default type arguments (`{n} = ...`) are not supported: write `<{n}>` and give the type at each use"
                    ),
                );
            }
            if p.r#in || p.out || p.r#const {
                return err(p.span, format!("write the type parameter as plain `{n}`"));
            }
            if out.contains(&n) {
                return err(p.span, format!("duplicate type parameter `{n}`"));
            }
            out.push(n);
        }
        Ok(out)
    }

    pub(crate) fn in_gen<T>(&mut self, g: GenCx<'s>, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let label = g.label.clone();
        let saved = std::mem::replace(&mut self.gcx, g);
        let r = f(self);
        self.gcx = saved;
        r.map_err(|mut e| {
            if let Some(l) = label
                && !self.tagged
            {
                e.msg = format!("in {l}: {}", e.msg);
                e.rule.get_or_insert("checked-per-use");
                self.tagged = true;
            }
            e
        })
    }

    pub(crate) fn inst_name(&self, n: &str, args: &[Ty]) -> String {
        let a: Vec<String> = args.iter().map(|t| self.ty_name(t)).collect();
        format!("{n}<{}>", a.join(", "))
    }

    fn child_gen(
        &mut self,
        n: &str,
        iname: &str,
        params: &[&'s str],
        args: &[Ty],
        how: &str,
        span: Span,
    ) -> R<GenCx<'s>> {
        if let Some(t) = args.iter().find(|t| matches!(t, Ty::Void | Ty::NullLit)) {
            return err(span, format!("{} is not a type argument", self.ty_name(t)));
        }
        let depth = self.gcx.depth + 1;
        if depth > MAX_DEPTH {
            self.tagged = true;
            return err_rule(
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

    pub(crate) fn add_import(&mut self, imp: Import) -> u32 {
        if !self.fb_ready {
            if let Some(p) = self.imports.iter().position(|x| x.name == imp.name) {
                return p as u32;
            }
            self.imports.push(imp);
            return (self.imports.len() - 1) as u32;
        }
        let (lo, hi) = self.reserved;
        match self.imports[lo..hi].iter().position(|x| x.name == imp.name) {
            Some(p) => (lo + p) as u32,
            None => {
                self.late.push(imp);
                0
            }
        }
    }

    pub(crate) fn inst_type(&mut self, n: &'s str, args: Vec<Ty>, span: Span) -> R<Ty> {
        let (params, kind) = {
            let d = &self.gtypes[n];
            (d.params.clone(), d.kind)
        };
        if args.len() != params.len() {
            return err(
                span,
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
        let made = match kind {
            GenKind::Alias(TSType::TSTypeLiteral(_)) | GenKind::Iface(_) => {
                self.structs.push(Rc::new(StructDef {
                    name: iname,
                    fields: vec![],
                    cls: None,
                    ro: vec![],
                }));
                Ty::Struct(self.structs.len() - 1, Ro::Mut)
            }
            GenKind::Alias(TSType::TSUnionType(u))
                if u.types
                    .iter()
                    .all(|m| matches!(m, TSType::TSTypeLiteral(_))) =>
            {
                self.unions.push(UnionDef {
                    name: iname,
                    variants: vec![],
                });
                Ty::Union(self.unions.len() - 1, Ro::Mut)
            }
            GenKind::Alias(t) => {
                let r = self.in_gen(g, |s| s.resolve(t))?;
                Rc::make_mut(&mut self.ty_insts).insert(key, r.clone());
                return Ok(r);
            }
            GenKind::Class(c) => return self.inst_class(c, iname, key, g),
            GenKind::Res(_) => {
                self.resources.push(ResDef {
                    name: iname,
                    methods: vec![],
                    drop_idx: 0,
                    asy_methods: vec![],
                });
                Ty::Res(self.resources.len() - 1)
            }
        };
        Rc::make_mut(&mut self.ty_insts).insert(key.clone(), made.clone());
        Rc::make_mut(&mut self.inst_args).insert(made.clone(), key);
        self.in_gen(g, |s| s.fill_type(&made, kind))?;
        Ok(made)
    }

    fn fill_type(&mut self, made: &Ty, kind: GenKind<'s>) -> R<()> {
        match (made, kind) {
            (Ty::Struct(i, _), GenKind::Alias(TSType::TSTypeLiteral(l))) => {
                let (f, ro) = self.fields(&l.members, None)?;
                Rc::make_mut(&mut self.structs[*i]).fields = f;
                Rc::make_mut(&mut self.structs[*i]).ro = ro;
            }
            (Ty::Struct(i, _), GenKind::Iface(d)) => {
                let (f, ro) = self.fields(&d.body.body, None)?;
                Rc::make_mut(&mut self.structs[*i]).fields = f;
                Rc::make_mut(&mut self.structs[*i]).ro = ro;
            }
            (Ty::Union(i, _), GenKind::Alias(TSType::TSUnionType(u))) => {
                self.unions[*i].variants = self.variants(u)?;
            }
            (Ty::Res(i), GenKind::Res(c)) => self.res_methods(*i, c)?,
            _ => unreachable!(),
        }
        Ok(())
    }

    fn inst_class(
        &mut self,
        c: &'s Class<'s>,
        iname: String,
        key: (&'s str, Vec<Ty>),
        g: GenCx<'s>,
    ) -> R<Ty> {
        let ci = self.classes.len();
        self.structs.push(Rc::new(StructDef {
            name: iname,
            fields: vec![],
            cls: Some(ci),
            ro: vec![],
        }));
        let st = self.structs.len() - 1;
        self.classes.push(Rc::new(ClassDef {
            st,
            methods: vec![],
            ctor: 0,
            ctor_params: vec![],
            readonly: vec![],
            private: vec![],
        }));
        let made = Ty::Struct(st, Ro::Mut);
        Rc::make_mut(&mut self.ty_insts).insert(key.clone(), made.clone());
        Rc::make_mut(&mut self.inst_args).insert(made.clone(), key);
        self.in_gen(g.clone(), |s| s.class_fields(ci, c))?;
        if self.fb_ready {
            self.in_gen(g, |s| s.class_jobs(ci, c))?;
        } else {
            self.pending_classes.push((ci, c, g));
        }
        Ok(made)
    }

    pub(crate) fn inst_fn(&mut self, n: &'s str, args: Vec<Ty>, span: Span) -> R<FnSig> {
        let key = (n, args);
        if let Some(s) = self.fn_insts.get(&key) {
            return Ok(s.clone());
        }
        let (f, params, host) = {
            let d = &self.gfns[n];
            (d.f, d.params.clone(), d.host)
        };
        let iname = self.inst_name(n, &key.1);
        let g = self.child_gen(n, &iname, &params, &key.1, "called", span)?;
        let sig = if host {
            self.in_gen(g, |s| s.host_decl(f, &iname))?
        } else {
            self.in_gen(g, |s| {
                let shape = s.fn_sig(f)?;
                Ok(s.push_fn(f, &iname, shape, None, None))
            })?
        };
        Rc::make_mut(&mut self.fn_insts).insert(key, sig.clone());
        Ok(sig)
    }

    pub(crate) fn type_args(
        &mut self,
        n: &str,
        params: &[&'s str],
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        pats: &[Option<&'s TSType<'s>>],
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Vec<Ty>> {
        if let Some(ta) = explicit {
            if ta.params.len() != params.len() {
                return err(
                    ta.span,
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
            return Ok(out);
        }
        let mut binds: Vec<Option<Ty>> = vec![None; params.len()];
        for (pat, a) in pats.iter().zip(args) {
            let Some(pat) = pat else {
                continue;
            };
            if !mentions(pat, params) || skip_arg(a) {
                continue;
            }
            let got = self.expr_type_of_code(a)?;
            self.unify(pat, &got, params, &mut binds, a.span())?;
        }
        let mut out = vec![];
        for (p, b) in params.iter().zip(binds) {
            match b {
                Some(t) => out.push(t),
                None => {
                    let ps: Vec<&str> = params.to_vec();
                    return err_rule(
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
        Ok(out)
    }

    fn unify(
        &self,
        pat: &'s TSType<'s>,
        got: &Ty,
        params: &[&'s str],
        binds: &mut [Option<Ty>],
        span: Span,
    ) -> R<()> {
        match pat {
            TSType::TSParenthesizedType(p) => {
                self.unify(&p.type_annotation, got, params, binds, span)
            }
            TSType::TSArrayType(a) => match got {
                Ty::Array(el, _) => self.unify(&a.element_type, el, params, binds, span),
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
                match (rest.as_slice(), got) {
                    (_, Ty::NullLit) => Ok(()),
                    ([one], Ty::Null(x)) => self.unify(one, x, params, binds, span),
                    ([one], t) => self.unify(one, t, params, binds, span),
                    _ => Ok(()),
                }
            }
            TSType::TSTypeReference(r) => self.unify_ref(r, got, params, binds, span),
            _ => Ok(()),
        }
    }

    fn unify_ref(
        &self,
        r: &'s TSTypeReference<'s>,
        got: &Ty,
        params: &[&'s str],
        binds: &mut [Option<Ty>],
        span: Span,
    ) -> R<()> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return Ok(());
        };
        let n = id.name.as_str();
        match &r.type_arguments {
            Some(ta) if n == "Readonly" && ta.params.len() == 1 => {
                self.unify(&ta.params[0], got, params, binds, span)
            }
            Some(ta) if n == "ReadonlyArray" && ta.params.len() == 1 => match got {
                Ty::Array(el, _) => self.unify(&ta.params[0], el, params, binds, span),
                _ => Ok(()),
            },
            None => match params.iter().position(|p| *p == n) {
                Some(k) => self.bind_param(params[k], &mut binds[k], got, span),
                None => Ok(()),
            },
            Some(ta) if self.plain_alias(n).is_some() => {
                let Some((body, aps)) = self.plain_alias(n) else {
                    unreachable!()
                };
                let mut inner: Vec<Option<Ty>> = vec![None; aps.len()];
                self.unify(body, got, &aps, &mut inner, span)?;
                for (p, a) in ta.params.iter().zip(inner) {
                    let Some(a) = a else {
                        continue;
                    };
                    self.unify(p, &a, params, binds, span)?;
                }
                Ok(())
            }
            Some(ta) => {
                let got = got.plain().value();
                let Some((gn, gargs)) = self.inst_args.get(&got) else {
                    return Ok(());
                };
                if *gn != n {
                    return Ok(());
                }
                for (p, a) in ta.params.iter().zip(gargs) {
                    self.unify(p, a, params, binds, span)?;
                }
                Ok(())
            }
        }
    }

    fn plain_alias(&self, n: &str) -> Option<(&'s TSType<'s>, Vec<&'s str>)> {
        match self.gtypes.get(n) {
            Some(GenDecl {
                params,
                kind: GenKind::Alias(t),
            }) => match t {
                TSType::TSTypeLiteral(_) => None,
                TSType::TSUnionType(u)
                    if u.types
                        .iter()
                        .all(|m| matches!(m, TSType::TSTypeLiteral(_))) =>
                {
                    None
                }
                t => Some((*t, params.clone())),
            },
            _ => None,
        }
    }

    fn bind_param(&self, p: &str, slot: &mut Option<Ty>, got: &Ty, span: Span) -> R<()> {
        let t = match got {
            Ty::NullLit => return Ok(()),
            Ty::Void => {
                return err(
                    span,
                    format!("the argument for `{p}` is void: pass a value"),
                );
            }
            Ty::Variant(u, _, r) => Ty::Union(*u, *r),
            t => t.clone(),
        };
        match slot {
            None => *slot = Some(t),
            Some(b) if self.assignable(&t, b) => {}
            Some(b) if self.assignable(b, &t) => *slot = Some(t),
            Some(b) => {
                return err_rule(
                    span,
                    "write-type-arguments",
                    format!(
                        "`{p}` is {} from one argument and {} from another: write the type arguments",
                        self.ty_name(b),
                        self.ty_name(&t)
                    ),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn generic_call(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<FnSig> {
        let (f, params) = {
            let g = &self.gfns[n];
            (g.f, g.params.clone())
        };
        let pats: Vec<Option<&'s TSType<'s>>> = f
            .params
            .items
            .iter()
            .map(|p| p.type_annotation.as_ref().map(|t| &t.type_annotation))
            .collect();
        let targs = self.type_args(n, &params, explicit, &pats, args, span)?;
        self.inst_fn(n, targs, span)
    }

    pub(crate) fn generic_new(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Option<Ty>> {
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
        let pats: Vec<Option<&'s TSType<'s>>> = ctor.map_or_else(Vec::new, |m| {
            m.value
                .params
                .items
                .iter()
                .map(|p| p.type_annotation.as_ref().map(|t| &t.type_annotation))
                .collect()
        });
        let shown = format!("new {n}");
        let targs = self.type_args(&shown, &params, explicit, &pats, args, span)?;
        Ok(Some(self.inst_type(n, targs, span)?))
    }

    pub(crate) fn alias_of(&self, n: &str) -> bool {
        self.aliases.contains_key(n) || matches!(n, "i64" | "f64")
    }

    pub(crate) fn generic_ref(
        &mut self,
        n: &'s str,
        ta: Option<&'s TSTypeParameterInstantiation<'s>>,
        span: Span,
    ) -> R<Option<Ty>> {
        if let Some(t) = self.gcx.get(n) {
            if ta.is_some() {
                return err(
                    span,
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
            (Some(_), false) if self.alias_of(n) => {
                err(span, format!("`{n}` takes no type arguments"))
            }
            (Some(_), false) => err(span, format!("unknown type `{n}`")),
            (None, true) => err_rule(
                span,
                "generic-needs-arguments",
                format!("`{n}` is generic: write its type arguments, `{n}<...>`"),
            ),
            (None, false) => Ok(None),
        }
    }

    pub(crate) fn flush_classes(&mut self) -> R<()> {
        while let Some((ci, c, g)) = self.pending_classes.pop() {
            self.in_gen(g, |s| s.class_jobs(ci, c))?;
        }
        Ok(())
    }

    pub(crate) fn register_alias(&mut self, name: &'s str, t: &'s TSType<'s>) -> Alias<'s> {
        match t {
            TSType::TSTypeLiteral(_) => {
                self.structs.push(Rc::new(StructDef {
                    name: name.to_owned(),
                    fields: vec![],
                    cls: None,
                    ro: vec![],
                }));
                Alias::Struct(self.structs.len() - 1)
            }
            TSType::TSUnionType(u)
                if u.types
                    .iter()
                    .all(|m| matches!(m, TSType::TSTypeLiteral(_))) =>
            {
                self.unions.push(UnionDef {
                    name: name.to_owned(),
                    variants: vec![],
                });
                Alias::Union(self.unions.len() - 1)
            }
            _ => Alias::Plain(t),
        }
    }
}
