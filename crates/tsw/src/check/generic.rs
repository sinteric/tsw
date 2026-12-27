use oxc_ast::ast::{
    Class, ClassElement, MethodDefinitionKind, TSInterfaceDeclaration, TSType,
    TSTypeParameterInstantiation,
};
use oxc_span::Span;
use std::rc::Rc;

use crate::CompileError;
use crate::ir::Target;
use crate::types::{ClassDef, Num, ResDef, Ro, Ty};

use crate::library::{ALL, PREFIX, call_name, shown};

use super::collections::walks;
use super::equal::MISSING;
use super::generators::unknown_type;
use super::infer::Code;
use super::objects::Body;
use super::params::Params;
use super::rest::Args;
use super::rigid::ELSEWHERE;
use super::targs::{Around, Early, Gives, Pats, Takes};
use super::undo::Made;
use super::{C, Check, Fail, fail};

pub(crate) const MAX_DEPTH: usize = 64;

#[derive(Clone, Default)]
pub(crate) struct GenCx<'s> {
    pub(crate) subst: Vec<(&'s str, Ty)>,
    pub(crate) from: Vec<(String, Span)>,
    pub(crate) depth: usize,
    pub(crate) at: Option<Span>,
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
    pub(crate) params: Params<'s>,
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
    pub(crate) params: Params<'s>,
    pub(crate) host: bool,
    pub(crate) this: Option<usize>,
}

impl<'s> GenFn<'s> {
    pub(crate) fn plain(code: Code<'s>, params: Params<'s>) -> GenFn<'s> {
        GenFn {
            code,
            params,
            host: false,
            this: None,
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn in_gen<T>(&mut self, g: GenCx<'s>, f: impl FnOnce(&mut Self) -> C<T>) -> C<T> {
        let saved = std::mem::replace(&mut self.gcx, g);
        let r = f(self);
        let r = self.told(r).ok_or(Fail::Told);
        self.gcx = saved;
        r
    }

    pub(crate) fn labelled(&self, mut e: CompileError) -> CompileError {
        if self.rigid && !self.gcx.from.is_empty() {
            e.rule = Some(ELSEWHERE);
        } else if !self.gcx.from.is_empty() && e.rule != Some("generic-depth") {
            let here = (e.col as u32).saturating_sub(1);
            let from = self.gcx.from.iter().rev();
            let from = from.map(|(what, at)| format!("{what} at {}", self.at(*at, here)));
            let from: Vec<String> = from.collect();
            e.msg = format!("in {}: {}", from.join(", from "), e.msg);
        }
        e
    }

    fn host_inst_name(&self, n: &str, args: &[Ty]) -> String {
        let a: Vec<String> = args.iter().map(|t| self.t.host_name(t)).collect();
        format!("{n}<{}>", a.join(", "))
    }

    pub(crate) fn inst_name(&self, n: &str, args: &[Ty]) -> String {
        let n = shown(n);
        if args.is_empty() {
            return n.to_owned();
        }
        let a: Vec<String> = args.iter().map(|t| self.name(t)).collect();
        format!("{n}<{}>", a.join(", "))
    }

    pub(crate) fn child_gen(
        &self,
        (n, args): &(&'s str, Vec<Ty>),
        iname: &str,
        params: &[&'s str],
        how: &str,
        span: Span,
    ) -> C<GenCx<'s>> {
        let subst = params.iter().copied().zip(args.iter().cloned()).collect();
        if self
            .for_all
            .as_ref()
            .is_some_and(|own| own == &(*n, args.clone()))
        {
            return Ok(GenCx {
                subst,
                ..GenCx::default()
            });
        }
        let no_value = |t: &&Ty| match t {
            Ty::Void => *n != ALL,
            t => **t == Ty::NullLit,
        };
        if let Some(t) = args.iter().find(no_value) {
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
                    "`{}` uses itself with a type argument that grows each time, more than {MAX_DEPTH} levels deep: a generic can use itself only with type arguments that do not grow",
                    shown(n)
                ),
            );
        }
        let mut from = self.gcx.from.clone();
        from.push((format!("`{iname}` {how}"), span));
        Ok(GenCx {
            subst,
            from,
            depth,
            at: self.gcx.at.or(Some(span)),
        })
    }

    pub(crate) fn inst_type(&mut self, n: &'s str, args: Vec<Ty>, span: Span) -> C<Ty> {
        let (params, kind) = {
            let d = &self.gtypes[n];
            (d.params.clone(), d.kind)
        };
        let args = self.with_defaults(shown(n), &params, args, span)?;
        let key = (n, args);
        if let Some(t) = self.ty_insts.get(&key) {
            return Ok(t.clone());
        }
        let iname = self.inst_name(n, &key.1);
        if n.starts_with(PREFIX) && !self.in_library(span) {
            self.keys_ok(&params.names, &key.1, span)?;
        }
        let g = self.child_gen(&key, &iname, &params.names, "used", span)?;
        if matches!(kind, GenKind::Res(_)) {
            self.never_missing(&iname, &key.1, span)?;
        }
        let from = self.asks.len();
        self.ask(&params, &key, &g, span);
        let made = self.made_type_of(key, &iname, kind, g);
        self.asked(from, made)
    }

