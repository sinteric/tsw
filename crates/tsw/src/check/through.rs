use std::collections::HashSet;
use std::rc::Rc;

use oxc_ast::ast::{CallExpression, Class, Expression, StaticMemberExpression, TSTypeName};
use oxc_span::Span;

use crate::ir::{Expr, Func, FuncId, Kind, Local, Shape, Stmt, StmtKind, Wait};
use crate::syntax::unparen;
use crate::types::{FnSig, Ro, Ty};

use super::generators::LIKE;
use super::lends::Callee;
use super::reading::Gives;
use super::rest::Args;
use super::{C, Check, fail, fail_fix};

pub(crate) const IMPLEMENTS: &str = "implements-fits";
const NOWHERE: Span = Span::new(u32::MAX, u32::MAX);
const ON: usize = 0;

pub(crate) struct Through {
    on: Ty,
    name: String,
    field: usize,
    sig: usize,
    read: Option<Span>,
    pub(crate) func: FuncId,
}

fn local(id: usize, ty: &Ty) -> Expr {
    Expr::new(Kind::Local(id), ty.clone(), NOWHERE)
}

fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        span: NOWHERE,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn asked_method(&mut self, ot: &Ty, name: &str, span: Span) -> Option<usize> {
        let all = self.t.members(ot);
        let has = |st: &usize| {
            let at = self.t.field_named(*st, name);
            at.is_some_and(|i| matches!(self.t.field(*st, i).1, Ty::Method(_)))
        };
        if matches!(ot, Ty::Null(..)) || all.is_empty() || !all.iter().all(has) {
            return None;
        }
        match self.field(ot, name, span) {
            Ok((_, Ty::Method(k))) => Some(k),
            _ => None,
        }
    }

    pub(crate) fn asked_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        (on, k): (Expr, usize),
        args: &Args<'s>,
    ) -> C<(FuncId, Vec<Expr>, Rc<FnSig>)> {
        let name = m.property.name.as_str();
        let mut sig = Rc::clone(&self.t.fns[k]);
        let func = self.through(&on.ty, name, m.span)?;
        if on.ty.readonly() && self.read_through((func, &on.ty), m.span)? {
            let ret = sig.ret.deep();
            sig = Rc::new(FnSig {
                ret,
                ..(*sig).clone()
            });
        }
        let shown = format!("`{name}`");
        let fills = sig.fills();
        let to = Callee::value(&shown, fills.as_ref(), &sig.params);
        let rest = self.arguments(&to, args, vec![], c.span)?;
        let out = std::iter::once(on).chain(rest.values).collect();
        Ok((func, out, sig))
    }

    pub(crate) fn method_of_type(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        (on, k): (Expr, usize),
        args: &Args<'s>,
    ) -> C<Expr> {
        if self.t.fns[k].asy {
            let shown = match unparen(&m.object) {
                Expression::Identifier(id) => id.name.as_str(),
                _ => "x",
            };
            let shown = format!("{shown}.{}", m.property.name);
            return self.unawaited(c.span, &shown, true);
        }
        let (func, out, sig) = self.asked_call(c, m, (on, k), args)?;
        Ok(Expr::new(Kind::Call(func, out), sig.ret.clone(), c.span))
    }

    pub(crate) fn through(&mut self, on: &Ty, name: &str, span: Span) -> C<FuncId> {
        let on = on.plain();
        let made = self.through.iter().find(|t| t.on == on && t.name == name);
        if let Some(made) = made {
            return Ok(made.func);
        }
        let (field, Ty::Method(sig)) = self.field(&on, name, span)? else {
            unreachable!("the type asks for a method")
        };
        let own = &self.t.fns[sig];
        let params = std::iter::once(&on).chain(&own.params).cloned().collect();
        let func = self.reserve(Rc::new(FnSig {
            params,
            rest: own.rest,
            ret: own.ret.clone(),
            asy: own.asy,
        }));
        self.through.push(Through {
            on,
            name: name.to_owned(),
            field,
            sig,
            read: None,
            func,
        });
        Ok(func)
    }

    fn holds_parts_of(&self, on: &Ty, ret: &Ty) -> bool {
        let mut parts = HashSet::new();
        self.parts_of(on, &mut parts);
        self.holds_parts(ret, &parts)
    }

    pub(crate) fn read_through(&mut self, (func, on): (FuncId, &Ty), span: Span) -> C<bool> {
        let at = self.through.iter().position(|t| t.func == func);
        let at = at.expect("the call was just made");
        let ret = self.sigs[func].ret.clone();
        let deep = self.holds_parts_of(on, &ret);
        for (class, own) in self.makers(&self.through[at]) {
            let name = self.t.structs[self.t.classes[class].st].name.clone();
            let shown = format!("`{}` of {name}", self.through[at].name);
            let gives = self.read_method((own, &shown), on, span)?;
            if gives != Gives::Written && !deep && ret.deep() != ret {
                return self.gives_a_part(&shown, span);
            }
        }
        self.through[at].read.get_or_insert(span);
        Ok(deep)
    }

    fn gives_a_part<T>(&self, shown: &str, span: Span) -> C<T> {
        fail(
            span,
            "readonly-no-change",
            format!(
                "{shown} gives a part of the object, which is readonly here: copy the object first, or give its result a readonly type where the method is declared"
            ),
        )
    }

    pub(crate) fn fill_through(&mut self) {
        self.read_by_all();
        for t in std::mem::take(&mut self.through) {
            let func = self.through_func(&t);
            self.done[t.func] = Some(func);
            self.passes.insert(t.func);
        }
    }

    fn read_by_all(&mut self) {
        for at in 0..self.through.len() {
            let t = &self.through[at];
            let Some(span) = t.read else { continue };
            let on = (t.func, t.on.deep());
            let r = loop {
                let r = self.read_through((on.0, &on.1), span);
                let needs = std::mem::take(&mut self.needs);
                let jobs = needs.iter().filter_map(|f| self.open.get(f).copied());
                let jobs: Vec<usize> = jobs.collect();
                if r.is_ok() || jobs.is_empty() {
                    break r;
                }
                for job in jobs {
                    self.run_with_needs(job);
                }
            };
            self.told(r);
        }
    }

    fn through_func(&self, t: &Through) -> Func {
        let sig = &self.sigs[t.func];
        let plain = |ty: &Ty| Local {
            ty: ty.clone(),
            cell: false,
        };
        let locals: Vec<Local> = sig.params.iter().map(plain).collect();
        let given = |to: &[Ty]| -> Vec<Expr> {
            let all = to.iter().enumerate().map(|(i, ty)| {
                let own = local(ON + 1 + i, &sig.params[ON + 1 + i]);
                self.convert(own, ty)
            });
            all.collect()
        };
        let mut body = vec![];
        for (class, func) in self.makers(t) {
            let me = Ty::Struct(self.t.classes[class].st, Ro::Mut);
            let is = Kind::IsA(Box::new(local(ON, &t.on)), class);
            let on = Kind::Narrow(Box::new(local(ON, &t.on)), false);
            let own = &self.sigs[func];
            let mut args = vec![Expr::new(on, me, NOWHERE)];
            args.extend(given(&own.params));
            let calls = self.passed_on(sig, (&own.ret, Wait::Call(func, args)));
            let is = Expr::new(is, Ty::Bool, NOWHERE);
            body.push(stmt(StmtKind::If(is, calls, vec![])));
        }
        let field = Kind::Field(Box::new(local(ON, &t.on)), t.field);
        let field = Expr::new(field, Ty::Method(t.sig), NOWHERE);
        let field = Expr::new(Kind::Fit(Box::new(field)), Ty::Fn(t.sig), NOWHERE);
        let args = given(&self.t.fns[t.sig].params);
        body.extend(self.passed_on(sig, (&sig.ret, Wait::Value(field, args))));
        Func {
            name: t.name.clone(),
            span: NOWHERE,
            shape: Shape::Through,
            params: (0..sig.params.len()).collect(),
            locals,
            lams: vec![],
            ret: sig.ret.clone(),
            asy: sig.asy,
            body,
        }
    }

    fn makers(&self, t: &Through) -> Vec<(usize, FuncId)> {
        let fits = |c: usize| {
            let own = Ty::Struct(self.t.classes[c].st, Ro::Mut);
            self.t.assignable(&own, &t.on)
        };
        let all = 0..self.t.classes.len();
        all.filter(|c| fits(*c) && !self.t.classes[*c].base.is_some_and(fits))
            .filter_map(|c| Some((c, self.t.class_method(c, &t.name)?.func)))
            .collect()
    }

    fn passed_on(&self, sig: &FnSig, (ret, call): (&Ty, Wait)) -> Vec<Stmt> {
        let gives = sig.ret != Ty::Void;
        let kind = match call {
            call if sig.asy => Kind::Await(Box::new(call)),
            Wait::Call(f, args) => Kind::Call(f, args),
            Wait::Value(f, args) => Kind::CallValue(Box::new(f), args),
            Wait::Yield(_) | Wait::All(_) | Wait::Group(_) => {
                unreachable!("a method is one call")
            }
            Wait::Host(..) => unreachable!("a method is of the program"),
        };
        let x = Expr::new(kind, ret.clone(), NOWHERE);
        if gives {
            return vec![stmt(StmtKind::Return(Some(self.convert(x, &sig.ret))))];
        }
        vec![stmt(StmtKind::Expr(x)), stmt(StmtKind::Return(None))]
    }

    fn walk_implemented<T>(&self, c: &Class<'_>, span: Span) -> C<T> {
        let before = self.text(Span::new(c.span.start, span.start));
        let alone = (c.implements.len() == 1).then(|| before.trim_end());
        let word = alone.and_then(|all| all.strip_suffix("implements"));
        let from = word.map(|all| c.span.start + all.trim_end().len() as u32);
        fail_fix(
            span,
            IMPLEMENTS,
            "a loop goes over an object by the `*[Symbol.iterator]()` of its class, which needs no more than that: leave this out",
            from.map(|start| (Span::new(start, span.end), String::new())),
        )
    }

    pub(crate) fn implemented(&mut self, class: usize, c: &'s Class<'s>) -> C<()> {
        for i in &c.implements {
            let TSTypeName::IdentifierReference(id) = &i.expression else {
                return fail(i.span, "known-type-form", "a class implements a type name");
            };
            if LIKE.contains(&id.name.as_str()) && self.free_name(&id.name) {
                return self.walk_implemented(c, i.span);
            }
            let args = i.type_arguments.as_deref();
            let t = self.named_type(id.name.as_str(), args, i.span)?;
            let st = match &t {
                Ty::Struct(st, Ro::Mut) => Some(*st),
                _ => None,
            };
            if !st.is_some_and(|st| self.t.plain_struct(st)) {
                return fail(
                    i.span,
                    IMPLEMENTS,
                    format!(
                        "a class implements an object type, and {} is not one",
                        self.name(&t)
                    ),
                );
            }
            let def = Rc::make_mut(&mut self.t.classes[class]);
            def.fits.push((t, i.span));
        }
        Ok(())
    }

    pub(crate) fn all_implemented(&mut self) {
        for class in 0..self.t.classes.len() {
            let def = Rc::clone(&self.t.classes[class]);
            let own = Ty::Struct(def.st, Ro::Mut);
            for (t, span) in &def.fits {
                if self.t.assignable(&own, t) {
                    continue;
                }
                let why = self.why_not(&own, t).unwrap_or_default();
                let (own, t) = (self.name(&own), self.name(t));
                let r = fail::<()>(*span, IMPLEMENTS, format!("{own} does not fit {t}{why}"));
                self.told(r);
            }
        }
    }
}
