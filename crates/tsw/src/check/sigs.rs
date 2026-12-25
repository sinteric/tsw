use oxc_ast::ast::{Expression, FormalParameter, Function, IdentifierReference, TSType};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId};
use crate::types::{FnSig, Ty};

use super::calls::Args;
use super::infer::Code;
use super::{C, Check, Defaults, fail, fail_fix};

const PROMISE_RULE: &str = "async-returns-promise";

impl<'s> Check<'s> {
    pub(crate) fn fn_sig(&mut self, code: Code<'s>) -> C<(FnSig, bool)> {
        let span = code.span();
        code.plain()?;
        if let Code::Arrow(_, Some(t)) = code {
            return Ok((self.typed_arrow(code, t)?, false));
        }
        let asy = code.asy();
        let mut params = vec![];
        for prm in &code.params().items {
            let t = self.param_type(prm)?;
            self.param_default(prm, &t)?;
            params.push(t);
        }
        if code.params().rest.is_some() {
            return fail(
                span,
                "plain-parameters",
                "`...rest` parameters are not supported: take an array, `xs: T[]`, and pass a list, `f([a, b])`",
            );
        }
        let Some(rt) = code.ret() else {
            let ret = Ty::Void;
            return Ok((FnSig { params, ret, asy }, !code.gives_nothing()));
        };
        let p = self.promise_of(&rt.type_annotation)?;
        let ret = match (asy, p) {
            (true, Some(t)) => t,
            (true, None) => return self.needs_promise(rt.type_annotation.span()),
            (false, Some(_)) => return self.needs_async(rt.span, code),
            (false, None) => self.resolve(&rt.type_annotation)?,
        };
        Ok((FnSig { params, ret, asy }, false))
    }

    fn typed_arrow(&mut self, code: Code<'s>, t: &'s TSType<'s>) -> C<FnSig> {
        let k = match self.resolve(t)? {
            Ty::Fn(k) => k,
            other => {
                return fail(
                    code.span(),
                    "type-mismatch",
                    format!("a function is not {}", self.name(&other)),
                );
            }
        };
        let ft = (*self.t.fns[k]).clone();
        self.arrow_form(code)?;
        self.arrow_fits(code, &ft.params, &ft.ret)?;
        self.async_fits(code, k)?;
        Ok(ft)
    }

    pub(crate) fn param_type(&mut self, prm: &'s FormalParameter<'s>) -> C<Ty> {
        if let Some(ta) = &prm.type_annotation {
            return self.resolve(&ta.type_annotation);
        }
        if let Some(d) = &prm.initializer
            && self.const_shape(d, "").is_ok()
        {
            return Ok(match self.apart(d, None, false)?.1.ty.value() {
                Ty::NullLit => return self.untyped_param(prm),
                t => t,
            });
        }
        self.untyped_param(prm)
    }

    fn untyped_param<T>(&self, prm: &'s FormalParameter<'s>) -> C<T> {
        fail(
            prm.span,
            "write-types",
            format!(
                "parameter needs a type: `{}: T`",
                self.text(prm.pattern.span())
            ),
        )
    }

    pub(crate) fn host_sig(&mut self, f: &'s Function<'s>) -> C<FnSig> {
        self.host_params(f)?;
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return fail(prm.span, "write-types", "parameter needs a type");
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        let Some(rt) = &f.return_type else {
            return fail(f.span, "write-types", "host function needs a return type");
        };
        if let Some(t) = self.promise_of(&rt.type_annotation)? {
            return Ok(FnSig {
                params,
                ret: t,
                asy: true,
            });
        }
        let ret = self.resolve(&rt.type_annotation)?;
        Ok(FnSig {
            params,
            ret,
            asy: false,
        })
    }

    pub(crate) fn needs_promise<T>(&self, t: Span) -> C<T> {
        let text = &self.src[t.start as usize..t.end as usize];
        fail_fix(
            t,
            PROMISE_RULE,
            format!("an async function returns `Promise<T>`: write `Promise<{text}>`"),
            Some((t, format!("Promise<{text}>"))),
        )
    }

    fn needs_async<T>(&self, rt: Span, code: Code<'s>) -> C<T> {
        let start = code.span().start;
        let named =
            matches!(code, Code::Arrow(..)) || matches!(code, Code::Fn(f) if f.id.is_some());
        let fix = named.then(|| (Span::new(start, start), "async ".to_owned()));
        fail_fix(
            rt,
            PROMISE_RULE,
            "only an async function returns `Promise<T>`: add `async`, or return the value itself",
            fix,
        )
    }

