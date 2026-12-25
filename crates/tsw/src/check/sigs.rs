use oxc_ast::ast::{Expression, FormalParameter, Function};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId};
use crate::types::{FnSig, Ty};

use super::{C, Check, fail, fail_fix};

const PROMISE_RULE: &str = "async-returns-promise";

impl<'s> Check<'s> {
    pub(crate) fn fn_sig(&mut self, f: &'s Function<'s>) -> C<FnSig> {
        if f.generator {
            return fail(
                f.span,
                "no-generators",
                "generator functions are not supported",
            );
        }
        if f.this_param.is_some() {
            return fail(
                f.span,
                "plain-parameters",
                "`this` parameters are not supported",
            );
        }
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return fail(prm.span, "write-types", "parameter needs a type");
            };
            let t = self.resolve(&ta.type_annotation)?;
            self.param_default(f, prm, &t)?;
            params.push(t);
        }
        if f.params.rest.is_some() {
            return fail(
                f.span,
                "plain-parameters",
                "rest parameters are not supported",
            );
        }
        let Some(rt) = &f.return_type else {
            return fail(f.span, "write-types", "function needs a return type");
        };
        let p = self.promise_of(&rt.type_annotation)?;
        let ret = match (f.r#async, p) {
            (true, Some(t)) => t,
            (true, None) => return self.needs_promise(rt.type_annotation.span()),
            (false, Some(_)) => return self.needs_async(rt.span, f.span.start),
            (false, None) => self.resolve(&rt.type_annotation)?,
        };
        Ok(FnSig {
            params,
            ret,
            asy: f.r#async,
        })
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

    pub(crate) fn needs_async<T>(&self, rt: Span, start: u32) -> C<T> {
        let fix = self.src[start as usize..]
            .starts_with("function")
            .then(|| (Span::new(start, start), "async ".to_owned()));
        fail_fix(
            rt,
            PROMISE_RULE,
            "only an async function returns `Promise<T>`: add `async`, or return the value itself",
            fix,
        )
    }

    pub(crate) fn param_default(
        &mut self,
        f: &'s Function<'s>,
        prm: &'s FormalParameter<'s>,
        t: &Ty,
    ) -> C<Option<&'s Expression<'s>>> {
        if prm.optional {
            return self.optional_param(prm);
        }
        let Some(d) = &prm.initializer else {
            return Ok(None);
        };
        if f.r#async {
            return fail(
                d.span(),
                "async-takes-every-argument",
                "an async function takes every argument: drop the default and pass the value at each call",
            );
        }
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
                "rest parameters are not supported",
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