    fn made_type_of(
        &mut self,
        key: (&'s str, Vec<Ty>),
        iname: &str,
        kind: GenKind<'s>,
        g: GenCx<'s>,
    ) -> C<Ty> {
        let n = key.0;
        let made = match kind {
            GenKind::Iface(_) => Ty::Struct(self.new_struct(iname, None), Ro::Mut),
            GenKind::Alias(t) => match self.in_gen(g.clone(), |s| Ok(s.object_type(iname, t)))? {
                Some(made) => made,
                None => {
                    let r = self.in_gen(g, |s| s.resolve(t))?;
                    self.note_type(key, &r);
                    return Ok(r);
                }
            },
            GenKind::Class(c) => return self.inst_class(c, iname, key, g),
            GenKind::Res(_) => {
                let host_name = self.host_inst_name(n, &key.1);
                Ty::Res(self.new_resource(iname, host_name))
            }
        };
        self.note_own(n, &made, &key.1);
        self.note_type(key, &made);
        self.in_gen(g, |s| s.fill_type(iname, &made, kind))?;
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

    pub(crate) fn new_class(&mut self, name: &str, at: Span) -> usize {
        let ci = self.t.classes.len();
        let st = self.new_struct(name, Some(ci));
        self.t.classes.push(Rc::new(ClassDef {
            base: None,
            init: None,
            st,
            at,
            closed: false,
            methods: vec![],
            generics: vec![],
            ctor: 0,
            ctor_params: vec![],
            readonly: vec![],
            private: vec![],
            owner: vec![],
            fits: vec![],
            half_read: false,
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
        let made = Ty::Struct(self.new_class(iname, c.span), Ro::Mut);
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
        let GenFn {
            code,
            params,
            host,
            this,
        } = self.gfns[n].clone();
        let iname = self.inst_name(n, &key.1[..params.own()]);
        let iname = match this {
            Some(ci) => format!("{}.{iname}", self.name(&self.class_ty(ci))),
            None => iname,
        };
        let host_name = self.host_inst_name(n, &key.1);
        let g = self.child_gen(&key, &iname, &params.names, "called", span)?;
        let from = self.asks.len();
        self.ask(&params, &key, &g, span);
        self.asked(from, Ok(()))?;
        let class = this.map(|ci| self.class_ty(ci));
        let in_class = |s: &mut Self| {
            if let (true, Code::Fn(f)) = (host, code) {
                s.never_missing(&iname, &key.1, span)?;
                return Ok(Target::Host(s.host_decl(f, &host_name)?));
            }
            let (sig, open) = s.fn_sig(code)?;
            Ok(Target::Func(s.push_fn(code, &iname, sig, open, this)))
        };
        let t = self.as_this(class, |s| s.in_gen(g, in_class))?;
        self.made.push(Made::Fn(key.clone()));
        self.fn_insts.insert(key, t);
        Ok(t)
    }

    pub(crate) fn generic_call(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        around: Around<'_>,
        span: Span,
    ) -> C<(Target, Early)> {
        let GenFn {
            code, params, this, ..
        } = self.gfns[n].clone();
        let class = this.map(|ci| self.class_ty(ci));
        let (targs, early) = self.as_this(class, |s| {
            s.called_with(n, (code, &params), explicit, args, around, span)
        })?;
        if n.starts_with(PREFIX) {
            self.keys_ok(&params.names, &targs, span)?;
        }
        Ok((self.inst_fn(n, targs, span)?, early))
    }

    pub(crate) fn called_with(
        &mut self,
        n: &'s str,
        (code, params): (Code<'s>, &Params<'s>),
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        around: Around<'_>,
        span: Span,
    ) -> C<(Vec<Ty>, Early)> {
        let pats = Pats::of(code.params());
        let called = call_name(n);
        let takes = Takes {
            walks: walks(n),
            name: &called,
            keeps: self.keep_literals(params),
            own: params,
            pats,
            gives: code
                .ret()
                .map_or(Gives::Nothing, |t| Gives::Type(&t.type_annotation)),
            around,
        };
        self.type_args(&takes, explicit, args, span)
    }

    pub(crate) fn generic_new(
        &mut self,
        n: &'s str,
        explicit: Option<&'s TSTypeParameterInstantiation<'s>>,
        args: &Args<'s>,
        exp: Option<&Ty>,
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
        let shown = format!("new {}", shown(n));
        let takes = Takes {
            walks: false,
            name: &shown,
            keeps: self.keep_literals(&params),
            own: &params,
            pats,
            gives: Gives::New(n),
            around: Around { on: None, exp },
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
            (Some(_), false) => unknown_type(n, span),
            (None, true) if self.all_default(n) => self.inst_type(n, vec![], span).map(Some),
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
