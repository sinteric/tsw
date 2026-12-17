use std::rc::Rc;

use oxc_ast::ast::{Expression, FormalParameter, Function};
use oxc_span::{GetSpan, Span};

use crate::cx::Cx;
use crate::types::Ty;
use crate::{R, err, err_rule, err_rule_fix};

impl<'s> Cx<'s> {
    pub(crate) fn param_default(
        &mut self,
        f: &'s Function<'s>,
        prm: &'s FormalParameter<'s>,
        t: &Ty,
    ) -> R<Option<&'s Expression<'s>>> {
        if prm.optional {
            return self.optional_param(prm);
        }
        let Some(d) = &prm.initializer else {
            return Ok(None);
        };
        if f.r#async {
            return err_rule(
                d.span(),
                "async-takes-every-argument",
                "an async function takes every argument: drop the default and pass the value at each call",
            );
        }
        if self.const_shape(d, "").is_err() {
            return err_rule(
                d.span(),
                "default-from-literals",
                "a default value is built from literals and module constants, because it is filled in where the function is called: compute anything else inside the function",
            );
        }
        self.apart(d, Some(t), false)?;
        Ok(Some(d))
    }

    pub(crate) fn host_params(&self, f: &'s Function<'s>) -> R<()> {
        if let Some(t) = &f.this_param {
            return err(t.span, "`this` parameters are not supported");
        }
        if let Some(r) = &f.params.rest {
            return err(r.span, "rest parameters are not supported");
        }
        for prm in &f.params.items {
            if prm.optional {
                return err(
                    prm.span,
                    "a host function takes every argument: drop `?`, and take `T | null` for a value that may be missing",
                );
            }
            if let Some(d) = &prm.initializer {
                return err(
                    d.span(),
                    "a host function takes every argument: drop the default and pass the value at each call",
                );
            }
        }
        Ok(())
    }

    fn optional_param<T>(&self, prm: &'s FormalParameter<'s>) -> R<T> {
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
        err_rule_fix(
            prm.span,
            "optional-parameter",
            "`?` leaves a parameter `undefined`, which tsw does not have: give it a default, `x: T | null = null`",
            fix,
        )
    }

    pub(crate) fn note_defaults(&mut self, fid: u32, ds: Vec<Option<&'s Expression<'s>>>) {
        if ds.iter().any(Option::is_some) {
            Rc::make_mut(&mut self.defaults).insert(fid, ds);
        }
    }

    pub(crate) fn args_fit(&self, fid: Option<u32>, given: usize, want: usize) -> bool {
        given == want
            || (given < want
                && fid
                    .and_then(|k| (*self.defaults).get(&k))
                    .is_some_and(|ds| ds[given..].iter().all(Option::is_some)))
    }

    pub(crate) fn fill_defaults(
        &mut self,
        fid: Option<u32>,
        given: usize,
        ps: &[Ty],
        span: Span,
    ) -> R<()> {
        if given >= ps.len() {
            return Ok(());
        }
        let Some(ds) = fid.and_then(|k| (*self.defaults).get(&k)).cloned() else {
            return err(span, "a missing argument has no default");
        };
        for (d, p) in ds[given..].iter().zip(&ps[given..]) {
            let Some(d) = d else {
                return err(span, "a missing argument has no default");
            };
            let scopes = std::mem::replace(&mut self.scopes, vec![Default::default()]);
            let r = self.expr_as(d, p);
            self.scopes = scopes;
            r?;
        }
        Ok(())
    }
}
