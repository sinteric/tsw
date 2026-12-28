use std::collections::HashMap;

use oxc_ast::ast::{
    ArrowFunctionExpression, Expression, Function, IdentifierReference, TSType, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use oxc_syntax::scope::ScopeFlags;

use crate::compiler::rule_error;
use crate::ir::{Expr, FuncId};
use crate::types::Ty;
use crate::{CompileError, widenings};

use super::consts::ConstDef;
use super::decl::Work;
use super::infer::Code;
use super::{C, Check, Fail, fail};

pub(crate) const NO_HOST: &str = "constants-without-host";

pub(crate) fn asked_early(span: Span) -> CompileError {
    rule_error(
        span,
        "write-types",
        "a type above asks for the type of this constant before the function that it calls is known: write the type of the constant",
    )
}

#[derive(Default)]
pub(super) struct Tops<'s> {
    pub(super) class_from: HashMap<&'s str, u32>,
    pub(super) top_from: HashMap<u32, u32>,
    pub(super) promised: HashMap<u32, FuncId>,
    pub(super) consts_known: bool,
}

#[derive(Default)]
struct Direct(Vec<(String, Span)>);

impl<'a> Visit<'a> for Direct {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.0.push((it.name.to_string(), it.span));
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
}

fn can_hold(ty: &Ty, x: &Expr) -> C<()> {
    match ty.there() {
        Ty::Void | Ty::Never => fail(
            x.span,
            "constants-with-a-value",
            "a constant needs a value, and this gives none",
        ),
        Ty::NullLit => fail(
            x.span,
            "null-with-a-type",
            "`null` needs a type: `const X: T | null = null`",
        ),
        Ty::Res(_) => fail(
            x.span,
            NO_HOST,
            "this comes from the host, and a constant is worked out while the program compiles, without the host: ask for it inside a function",
        ),
        _ => Ok(()),
    }
}

#[derive(Default)]
pub(crate) struct Everywhere<'s>(Vec<&'s str>);

impl<'s> Everywhere<'s> {
    fn visit_code(&mut self, code: Code<'s>) {
        match code {
            Code::Fn(f) => self.visit_function(f, ScopeFlags::Function),
            Code::Arrow(f, _) | Code::Passed(f, _) => self.visit_arrow_function_expression(f),
        }
    }
}

impl<'s> Visit<'s> for Everywhere<'s> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'s>) {
        self.0.push(it.name.as_str());
    }
}