    pub(crate) fn param_default(
        &mut self,
        prm: &'s FormalParameter<'s>,
        t: &Ty,
    ) -> C<Option<&'s Expression<'s>>> {
        if prm.optional {
            return self.optional_param(prm);
        }
        let Some(d) = &prm.initializer else {
            return Ok(None);
        };
        if self.const_shape(d, "").is_err() {
            return fail(
                d.span(),
                "default-from-literals",
                "a default value is built from literals and module constants, because it is filled in where the function is called: compute anything else inside the function",
            );
        }
        self.apart(d, Some(t), false)?;
        Ok(Some(d))
    }

    pub(crate) fn host_params(&self, f: &'s Function<'s>) -> C<()> {
        if let Some(t) = &f.this_param {
            return fail(
                t.span,
                "plain-parameters",
                "`this` parameters are not supported",
            );
        }
        if let Some(r) = &f.params.rest {
            return fail(
                r.span,
                "plain-parameters",
                "`...rest` parameters are not supported: take an array, `xs: T[]`, and pass a list, `f([a, b])`",
            );
        }
        for prm in &f.params.items {
            if prm.optional {
                return fail(
                    prm.span,
                    "host-takes-every-argument",
                    "a host function takes every argument: drop `?`, and take `T | null` for a value that may be missing",
                );
            }
            if let Some(d) = &prm.initializer {
                return fail(
                    d.span(),
                    "host-takes-every-argument",
                    "a host function takes every argument: drop the default and pass the value at each call",
                );
            }
        }
        Ok(())
    }

    fn optional_param<T>(&self, prm: &'s FormalParameter<'s>) -> C<T> {
        let fix = prm.type_annotation.as_ref().and_then(|ta| {
            let name = prm.pattern.get_identifier_name()?;
            let span = ta.type_annotation.span();
            let ty = self.src.get(span.start as usize..span.end as usize)?;
            let nullable = ty.split('|').any(|p| p.trim() == "null");
            let ty = if nullable {
                ty.to_owned()
            } else {
                format!("{ty} | null")
            };
            Some((prm.span, format!("{name}: {ty} = null")))
        });
        fail_fix(
            prm.span,
            "optional-parameter",
            "`?` leaves a parameter `undefined`, which tsw does not have: give it a default, `x: T | null = null`",
            fix,
        )
    }

    pub(crate) fn note_defaults(&mut self, func: FuncId, ds: Vec<Option<&'s Expression<'s>>>) {
        if ds.iter().any(Option::is_some) {
            self.defaults.insert(func, ds.into());
        }
    }

    pub(crate) fn fn_defaults(&mut self, code: Code<'s>, ps: &[Ty]) -> C<Defaults<'s>> {
        let mut out = vec![];
        for (p, t) in code.params().items.iter().zip(ps) {
            out.push(self.param_default(p, t)?);
        }
        Ok(out.into())
    }

    pub(crate) fn with_defaults(
        &self,
        id: &IdentifierReference<'s>,
        args: Args<'_, 's>,
    ) -> Vec<&'s Expression<'s>> {
        let kept = self.symbol(id).and_then(|s| self.local_defaults.get(&s));
        let left = kept.and_then(|ds| ds.get(args.len()..));
        let filled = left.into_iter().flatten().flatten();
        args.iter().chain(filled).copied().collect()
    }

    pub(crate) fn args_fit(&self, func: Option<FuncId>, given: usize, want: usize) -> bool {
        given == want
            || (given < want
                && func
                    .and_then(|k| self.defaults.get(&k))
                    .is_some_and(|ds| ds[given..].iter().all(Option::is_some)))
    }

    pub(crate) fn fill_defaults(
        &mut self,
        func: Option<FuncId>,
        out: &mut Vec<Expr>,
        ps: &[Ty],
    ) -> C<()> {
        let Some(ds) = func.and_then(|k| self.defaults.get(&k)).cloned() else {
            return Ok(());
        };
        let given = out.len();
        for (d, p) in ds.iter().zip(ps).skip(given) {
            if let Some(d) = d {
                out.push(self.expr_as(d, p)?);
            }
        }
        Ok(())
    }
}
