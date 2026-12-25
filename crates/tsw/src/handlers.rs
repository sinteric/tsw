use oxc_ast::AstKind;
use oxc_ast::ast::{ArrowFunctionExpression, Expression, IdentifierReference, TSFunctionType};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::fnvals::{Cap, Way};
use crate::generics::GenCx;
use crate::syntax::unparen;
use crate::types::Ty;
use crate::{R, err, err_rule};

type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Clone, PartialEq)]
pub(crate) struct FnTy {
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
    pub(crate) asy: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum LiftBody<'s> {
    Arrow(&'s ArrowFunctionExpression<'s>),
    Local(&'s ArrowFunctionExpression<'s>),
    Top(&'s str),
    Host(&'s str),
    Resume(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct ValueAsync {
    pub(crate) start: u32,
    pub(crate) body: u32,
}

#[derive(Clone)]
pub(crate) struct Lift<'s> {
    pub(crate) gcx: GenCx<'s>,
    pub(crate) body: LiftBody<'s>,
    pub(crate) ty: usize,
    pub(crate) caps: Vec<Cap>,
    pub(crate) value_asy: Option<ValueAsync>,
    pub(crate) way: Way,
    pub(crate) class: Option<usize>,
}

#[derive(Clone)]
pub(crate) struct Free {
    pub(crate) names: Vec<String>,
    pub(crate) this: Option<Span>,
}

pub(crate) fn free_names(sem: &Semantic) -> HashMap<u32, Free> {
    let mut arrows: Vec<Span> = vec![];
    let mut refs = vec![];
    let mut thises = vec![];
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ArrowFunctionExpression(a) => arrows.push(a.span),
            AstKind::IdentifierReference(id) => refs.push(id),
            AstKind::ThisExpression(t) => thises.push(t.span),
            _ => {}
        }
    }
    let inside = |outer: Span, s: Span| outer.start <= s.start && s.end <= outer.end;
    let mut by_place: Vec<usize> = (0..refs.len()).collect();
    by_place.sort_by_key(|&i| refs[i].span.start);
    let mut out = HashMap::new();
    for a in arrows {
        let from = by_place.partition_point(|&i| refs[i].span.start < a.start);
        let len = by_place[from..].partition_point(|&i| refs[i].span.start < a.end);
        let mut within = by_place[from..from + len].to_vec();
        within.sort_unstable();
        let mut names: Vec<String> = vec![];
        for id in within.into_iter().map(|i| refs[i]) {
            let r = sem.scoping().get_reference(id.reference_id());
            let Some(sym) = r.symbol_id() else {
                continue;
            };
            if inside(a, sem.scoping().symbol_span(sym)) {
                continue;
            }
            let name = id.name.to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let this = thises.iter().copied().find(|t| inside(a, *t));
        out.insert(a.start, Free { names, this });
    }
    out
}

impl<'s> Cx<'s> {
    pub(crate) fn fn_type(&mut self, f: &'s TSFunctionType<'s>) -> R<Ty> {
        if f.type_parameters.is_some() || f.params.rest.is_some() || f.this_param.is_some() {
            return err(f.span, "a function type is `(a: T, b: U) => R`");
        }
        let mut params = vec![];
        for p in &f.params.items {
            if p.optional || p.initializer.is_some() {
                return err(p.span, "a function type is `(a: T, b: U) => R`");
            }
            let Some(ta) = &p.type_annotation else {
                return err(p.span, "parameter needs a type");
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        let (ret, asy) = match self.promise_of(&f.return_type.type_annotation)? {
            Some(t) => (t, true),
            None => (self.resolve(&f.return_type.type_annotation)?, false),
        };
        Ok(Ty::Fn(self.fn_index(FnTy { params, ret, asy })))
    }

    pub(crate) fn arrow_fits(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        ps: &[Ty],
        ret: &Ty,
    ) -> R<()> {
        if f.params.items.len() > ps.len() {
            return err(
                f.params.span,
                format!("the host passes {} argument(s)", ps.len()),
            );
        }
        for (p, t) in f.params.items.iter().zip(ps) {
            let Some(ta) = &p.type_annotation else {
                continue;
            };
            let pt = self.resolve(&ta.type_annotation)?;
            if &pt != t {
                return err(
                    p.span,
                    format!(
                        "this parameter is {}, written as {}",
                        self.ty_name(t),
                        self.ty_name(&pt)
                    ),
                );
            }
        }
        if let Some(rt) = &f.return_type {
            let got = if f.r#async {
                match self.promise_of(&rt.type_annotation)? {
                    Some(t) => t,
                    None => return self.needs_promise(rt.type_annotation.span()),
                }
            } else {
                self.resolve(&rt.type_annotation)?
            };
            if &got != ret {
                return err(
                    rt.span,
                    format!(
                        "the host wants {}, written as {}",
                        self.ty_name(ret),
                        self.ty_name(&got)
                    ),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn export_wrapper(
        &mut self,
        inner: u32,
        params: &[Ty],
        ret: &Ty,
        (inner_params, inner_results): Sig,
    ) -> (Sig, WFunction) {
        let taken: usize = params.iter().map(|t| t.vals().len()).sum();
        let extra: Vec<ValType> = inner_params.into_iter().skip(taken).collect();
        let post = |cx: &mut Self| cx.e(I::Call(inner));
        let ((p, r), body) = self.entry(&[], params, ret, &extra, (&|_| {}, &post));
        if *ret == Ty::Void {
            return ((p, inner_results), body);
        }
        ((p, r), body)
    }

    pub(crate) fn root_name(e: &'s Expression<'s>) -> Option<(&'s str, Span)> {
        let mut cur = unparen(e);
        loop {
            cur = match cur {
                Expression::StaticMemberExpression(m) => unparen(&m.object),
                Expression::ComputedMemberExpression(m) => unparen(&m.object),
                Expression::Identifier(id) => return Some((id.name.as_str(), id.span)),
                _ => return None,
            };
        }
    }

    pub(crate) fn check_frozen(&self, e: &'s Expression<'s>) -> R<()> {
        let Some((n, span)) = Self::root_name(e) else {
            return Ok(());
        };
        match self.lookup(n) {
            Some(l) if self.frozen.contains(&l.idx) => err_rule(
                span,
                "no-change-captured",
                format!(
                    "`{n}` is a copy the host keeps for this function, and a change to it is lost when the run ends: return the result, or pass it to the host"
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn check_drop(&self, e: &'s Expression<'s>) -> R<()> {
        let Some(id) = frozen_root(e) else {
            return Ok(());
        };
        let n = id.name.as_str();
        match self.lookup(n) {
            Some(l) if self.frozen.contains(&l.idx) => err_rule(
                id.span,
                "no-drop-captured",
                format!(
                    "`{n}` is a resource the host keeps for this function, and every later run uses it again: do not drop it here; drop it in the code that handed the function over, once no run needs it"
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn freeze_alias(&mut self, init: &'s Expression<'s>, idx: u32, t: &Ty) {
        if !kept_in_env(t) {
            return;
        }
        if self.check_frozen(init).is_err() {
            self.frozen.push(idx);
        }
    }
}

pub(crate) fn kept_in_env(t: &Ty) -> bool {
    let res = |t: &Ty| t.is_ptr() || matches!(t, Ty::Res(_));
    match t {
        Ty::Null(x) => res(x),
        t => res(t),
    }
}

fn frozen_root<'a, 's>(e: &'a Expression<'s>) -> Option<&'a IdentifierReference<'s>> {
    let mut cur = unparen(e);
    loop {
        cur = match cur {
            Expression::StaticMemberExpression(m) => unparen(&m.object),
            Expression::ComputedMemberExpression(m) => unparen(&m.object),
            _ => break,
        };
    }
    match cur {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

pub(crate) fn name_span(src: &str, within: Span, name: &str) -> Span {
    let body = &src[within.start as usize..within.end as usize];
    let bytes = body.as_bytes();
    let mut from = 0;
    while let Some(p) = body[from..].find(name) {
        let at = from + p;
        let end = at + name.len();
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
        let before = at == 0 || !word(bytes[at - 1]);
        let after = end >= bytes.len() || !word(bytes[end]);
        if before && after && at > 0 {
            let s = within.start + at as u32;
            return Span::new(s, s + name.len() as u32);
        }
        from = end;
    }
    within
}
