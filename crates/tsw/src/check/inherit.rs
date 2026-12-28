use std::rc::Rc;

use oxc_ast::ast::{
    CallExpression, Class, ClassElement, ClassHeritage, Expression, PropertyDefinition,
    PropertyKey, Statement, TSAccessibility,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Func, FuncId, Kind, Place, Shape, Stmt, StmtKind};
use crate::library::{ERRORS, PREFIX};
use crate::syntax::unparen;
use crate::types::{Fields, FnSig, GenericMethod, Method, Nil, Ro, Ty};
use crate::typetab::{ERROR_MESSAGE, ERROR_NAME, ERROR_SITE};

use super::accessors::{getter, setter};
use super::arrows::Given;
use super::class::{CtorParams, Members, constructor};
use super::decl::{Job, Work};
use super::field_types::{field_param, own_arrow};
use super::lends::Callee;
use super::resolve::Alias;
use super::rest::Args;
use super::{C, Check, Defaults, Fail, Fill, Frame, fail};

pub(crate) const ERROR: &str = "Error";
pub(crate) const JS_ERRORS: [&str; 4] = [
    "AggregateError",
    "EvalError",
    "ReferenceError",
    "SyntaxError",
];
const EXTENDS: &str = "no-extends";
const SUPER: &str = "super-once";

#[derive(Clone, Copy)]
pub(crate) struct Before<'s> {
    at: Span,
    class: &'s Class<'s>,
}

fn super_call<'s>(s: &'s Statement<'s>) -> Option<&'s CallExpression<'s>> {
    let Statement::ExpressionStatement(e) = s else {
        return None;
    };
    match unparen(&e.expression) {
        Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)) => Some(c),
        _ => None,
    }
}

fn set_field(this: Expr, i: usize, value: Expr) -> Stmt {
    let span = value.span;
    let kind = StmtKind::Set(Place::Field(this, i), value);
    Stmt { kind, span }
}

impl<'s> Check<'s> {
    pub(crate) fn add_error_class(&mut self) {
        let st = self.new_class(ERROR, Span::default());
        let class = self.t.structs[st].cls.expect("a class was made above");
        let mut f = Fields::default();
        f.push("message".to_owned(), Ty::Str, false, false);
        f.push("name".to_owned(), Ty::Str, false, false);
        f.push(
            "#site".to_owned(),
            Ty::Num(crate::types::Num::I32),
            false,
            false,
        );
        Rc::make_mut(&mut self.t.structs[st]).fill(f);
        let def = Rc::make_mut(&mut self.t.classes[class]);
        def.readonly = vec![false; 3];
        def.private = vec![false, false, true];
        def.owner = vec![class; 3];
        self.t.error = class;
        self.aliases
            .insert(ERROR, Alias::Made(Ty::Struct(st, Ro::Mut)));
    }

    pub(crate) fn note_errors(&mut self) {
        for name in ERRORS {
            let own = format!("{PREFIX}{name}");
            let Some(Alias::Made(ty)) = self.aliases.get(own.as_str()).cloned() else {
                continue;
            };
            if let Ty::Struct(st, _) = ty {
                name.clone_into(&mut Rc::make_mut(&mut self.t.structs[st]).name);
            }
            if self.free_name(name) {
                self.aliases.insert(name, Alias::Made(ty));
            }
        }
    }

    pub(crate) fn error_members(&mut self) {
        let used = self.scoping.root_unresolved_references();
        if !used.keys().any(|n| n.as_str() == ERROR) {
            return;
        }
        let class = self.t.error;
        let text = Ty::Null(Box::new(Ty::Str), Nil::Missing);
        let at = Span::default();
        let init = self.reserve(Rc::new(FnSig {
            params: vec![text.clone()],
            rest: false,
            ret: Ty::Void,
            asy: false,
        }));
        let me = self.class_ty(class);
        let this = || Expr::new(Kind::Local(0), me.clone(), at);
        let given = Expr::new(Kind::Local(1), text.clone(), at);
        let string = |s: &str| Expr::new(Kind::Str(s.to_owned()), Ty::Str, at);
        let message = Kind::OrElse(Box::new([given, string("")]));
        let int = Ty::Num(crate::types::Num::I32);
        let body = vec![
            set_field(this(), ERROR_MESSAGE, Expr::new(message, Ty::Str, at)),
            set_field(this(), ERROR_NAME, string(ERROR)),
            set_field(this(), ERROR_SITE, Expr::new(Kind::Int(0), int, at)),
        ];
        let local = |ty: &Ty| crate::ir::Local {
            ty: ty.clone(),
            cell: false,
        };
        self.done[init] = Some(Func {
            name: "Error.constructor".to_owned(),
            span: at,
            shape: Shape::Plain,
            locals: vec![local(&me), local(&text)],
            lams: vec![],
            params: vec![0, 1],
            ret: Ty::Void,
            asy: false,
            body,
        });
        self.made_with(class, init, vec![text], Some([Fill::Missing].into()), at);
    }