impl<'s> Check<'s> {
    pub(crate) fn computed(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        name: &'s str,
        init: &'s Expression<'s>,
        want: Option<Ty>,
    ) -> C<ConstDef<'s>> {
        self.all_above(d, name, init)?;
        let (frame, x) = self.apart(init, want.as_ref(), false)?;
        let written = want.is_some();
        let ty = want.unwrap_or_else(|| x.ty.clone().value());
        can_hold(&ty, &x)?;
        widenings::in_expr(&self.t, &x, &mut self.widenings);
        let promised = self.tops.promised.get(&d.span.start).copied();
        let func = promised.unwrap_or_else(|| self.held_place(&ty.deep()));
        self.fill_held(func, (name, d.span), (frame, x), ty.deep());
        Ok(ConstDef {
            init,
            ty,
            written,
            known: None,
            held: Some(func),
            computed: true,
        })
    }

    pub(crate) fn promise(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        span: Span,
        name: &'s str,
    ) -> C<()> {
        let (Some(init), Some(ta)) = (&d.init, &d.type_annotation) else {
            return Ok(());
        };
        if !self.fns_known {
            return Ok(());
        }
        self.free_for_const(name, span)?;
        let ty = self.resolve(&ta.type_annotation)?;
        let held = self.held_place(&ty.deep());
        self.tops.promised.insert(d.span.start, held);
        self.const_names.insert(name, self.consts.len());
        self.consts.push(Some(ConstDef {
            init,
            ty,
            written: true,
            known: None,
            held: Some(held),
            computed: true,
        }));
        Ok(())
    }

    pub(crate) fn constants_first(&mut self, look: impl FnOnce(&mut Everywhere<'s>)) {
        let mut all = Everywhere::default();
        look(&mut all);
        for n in all.0 {
            let Some(d) = self.const_decls.get(n).copied() else {
                continue;
            };
            let begun = self.defining.iter().any(|x| std::ptr::eq(*x, d));
            if !begun && !self.const_names.contains_key(n) {
                let r = self.module_const(d);
                self.told(r);
            }
        }
    }

    pub(crate) fn constants_of_job(&mut self, at: usize) {
        let work = self.jobs[at].work.clone();
        self.constants_first(|all| match work {
            Work::Body { code, .. } => all.visit_code(code),
            Work::Value(l) => all.visit_code(l.code),
            Work::Ctor { c, .. } | Work::Init { c, .. } | Work::Fields { c, .. } => {
                all.visit_class(c);
            }
            Work::Field { p, .. } => all.visit_property_definition(p),
            Work::Json(_) => {}
        });
    }

    fn all_above(
        &self,
        d: &'s VariableDeclarator<'s>,
        name: &str,
        init: &'s Expression<'s>,
    ) -> C<()> {
        let mut direct = Direct::default();
        direct.visit_expression(init);
        for (n, span) in &direct.0 {
            if n == name {
                return fail(*span, "constants-above", format!("`{n}` cannot use itself"));
            }
            let below = |at: u32| at > d.span.start && at < self.library_from;
            if self.starts_at(n).is_some_and(below) {
                return fail(
                    *span,
                    "constants-above",
                    format!(
                        "`{n}` is declared further down: a constant uses only what is declared above it, and functions written with `function`"
                    ),
                );
            }
        }
        Ok(())
    }

    fn starts_at(&self, name: &str) -> Option<u32> {
        let constant = self.const_decls.get(name).map(|d| d.span.start);
        let function = || self.fn_from.get(name).copied().flatten();
        constant
            .or_else(function)
            .or_else(|| self.tops.class_from.get(name).copied())
    }

    pub(crate) fn on_its_own<T>(&mut self, f: impl FnOnce(&mut Self) -> C<T>) -> C<T> {
        let frames = std::mem::take(&mut self.frames);
        let gcx = std::mem::take(&mut self.gcx);
        let heads = std::mem::take(&mut self.heads);
        let held = std::mem::take(&mut self.held);
        let refused = std::mem::take(&mut self.refused_loops);
        let needs = std::mem::take(&mut self.needs);
        let widened = std::mem::take(&mut self.widened);
        let slot = self.slot.take();
        let places = self.places.take();
        let counts = std::mem::take(&mut self.counts_in);
        let reading = std::mem::take(&mut self.readers.reading);
        let asking = std::mem::take(&mut self.asking);
        let in_const = std::mem::take(&mut self.in_const);
        let r = match f(self) {
            Err(e @ Fail::At(_)) => {
                self.tell(e);
                Err(Fail::Told)
            }
            r => r,
        };
        self.frames = frames;
        self.gcx = gcx;
        self.heads = heads;
        self.held = held;
        self.refused_loops = refused;
        self.needs = needs;
        let marks = std::mem::replace(&mut self.widened, widened);
        self.again |= !marks.is_empty();
        self.wide.extend(marks);
        self.slot = slot;
        self.places = places;
        self.counts_in = counts;
        self.readers.reading = reading;
        self.asking = asking;
        self.in_const = in_const;
        r
    }

    pub(crate) fn starts(&self) -> HashMap<FuncId, u32> {
        self.jobs
            .iter()
            .filter(|job| !matches!(job.work, Work::Value(_)))
            .filter_map(|job| {
                let at = self.tops.top_from.get(&job.code_span()?.start)?;
                Some((job.func, *at))
            })
            .collect()
    }
}
