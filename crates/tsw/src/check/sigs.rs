use oxc_ast::ast::{Expression, FormalParameter, Function, TSType};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId, Kind, ParamName, Target};
use crate::types::{FnSig, Ty};

use super::infer::Code;
use super::rest::takes_rest;
use super::{C, Check, Defaults, Fill, fail, fail_fix};

const PROMISE_RULE: &str = "async-returns-promise";

impl<'s> Check<'s> {
    pub(crate) fn fn_sig(&mut self, code: Code<'s>) -> C<(FnSig, bool)> {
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
        let rest = code.params().rest.is_some();
        if let Some(r) = &code.params().rest {
            params.push(self.rest_type(r)?);
        }
        let sig = |ret, asy| FnSig {
            params,
            rest,
            ret,
            asy,
        };
        let Some(rt) = code.ret() else {
            return Ok((sig(Ty::Void, asy), !code.gives_nothing()));
        };
        if code.generator() {
            let ret = self.generator_type(&rt.type_annotation)?;
            return Ok((sig(ret, asy), false));
        }
        let p = self.promise_of(&rt.type_annotation)?;
        let ret = match (asy, p) {
            (true, Some(t)) => t,
            (true, None) => return self.needs_promise(rt.type_annotation.span()),
            (false, Some(_)) => return self.needs_async(rt.span, code),
            (false, None) => self.told_type(rt)?,
        };
        Ok((sig(ret, asy), false))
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
        self.arrow_form(code, Some(&ft))?;
        let own = self.any_count_of(code, &ft)?;
        self.arrow_fits(code, &own, |_, a, b| a == b)?;
        self.async_fits(code, k)?;
        Ok(own)
    }

    pub(crate) fn param_type(&mut self, prm: &'s FormalParameter<'s>) -> C<Ty> {
        if let Some(ta) = &prm.type_annotation {
            let t = self.result_type(&ta.type_annotation)?;
            if prm.optional {
                return self.left_out(t, self.text(prm.pattern.span()), prm.span);
            }
            return Ok(t);
        }
        if let Some(d) = &prm.initializer
            && self.const_shape(d, None).is_ok()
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
            let t = self.resolve(&ta.type_annotation)?;
            params.push(if prm.optional {
                self.left_out(t, self.text(prm.pattern.span()), prm.span)?
            } else {
                t
            });
        }
        let Some(rt) = &f.return_type else {
            return fail(f.span, "write-types", "host function needs a return type");
        };
        if let Some(t) = self.promise_of(&rt.type_annotation)? {
            return Ok(FnSig {
                params,
                rest: false,
                ret: t,
                asy: true,
            });
        }
        let ret = self.result_type(&rt.type_annotation)?;
        Ok(FnSig {
            params,
            rest: false,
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
        let named = code.is_arrow() || matches!(code, Code::Fn(f) if f.id.is_some());
        let fix = named.then(|| (Span::new(start, start), "async ".to_owned()));
        fail_fix(
            rt,
            PROMISE_RULE,
            "only an async function returns `Promise<T>`: add `async`, or return the value itself",
            fix,
        )
    }

    pub(crate) fn param_default(&mut self, prm: &'s FormalParameter<'s>, t: &Ty) -> C<Fill<'s>> {
        let Fill::Value(d) = Fill::of(prm) else {
            return Ok(Fill::of(prm));
        };
        if self.const_shape(d, None).is_err() {
            return fail(
                d.span(),
                "default-from-literals",
                "a default value is built from literals and module constants, because it is filled in where the function is called: compute anything else inside the function",
            );
        }
        self.apart(d, Some(t), false)?;
        Ok(Fill::Value(d))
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
            return host_rest(r.span);
        }
        for prm in &f.params.items {
            if let Some(d) = &prm.initializer {
                return fail(
                    d.span(),
                    "no-host-defaults",
                    "a declaration has no default value: write `?` for an argument that may be left out, and the host gives the rest its meaning",
                );
            }
        }
        Ok(())
    }

    pub(crate) fn note_defaults(&mut self, func: FuncId, ds: Vec<Fill<'s>>) {
        if !ds.iter().all(|d| matches!(d, Fill::Must)) {
            self.fills.of.insert(func, ds.into());
        }
    }

    pub(crate) fn fn_defaults(
        &mut self,
        code: Code<'s>,
        (ps, rest): (&[Ty], bool),
    ) -> C<Defaults<'s>> {
        for (p, t) in code.params().items.iter().zip(ps) {
            self.param_default(p, t)?;
        }
        Ok(self.fills_in(code, (ps.len(), rest)).into())
    }

    pub(crate) fn fills_of(&self, target: Target) -> Option<Defaults<'s>> {
        match target {
            Target::Func(f) => self.fills.of.get(&f).cloned(),
            Target::Host(h) => {
                let names = &self.hosts[h].names;
                let fill = |p: &ParamName| {
                    if p.optional {
                        Fill::Missing
                    } else {
                        Fill::Must
                    }
                };
                names
                    .iter()
                    .any(|p| p.optional)
                    .then(|| names.iter().map(fill).collect())
            }
        }
    }

    pub(crate) fn fills_named(&self, callee: &Expression<'s>) -> Option<Defaults<'s>> {
        let Expression::Identifier(id) = callee else {
            return None;
        };
        self.fills.local.get(&self.symbol(id)?).cloned()
    }

    pub(crate) fn filled(&mut self, d: Fill<'s>, t: &Ty, span: Span) -> C<Expr> {
        match d {
            Fill::Value(e) => self.expr_as(e, t),
            Fill::Missing => Ok(Expr::new(Kind::Null, t.clone(), span)),
            Fill::Must | Fill::Rest => unreachable!("every other argument is given"),
        }
    }
}

pub(crate) fn enough(fills: Option<&Defaults<'_>>, given: usize, want: usize) -> bool {
    let left = |ds: &Defaults<'_>| {
        let left = ds.get(given..want);
        left.is_some_and(|ds| !ds.iter().any(|d| matches!(d, Fill::Must)))
    };
    let more = given >= want && takes_rest(fills);
    given == want || more || given < want && fills.is_some_and(left)
}

pub(crate) fn host_rest<T>(span: Span) -> C<T> {
    fail(
        span,
        "plain-parameters",
        "the host passes and takes a fixed number of values: take a list, `xs: T[]`",
    )
}