    pub(crate) fn class_ty(&self, class: usize) -> Ty {
        Ty::Struct(self.t.classes[class].st, Ro::Mut)
    }

    pub(crate) fn error_named(&self, name: &str) -> Option<usize> {
        match self.aliases.get(name) {
            Some(Alias::Made(t)) => self.t.error_class(t),
            _ => None,
        }
    }

    pub(crate) fn class_at_name(&self, name: &str) -> Option<usize> {
        self.t.structs[self.class_named(name)?].cls
    }

    pub(crate) fn made_with(
        &mut self,
        class: usize,
        init: FuncId,
        params: Vec<Ty>,
        fills: Option<Defaults<'s>>,
        span: Span,
    ) {
        let me = self.class_ty(class);
        let ctor = self.reserve(Rc::new(FnSig {
            params: params.clone(),
            rest: false,
            ret: me.clone(),
            asy: false,
        }));
        let mut locals = vec![me.clone()];
        locals.extend(params.iter().cloned());
        let all = locals.iter().enumerate();
        let args = all.map(|(i, t)| Expr::new(Kind::Local(i), t.clone(), span));
        let call = Expr::new(Kind::Call(init, args.collect()), Ty::Void, span);
        self.done[ctor] = Some(Func {
            name: format!("new {}", self.name(&me)),
            span,
            shape: Shape::Ctor { this: 0 },
            params: (1..locals.len()).collect(),
            locals: locals
                .into_iter()
                .map(|ty| crate::ir::Local { ty, cell: false })
                .collect(),
            lams: vec![],
            ret: me,
            asy: false,
            body: vec![Stmt {
                kind: StmtKind::Expr(call),
                span,
            }],
        });
        if let Some(ds) = fills {
            self.fills.of.insert(ctor, ds);
        }
        let def = Rc::make_mut(&mut self.t.classes[class]);
        def.init = Some(init);
        def.ctor = ctor;
        def.ctor_params = params;
    }

    pub(crate) fn base_of(&self, class: usize, h: &'s ClassHeritage<'s>) -> C<usize> {
        let at = h.expression.span();
        let named = match unparen(&h.expression) {
            Expression::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        };
        let base = named.and_then(|n| match self.aliases.get(n) {
            Some(Alias::Made(t)) => self.t.class_of(t),
            _ => None,
        });
        let below = base.is_some_and(|b| b >= class);
        if below {
            return fail(
                at,
                EXTENDS,
                "a class extends one that is declared above it: move that class up",
            );
        }
        match base.filter(|b| self.t.derives(*b, self.t.error)) {
            Some(b) if self.t.classes[b].closed => fail(
                at,
                EXTENDS,
                format!(
                    "the constructor of {} is private, so no other class extends it",
                    self.name(&self.class_ty(b))
                ),
            ),
            Some(b) if h.type_arguments.is_none() => Ok(b),
            _ => fail(
                at,
                EXTENDS,
                "a class extends only `Error` or a class made from it: keep the other object in a field, or write what the two share as an `interface` that each `implements`",
            ),
        }
    }

    pub(crate) fn members_of(&self, base: usize) -> Members {
        let def = &self.t.classes[base];
        let from = &self.t.structs[def.st];
        let fields = Fields {
            shape: from.shape,
            all: from.fields.clone(),
            ro: def.readonly.clone(),
            opt: from.opt.clone(),
            known: vec![],
        };
        Members {
            fields,
            private: def.private.clone(),
            owner: def.owner.clone(),
        }
    }

