use std::rc::Rc;

use oxc_ast::ast::{
    Class, ClassElement, MethodDefinition, MethodDefinitionKind, MethodDefinitionType,
    PropertyDefinitionType, PropertyKey, TSAccessibility,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Func, Host, Kind, Place, Shape, Stmt, StmtKind};
use crate::types::{Fields, FnSig, Method, Ro, Ty};

use super::arrows::Given;
use super::decl::{Job, Work};
use super::infer::Code;
use super::{C, Check, Fill, Frame, fail};

type CtorParams<'s> = (Vec<Ty>, Vec<Fill<'s>>);

fn constructor<'s>(c: &'s Class<'s>) -> Option<&'s MethodDefinition<'s>> {
    c.body.body.iter().find_map(|el| match el {
        ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
            Some(&**m)
        }
        _ => None,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn class_checks(&self, c: &'s Class<'s>) -> C<&'s str> {
        let Some(id) = &c.id else {
            return fail(c.span, "valid-syntax", "class needs a name");
        };
        if c.heritage.is_some() {
            return fail(
                c.span,
                "no-extends",
                "class inheritance (`extends`) is not supported: keep the other object in a field, or use a union with `kind`",
            );
        }
        if !c.implements.is_empty() {
            return fail(
                c.span,
                "no-implements",
                "`implements` is not supported: a class is checked by its own fields and methods",
            );
        }
        if c.r#abstract {
            return fail(
                c.span,
                "no-abstract",
                "abstract classes are not supported (there is no inheritance)",
            );
        }
        if !c.decorators.is_empty() {
            return fail(c.span, "plain-members", "decorators are not supported");
        }
        Ok(id.name.as_str())
    }

    pub(crate) fn class_fields(&mut self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let st = self.t.classes[ci].st;
        let mut fields = Fields::default();
        let mut pv = vec![];
        for el in &c.body.body {
            match el {
                ClassElement::PropertyDefinition(p) => {
                    let PropertyKey::StaticIdentifier(k) = &p.key else {
                        return fail(
                            p.span,
                            "no-hash-private",
                            "field names must be plain identifiers (no `#private`, no computed names)",
                        );
                    };
                    if p.r#static {
                        return fail(
                            p.span,
                            "no-static",
                            "static fields are not supported: for a fixed value write a module constant, `const START: i64 = 0;`; anything that changes is not kept between calls",
                        );
                    }
                    if p.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition
                        || p.r#override
                    {
                        return fail(
                            p.span,
                            "no-extends",
                            "abstract/override fields need inheritance, which is not supported",
                        );
                    }
                    if p.definite {
                        return fail(
                            p.span,
                            "field-needs-value",
                            "`!:` is not allowed: give the field a value",
                        );
                    }
                    if p.declare || !p.decorators.is_empty() {
                        return fail(
                            p.span,
                            "plain-members",
                            "declare/decorated fields are not supported",
                        );
                    }
                    if matches!(p.accessibility, Some(TSAccessibility::Protected)) {
                        return fail(
                            p.span,
                            "plain-members",
                            "`protected` needs inheritance, which is not supported: use `private`",
                        );
                    }
                    let Some(ta) = &p.type_annotation else {
                        return fail(
                            p.span,
                            "write-types",
                            "a class field needs a type: `name: T`",
                        );
                    };
                    let t = self.resolve(&ta.type_annotation)?;
                    let n = k.name.to_string();
                    let t = if p.optional {
                        self.left_out(t, &n, p.span)?
                    } else {
                        t
                    };
                    if fields.find(&n).is_some() {
                        return fail(p.span, "one-definition", format!("duplicate field `{n}`"));
                    }
                    fields.push(n, t, p.readonly, p.optional);
                    pv.push(matches!(p.accessibility, Some(TSAccessibility::Private)));
                }
                ClassElement::MethodDefinition(_) => {}
                ClassElement::StaticBlock(b) => {
                    return fail(b.span, "no-static", "static blocks are not supported");
                }
                ClassElement::AccessorProperty(a) => {
                    return fail(a.span, "no-accessors", "accessor fields are not supported");
                }
                ClassElement::TSIndexSignature(s) => {
                    return fail(
                        s.span,
                        "plain-members",
                        "index signatures are not supported",
                    );
                }
            }
        }
        Rc::make_mut(&mut self.t.classes[ci]).readonly = std::mem::take(&mut fields.ro);
        Rc::make_mut(&mut self.t.structs[st]).fill(fields);
        Rc::make_mut(&mut self.t.classes[ci]).private = pv;
        Ok(())
    }

    pub(crate) fn class_members(&mut self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let st = self.t.classes[ci].st;
        let cname = self.t.structs[st].name.clone();
        let mut ctor_params = vec![];
        let mut ctor_defaults = vec![];
        for el in &c.body.body {
            let ClassElement::MethodDefinition(m) = el else {
                continue;
            };
            let PropertyKey::StaticIdentifier(k) = &m.key else {
                return fail(
                    m.span,
                    "plain-members",
                    "method names must be plain identifiers",
                );
            };
            self.method_checks(m)?;
            match m.kind {
                MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                    return fail(
                        m.span,
                        "no-accessors",
                        "getters and setters are not supported: write a method",
                    );
                }
                MethodDefinitionKind::Constructor => {
                    (ctor_params, ctor_defaults) = self.ctor_params(m)?;
                }
                MethodDefinitionKind::Method => {
                    self.add_method(ci, &cname, k.name.as_str(), m)?;
                }
            }
        }
        let func = self.reserve(Rc::new(FnSig {
            params: ctor_params.clone(),
            ret: Ty::Struct(st, Ro::Mut),
            asy: false,
        }));
        let class = Rc::make_mut(&mut self.t.classes[ci]);
        class.ctor = func;
        class.ctor_params = ctor_params;
        self.note_defaults(func, ctor_defaults);
        let work = Work::Ctor { class: ci, c };
        let gcx = self.gcx.clone();
        self.jobs.push(Job {
            func,
            gcx,
            work,
            ran: false,
        });
        Ok(())
    }

    fn ctor_params(&mut self, m: &'s MethodDefinition<'s>) -> C<CtorParams<'s>> {
        if m.value.body.is_none() {
            return fail(
                m.span,
                "one-constructor",
                "a class has one constructor, with a body: remove this `constructor(...);` line",
            );
        }
        if m.value.r#async {
            return fail(
                m.span,
                "one-constructor",
                "a constructor cannot be async: wait in an async function first, `const v = await f(...);`, then pass `v` to `new`",
            );
        }
        if let Some(r) = &m.value.params.rest {
            return fail(
                r.span,
                "plain-parameters",
                "`...rest` parameters are not supported: take an array, `xs: T[]`, and pass a list, `f([a, b])`",
            );
        }
        let mut out = vec![];
        let mut ds = vec![];
        for prm in &m.value.params.items {
            if prm.accessibility.is_some() || prm.readonly {
                return fail(
                    prm.span,
                    "plain-parameters",
                    "parameter properties are not supported: declare the field and assign it",
                );
            }
            let t = self.param_type(prm)?;
            ds.push(self.param_default(prm, &t)?);
            out.push(t);
        }
        Ok((out, ds))
    }

    fn add_method(
        &mut self,
        ci: usize,
        cname: &str,
        mname: &str,
        m: &'s MethodDefinition<'s>,
    ) -> C<()> {
        let code = Code::Fn(&m.value);
        let (sig, open) = self.fn_sig(code)?;
        let st = self.t.classes[ci].st;
        if self.t.classes[ci].methods.iter().any(|x| x.name == mname)
            || self.t.structs[st].fields.iter().any(|(n, _)| n == mname)
        {
            return fail(
                m.span,
                "one-definition",
                format!("`{mname}` is already a member of {cname}"),
            );
        }
        let fname = format!("{cname}.{mname}");
        let func = self.push_fn(code, &fname, sig, open, Some(ci));
        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
        Rc::make_mut(&mut self.t.classes[ci]).methods.push(Method {
            name: mname.to_owned(),
            func,
            private,
        });
        Ok(())
    }

    fn method_checks(&self, m: &'s MethodDefinition<'s>) -> C<()> {
        if m.r#static {
            return fail(
                m.span,
                "no-static",
                "static methods are not supported: write a top-level function",
            );
        }
        if m.r#override || m.r#type == MethodDefinitionType::TSAbstractMethodDefinition {
            return fail(
                m.span,
                "no-extends",
                "override/abstract need inheritance, which is not supported",
            );
        }
        if !m.decorators.is_empty() {
            return fail(m.span, "plain-members", "decorators are not supported");
        }
        if m.optional {
            return fail(
                m.span,
                "plain-members",
                "optional methods are not supported",
            );
        }
        if matches!(m.accessibility, Some(TSAccessibility::Protected)) {
            return fail(
                m.span,
                "plain-members",
                "`protected` needs inheritance, which is not supported: use `private`",
            );
        }
        if m.value.type_parameters.is_some() {
            return fail(
                m.span,
                "no-generic-methods",
                "generic methods are not supported yet: give the class the type parameter, `class C<T>`, or write a top-level generic function",
            );
        }
        Ok(())
    }

    pub(crate) fn res_methods(&mut self, ri: usize, c: &'s Class<'s>) -> C<()> {
        let rname = self.t.resources[ri].name.clone();
        for el in &c.body.body {
            let ClassElement::MethodDefinition(m) = el else {
                return fail(
                    el.span(),
                    "resource-methods-only",
                    "a resource class only declares methods",
                );
            };
            let PropertyKey::StaticIdentifier(k) = &m.key else {
                return fail(m.span, "plain-members", "method names must be identifiers");
            };
            if m.value.type_parameters.is_some() {
                return fail(
                    m.span,
                    "no-generic-methods",
                    "generic methods are not supported yet: give the resource the type parameter, `declare class C<T>`",
                );
            }
            let sig = self.host_sig(&m.value)?;
            self.crossing_sig(Code::Fn(&m.value), &sig)?;
            let mut params = vec![Ty::Res(ri)];
            params.extend(sig.params);
            let h = self.new_host(Host {
                name: format!("[method]{rname}.{}", k.name),
                params,
                ret: sig.ret,
                asy: sig.asy,
            });
            self.t.resources[ri].methods.push((k.name.to_string(), h));
        }
        self.t.resources[ri].drop = self.new_host(Host {
            name: format!("[resource-drop]{rname}"),
            params: vec![Ty::Res(ri)],
            ret: Ty::Void,
            asy: false,
        });
        Ok(())
    }

    pub(crate) fn ctor(&mut self, ci: usize, c: &'s Class<'s>, sig: &FnSig) -> Func {
        let mut fr = Frame::new();
        fr.class = Some(ci);
        fr.ctor = true;
        self.frames.push(fr);
        let this = self.new_local(sig.ret.clone());
        self.f().this = Some(this);
        let m = constructor(c);
        let given: Vec<Given<'s>> = sig.params.iter().cloned().map(Given::bare).collect();
        let (params, first) = match m {
            Some(m) => self.bind_given(&m.value.params, &given),
            None => (vec![], vec![]),
        };
        let st = self.t.classes[ci].st;
        let fields = self.t.structs[st].fields.clone();
        let mut body = vec![];
        let mut unset = vec![];
        for (i, (n, t)) in fields.iter().enumerate() {
            if self.t.left_out(st, i) {
                let none = Expr::new(Kind::Null, t.clone(), c.span);
                let me = Expr::new(Kind::Local(this), sig.ret.clone(), c.span);
                let kind = StmtKind::Set(Place::Field(me, i), none);
                body.push(Stmt { kind, span: c.span });
            } else {
                unset.push(n.clone());
            }
        }
        self.f().flow.unset(unset);
        let told = self.diags.len();
        for el in &c.body.body {
            if let ClassElement::PropertyDefinition(p) = el
                && let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value)
                && let Some(i) = fields.iter().position(|(n, _)| n == k.name.as_str())
            {
                let r = self.expr_as(v, &fields[i].1);
                if let Some(value) = self.told(r) {
                    let me = Expr::new(Kind::Local(this), sig.ret.clone(), p.span);
                    let kind = StmtKind::Set(Place::Field(me, i), value);
                    body.push(Stmt { kind, span: p.span });
                }
                self.f().flow.set_field(&fields[i].0);
            }
        }
        body.extend(first);
        if let Some(b) = m.and_then(|m| m.value.body.as_ref()) {
            let r = self.fn_body(&b.statements, Some(&Ty::Void), c.span);
            body.extend(self.told(r).map_or_else(Vec::new, |r| r.0));
        }
        if self.diags.len() == told {
            let r = self.all_set(c.span);
            self.told(r);
        }
        let fr = self.frames.pop().expect("the frame pushed above");
        Func {
            name: format!("new {}", self.name(&sig.ret)),
            span: c.span,
            shape: Shape::Ctor { this },
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret: sig.ret.clone(),
            asy: false,
            body,
        }
    }

    pub(crate) fn all_set(&self, span: Span) -> C<()> {
        let fr = self.fr();
        let Some(n) = fr.flow.first_unset().filter(|_| fr.flow.live) else {
            return Ok(());
        };
        let st = self.t.classes[fr.class.expect("a constructor has a class")].st;
        fail(
            span,
            "field-needs-value",
            format!(
                "field `{n}` of {} is never set: give it a value or assign `this.{n} = ...` in the constructor",
                self.t.structs[st].name
            ),
        )
    }
}