    pub(crate) fn field_again(
        &mut self,
        (c, p): (&'s Class<'s>, &'s PropertyDefinition<'s>),
        fields: &Fields,
        i: usize,
        private: bool,
    ) -> C<()> {
        let (name, ty) = &fields.all[i];
        if private || p.accessibility == Some(TSAccessibility::Private) {
            return fail(
                p.span,
                EXTENDS,
                format!(
                    "the class it extends has `{name}` too: a private field needs a name of its own"
                ),
            );
        }
        let given = field_param(c, p);
        let own = match (&p.type_annotation, given) {
            (Some(ta), _) => Some(self.resolve(&ta.type_annotation)?),
            (None, Some(prm)) => Some(self.param_type(prm)?),
            (None, None) => None,
        };
        if *ty == Ty::Void && (own.is_some() || fields.ro[i]) {
            return fail(
                p.span,
                "write-types",
                format!(
                    "`{name}` takes its type from its value in the class it extends: write its type there"
                ),
            );
        }
        if own.is_some_and(|t| t != *ty) || p.optional {
            return fail(
                p.span,
                EXTENDS,
                format!(
                    "`{name}` is {} in the class it extends, and it keeps that type",
                    self.name(ty)
                ),
            );
        }
        if p.value.is_none() && given.is_none() {
            return fail(
                p.span,
                "field-needs-value",
                format!(
                    "the class it extends has `{name}` already: give it a value here, or drop this line"
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn error_ctor(&mut self, ci: usize, c: &'s Class<'s>, own: Option<CtorParams<'s>>) {
        let (params, fills) = match own {
            Some((params, ds)) => (params, Some(ds.into())),
            None => self.base_fills(ci),
        };
        let init = self.reserve(Rc::new(FnSig {
            params: params.clone(),
            rest: false,
            ret: Ty::Void,
            asy: false,
        }));
        let (gcx, work) = (self.gcx.clone(), Work::Init { class: ci, c });
        self.jobs.push(Job {
            func: init,
            gcx,
            work,
            ran: false,
        });
        self.made_with(ci, init, params, fills, c.span);
    }

    pub(crate) fn method_of(&self, class: usize, name: &str) -> Option<(usize, &Method)> {
        self.t.bases(class).find_map(|c| {
            let ms = &self.t.classes[c].methods;
            ms.iter().find(|m| m.name == name).map(|m| (c, m))
        })
    }

    pub(crate) fn generic_of(&self, class: usize, name: &str) -> Option<(usize, &GenericMethod)> {
        self.t.bases(class).find_map(|c| {
            let all = &self.t.classes[c].generics;
            all.iter().find(|m| m.name == name).map(|m| (c, m))
        })
    }

    fn member_of_base(&self, base: usize, name: &str) -> Option<usize> {
        [name.to_owned(), getter(name), setter(name)]
            .iter()
            .find_map(|n| self.method_of(base, n))
            .map(|(c, _)| c)
            .or_else(|| self.generic_of(base, name).map(|(c, _)| c))
    }

    pub(crate) fn base_fills(&self, class: usize) -> (Vec<Ty>, Option<Defaults<'s>>) {
        let base = self.t.classes[class].base.expect("the class has a base");
        let def = &self.t.classes[base];
        (
            def.ctor_params.clone(),
            self.fills.of.get(&def.ctor).cloned(),
        )
    }

    fn me(&self, span: Span) -> Expr {
        let id = self.fr().this.expect("a constructor has `this`");
        Expr::new(Kind::Local(id), self.local_ty(id).clone(), span)
    }

    fn init_call(&self, args: Vec<Expr>, span: Span) -> Stmt {
        let class = self.fr().class.expect("a constructor has a class");
        let base = self.t.classes[class].base.expect("the class has a base");
        let init = self.t.classes[base].init.expect("a base has an init");
        let args = std::iter::once(self.me(span)).chain(args).collect();
        let x = Expr::new(Kind::Call(init, args), Ty::Void, span);
        Stmt {
            kind: StmtKind::Expr(x),
            span,
        }
    }

    pub(crate) fn super_call(&mut self, c: &'s CallExpression<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let Some(Before { class, .. }) = self.fr().before.filter(|b| b.at == c.span) else {
            return fail(
                c.span,
                SUPER,
                "`super(...)` is called once, as a statement of its own in the constructor of a class with `extends`, not inside another statement",
            );
        };
        let ci = self.fr().class.expect("a constructor has a class");
        let args = Args::of(&c.arguments);
        let (params, fills) = self.base_fills(ci);
        let to = Callee::value("`super`", fills.as_ref(), &params);
        let args = self.arguments(&to, &args, vec![], c.span);
        self.f().before = None;
        let args = self.told(args).map_or(vec![], |args| args.values);
        out.push(self.init_call(args, c.span));
        self.first_values(ci, class, out);
        Ok(())
    }

    pub(crate) fn nothing_set(&mut self, ci: usize) -> Vec<usize> {
        let st = self.t.classes[ci].st;
        let own = |i: &usize| self.t.classes[ci].owner[*i] == ci;
        let fields = &self.t.structs[st].fields;
        let own = (0..fields.len()).filter(own);
        let (out, must): (Vec<_>, Vec<_>) = own.partition(|i| self.t.left_out(st, *i));
        let names = must.iter().map(|i| fields[*i].0.clone());
        let names = names.collect();
        self.f().flow.unset(names);
        out
    }

    pub(crate) fn first_values(&mut self, ci: usize, c: &'s Class<'s>, body: &mut Vec<Stmt>) {
        let st = self.t.classes[ci].st;
        let fields = self.t.fields(st).to_vec();
        for i in self.nothing_set(ci) {
            let none = Expr::new(Kind::Null, fields[i].1.clone(), c.span);
            body.push(set_field(self.me(c.span), i, none));
        }
        for el in &c.body.body {
            if let ClassElement::PropertyDefinition(p) = el
                && let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value)
                && let Some(i) = fields.iter().position(|(n, _)| n == k.name.as_str())
            {
                self.f().value_of = own_arrow(v).map(|f| (f.span.start, k.name.as_str()));
                let r = match &fields[i].1 {
                    Ty::Void => Err(Fail::Told),
                    ty => self.expr_as(v, ty),
                };
                self.f().value_of = None;
                if let Some(value) = self.told(r) {
                    let span = p.span;
                    let kind = StmtKind::Set(Place::Field(self.me(span), i), value);
                    body.push(Stmt { kind, span });
                }
                self.f().flow.set_field(&fields[i].0);
            }
        }
    }

    pub(crate) fn init(&mut self, ci: usize, c: &'s Class<'s>, sig: &FnSig) -> Func {
        let mut fr = Frame::new();
        fr.class = Some(ci);
        fr.ctor = true;
        self.frames.push(fr);
        let this = self.new_local(self.class_ty(ci));
        self.f().this = Some(this);
        let failed = self.failed;
        let mut params = vec![this];
        let mut body = vec![];
        if let Some(m) = constructor(c) {
            let given: Vec<Given<'s>> = sig.params.iter().cloned().map(Given::bare).collect();
            let ss = m.value.body.as_ref().map_or(&[][..], |b| &b.statements);
            let at = ss.iter().find_map(super_call);
            self.f().before = Some(Before {
                at: at.map_or(c.span, |c| c.span),
                class: c,
            });
            let (named, first) = self.bind_given(&m.value.params, &given);
            params.extend(named);
            body.extend(first);
            let r = match at {
                Some(_) => self.fn_body(ss, Some(&Ty::Void), c.span),
                None => fail(
                    m.span,
                    SUPER,
                    "the constructor of a class with `extends` calls `super(...)`, as a statement of its own, before it uses `this`",
                ),
            };
            body.extend(self.told(r).map_or_else(Vec::new, |r| r.0));
        } else {
            let mut args = vec![];
            for t in &sig.params {
                let id = self.new_local(t.clone());
                params.push(id);
                args.push(Expr::new(Kind::Local(id), t.clone(), c.span));
            }
            body.push(self.init_call(args, c.span));
            self.first_values(ci, c, &mut body);
        }
        if self.failed == failed {
            let r = self.all_set(c);
            self.told(r);
        }
        let fr = self.frames.pop().expect("the frame pushed above");
        Func {
            name: format!("{}.constructor", self.name(&self.class_ty(ci))),
            span: c.span,
            shape: Shape::Plain,
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret: Ty::Void,
            asy: false,
            body,
        }
    }

    pub(crate) fn not_overriding(&self, ci: usize, name: &str, span: Span) -> C<()> {
        let Some(base) = self.t.classes[ci].base else {
            return Ok(());
        };
        let st = self.t.classes[base].st;
        if self.member_of_base(base, name).is_none() && self.t.field_named(st, name).is_none() {
            return Ok(());
        }
        fail(
            span,
            EXTENDS,
            format!(
                "{} already has `{name}`, and a method cannot take its place: give this one another name",
                self.name(&self.class_ty(base))
            ),
        )
    }

    pub(crate) fn fields_beside_methods(&self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let Some(base) = self.t.classes[ci].base else {
            return Ok(());
        };
        for el in &c.body.body {
            if let ClassElement::PropertyDefinition(p) = el
                && let PropertyKey::StaticIdentifier(k) = &p.key
                && let Some(from) = self.member_of_base(base, k.name.as_str())
            {
                return fail(
                    p.span,
                    EXTENDS,
                    format!(
                        "{} already has a method `{}`: give this field another name",
                        self.name(&self.class_ty(from)),
                        k.name
                    ),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn after_super(&self, span: Span) -> C<()> {
        if self.frames.iter().any(|f| f.before.is_some()) {
            return fail(
                span,
                SUPER,
                "`this` is there only after `super(...)`: call `super` first",
            );
        }
        Ok(())
    }
}
