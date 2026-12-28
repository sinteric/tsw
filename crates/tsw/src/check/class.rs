use std::rc::Rc;

use oxc_ast::ast::{
    Class, ClassElement, MethodDefinition, MethodDefinitionKind, MethodDefinitionType,
    PropertyDefinition, PropertyDefinitionType, PropertyKey, TSAccessibility,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Func, Host, ParamName, Shape};
use crate::library::WITHIN;
use crate::lower::makes_field;
use crate::types::{Fields, FnSig, GenericMethod, Method, Ro, Ty};

use super::accessors::{getter, plain, setter};
use super::arrows::Given;
use super::decl::{Job, Work};
use super::field_types::field_param;
use super::generators::method_name;
use super::generic::GenFn;
use super::infer::Code;
use super::left_out::{no_abstract, one_signature_each};
use super::named::param_names;
use super::{C, Check, Fill, Frame, fail, fail_fix};

pub(crate) type CtorParams<'s> = (Vec<Ty>, Vec<Fill<'s>>);

pub(crate) fn constructor<'s>(c: &'s Class<'s>) -> Option<&'s MethodDefinition<'s>> {
    c.body.body.iter().find_map(|el| match el {
        ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
            Some(&**m)
        }
        _ => None,
    })
}

#[derive(Default)]
pub(crate) struct Members {
    pub(crate) fields: Fields,
    pub(crate) private: Vec<bool>,
    pub(crate) owner: Vec<usize>,
}

fn field_name<'s>(p: &'s PropertyDefinition<'s>) -> C<&'s str> {
    let PropertyKey::StaticIdentifier(k) = &p.key else {
        return fail(
            p.span,
            "plain-members",
            "a field's name is a plain name, not one that is computed",
        );
    };
    if p.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition {
        return no_abstract(p.span);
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
            "`protected` is not supported: use `private`",
        );
    }
    Ok(k.name.as_str())
}

fn member_name(m: &MethodDefinition<'_>, name: &str) -> String {
    match m.kind {
        MethodDefinitionKind::Get => getter(name),
        MethodDefinitionKind::Set => setter(name),
        _ => name.to_owned(),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn class_checks(&self, c: &'s Class<'s>) -> C<&'s str> {
        let Some(id) = &c.id else {
            return fail(c.span, "valid-syntax", "class needs a name");
        };
        if c.heritage.is_some() && c.type_parameters.is_some() {
            return fail(
                c.span,
                "no-extends",
                "a class with type parameters does not extend another: keep the other object in a field",
            );
        }
        if c.r#abstract {
            return no_abstract(c.span);
        }
        if !c.decorators.is_empty() {
            return fail(c.span, "plain-members", "decorators are not supported");
        }
        Ok(id.name.as_str())
    }

    pub(crate) fn class_fields(&mut self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let made = constructor(c).and_then(|m| m.accessibility);
        let closed = made == Some(TSAccessibility::Private);
        Rc::make_mut(&mut self.t.classes[ci]).closed = closed;
        let mut own = match &c.heritage {
            Some(h) => {
                let base = self.base_of(ci, h)?;
                Rc::make_mut(&mut self.t.classes[ci]).base = Some(base);
                self.members_of(base)
            }
            None => Members::default(),
        };
        self.implemented(ci, c)?;
        for el in &c.body.body {
            match el {
                ClassElement::PropertyDefinition(p) => self.class_field(ci, (c, p), &mut own)?,
                ClassElement::MethodDefinition(_) => {}
                ClassElement::StaticBlock(_) => {
                    unreachable!("the static members were moved out of the class")
                }
                ClassElement::AccessorProperty(a) => {
                    return fail(
                        a.span,
                        "plain-members",
                        "`accessor` is not supported: write a field, or a getter and a setter",
                    );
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
        let def = Rc::make_mut(&mut self.t.classes[ci]);
        let st = def.st;
        def.readonly = std::mem::take(&mut own.fields.ro);
        def.private = own.private;
        def.owner = own.owner;
        Rc::make_mut(&mut self.t.structs[st]).fill(own.fields);
        self.types_later(ci, c);
        Ok(())
    }

    fn class_field(
        &mut self,
        ci: usize,
        (c, p): (&'s Class<'s>, &'s PropertyDefinition<'s>),
        own: &mut Members,
    ) -> C<()> {
        let name = field_name(p)?;
        let from = own.fields.find(name);
        if let Some(i) = from.filter(|i| own.owner[*i] != ci) {
            self.field_again((c, p), &own.fields, i, own.private[i])?;
            own.fields.ro[i] = p.readonly;
            own.owner[i] = ci;
            return Ok(());
        }
        if p.r#override {
            return fail(
                p.span,
                "no-extends",
                "`override` is for a field that the class it extends has: drop it",
            );
        }
        let t = self.field_type(ci, (c, p), name)?;
        if from.is_some() {
            return fail(
                p.span,
                "one-definition",
                format!("duplicate field `{name}`"),
            );
        }
        own.fields.push(name.to_owned(), t, p.readonly, p.optional);
        own.private
            .push(matches!(p.accessibility, Some(TSAccessibility::Private)));
        own.owner.push(ci);
        Ok(())
    }

    fn field_type(
        &mut self,
        ci: usize,
        (c, p): (&'s Class<'s>, &'s PropertyDefinition<'s>),
        name: &'s str,
    ) -> C<Ty> {
        if let Some(prm) = field_param(c, p) {
            return self.param_type(prm);
        }
        let Some(ta) = &p.type_annotation else {
            if let Some(v) = p.value.as_ref().filter(|_| !p.optional) {
                self.field_values.insert((ci, name), v);
                return Ok(Ty::Void);
            }
            return fail(
                p.span,
                "write-types",
                format!("nothing says what `{name}` holds: write its type, `{name}: T`"),
            );
        };
        let t = self.resolve(&ta.type_annotation)?;
        if p.optional {
            return self.left_out(t, name, p.span);
        }
        Ok(t)
    }

    pub(crate) fn class_members(&mut self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let own = Ty::Struct(self.t.classes[ci].st, Ro::Mut);
        let done = self.as_this(Some(own), |s| s.members_read(ci, c));
        if done.is_err() {
            Rc::make_mut(&mut self.t.classes[ci]).half_read = true;
        }
        done
    }

    pub(crate) fn as_this<T>(&mut self, class: Option<Ty>, f: impl FnOnce(&mut Self) -> T) -> T {
        let was = std::mem::replace(&mut self.this_type, class);
        let out = f(self);
        self.this_type = was;
        out
    }

    pub(crate) fn class_here(&self) -> Option<Ty> {
        let around = || {
            let class = self.frames.last()?.class?;
            Some(Ty::Struct(self.t.classes[class].st, Ro::Mut))
        };
        self.this_type.clone().or_else(around)
    }

    fn members_read(&mut self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let st = self.t.classes[ci].st;
        let cname = self.t.structs[st].name.clone();
        one_signature_each(c)?;
        self.fields_beside_methods(ci, c)?;
        let mut own = None;
        for el in &c.body.body {
            let ClassElement::MethodDefinition(m) = el else {
                continue;
            };
            let PropertyKey::StaticIdentifier(k) = &m.key else {
                return fail(m.span, "plain-members", method_name(m));
            };
            self.method_checks(m)?;
            match m.kind {
                MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                    let made = self.accessor_sig(c, m)?;
                    self.add_method(ci, &cname, k.name.as_str(), (m, made))?;
                }
                MethodDefinitionKind::Constructor => {
                    own = Some(self.ctor_params(m)?);
                }
                MethodDefinitionKind::Method if m.value.type_parameters.is_some() => {
                    self.add_generic(ci, &cname, k.name.as_str(), m)?;
                }
                MethodDefinitionKind::Method => {
                    let made = self.fn_sig(Code::Fn(&m.value))?;
                    self.add_method(ci, &cname, k.name.as_str(), (m, made))?;
                }
            }
        }
        if self.t.classes[ci].base.is_some() {
            self.error_ctor(ci, c, own);
            return Ok(());
        }
        let (ctor_params, ctor_defaults) = own.unwrap_or_default();
        let func = self.reserve(Rc::new(FnSig {
            params: ctor_params.clone(),
            rest: false,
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
        let mut out = vec![];
        let mut ds = vec![];
        for prm in &m.value.params.items {
            if makes_field(prm) {
                return fail(
                    prm.span,
                    "plain-parameters",
                    "a parameter that makes a field is one name with `private`, `public` or `readonly` before it: drop `protected` and `override`",
                );
            }
            let t = self.param_type(prm)?;
            ds.push(self.param_default(prm, &t)?);
            out.push(t);
        }
        if let Some(r) = &m.value.params.rest {
            out.push(self.rest_type(r)?);
            ds.push(Fill::Rest);
        }
        Ok((out, ds))
    }

    fn add_method(
        &mut self,
        ci: usize,
        cname: &str,
        name: &str,
        (m, (sig, open)): (&'s MethodDefinition<'s>, (FnSig, bool)),
    ) -> C<()> {
        let mname = member_name(m, name);
        self.new_member(ci, cname, name, m)?;
        let fname = format!("{cname}.{mname}");
        let written = (!open).then(|| self.t.fn_index(sig.clone()));
        let func = self.push_fn(Code::Fn(&m.value), &fname, sig, open, Some(ci));
        if open {
            let at = self.t.classes[ci].methods.len();
            self.open_methods.insert(func, (ci, at));
        }
        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
        Rc::make_mut(&mut self.t.classes[ci]).methods.push(Method {
            name: mname,
            func,
            sig: written,
            private,
        });
        Ok(())
    }

    fn new_member(&self, ci: usize, cname: &str, name: &str, m: &'s MethodDefinition<'s>) -> C<()> {
        let mname = member_name(m, name);
        let class = &self.t.classes[ci];
        let taken = |x: &Method| {
            x.name == mname || plain(&x.name) == name && (x.name == name || mname == name)
        };
        if class.methods.iter().any(taken)
            || class.generics.iter().any(|x| x.name == name)
            || self.t.fields(class.st).iter().any(|(n, _)| n == name)
        {
            return fail(
                m.span,
                "one-definition",
                format!("`{name}` is already a member of {cname}"),
            );
        }
        self.not_overriding(ci, name, m.span)
    }

    fn add_generic(
        &mut self,
        ci: usize,
        cname: &str,
        name: &'s str,
        m: &'s MethodDefinition<'s>,
    ) -> C<()> {
        self.new_member(ci, cname, name, m)?;
        let code = Code::Fn(&m.value);
        code.plain()?;
        let params = self.type_params(code.generics())?.within(&self.gcx);
        let own = GenFn {
            this: Some(ci),
            ..GenFn::plain(code, params)
        };
        self.gfns.insert(self.method_key(ci, name), own);
        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
        let class = Rc::make_mut(&mut self.t.classes[ci]);
        class.generics.push(GenericMethod {
            name: name.to_owned(),
            private,
        });
        Ok(())
    }

    pub(crate) fn method_key(&self, class: usize, name: &str) -> &'s str {
        self.alloc.alloc_str(&format!("{class}{WITHIN}{name}"))
    }

    fn method_checks(&self, m: &'s MethodDefinition<'s>) -> C<()> {
        if m.r#type == MethodDefinitionType::TSAbstractMethodDefinition {
            return no_abstract(m.span);
        }
        if m.r#override {
            return fail(
                m.span,
                "no-extends",
                "`override` is not part of the language: a class adds methods to the one it extends, under names of their own",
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
        Ok(())
    }

    pub(crate) fn res_methods(&mut self, ri: usize, c: &'s Class<'s>) -> C<()> {
        let rname = self.t.resources[ri].host_name.clone();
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
            if m.r#static {
                return fail(
                    m.span,
                    "resource-methods-only",
                    format!(
                        "a resource has no static methods: declare a function, `declare function {}(...): T;`",
                        k.name
                    ),
                );
            }
            if m.value.type_parameters.is_some() {
                return fail(
                    m.span,
                    "no-generic-methods",
                    "a method of the host is not generic: give the resource the type parameter, `declare class C<T>`, or declare a function, `declare function f<T>(...): T;`",
                );
            }
            let sig = self.host_sig(&m.value)?;
            self.crossing_sig(Code::Fn(&m.value), &sig)?;
            let mut params = vec![Ty::Res(ri)];
            params.extend(sig.params);
            let mut names = vec![ParamName::plain("self")];
            names.extend(param_names(&m.value.params));
            let h = self.new_host(Host {
                name: format!("[method]{rname}.{}", k.name),
                names,
                params,
                ret: sig.ret,
                asy: sig.asy,
            });
            self.t.resources[ri].methods.push((k.name.to_string(), h));
        }
        self.t.resources[ri].drop = self.new_host(Host {
            name: format!("[resource-drop]{rname}"),
            names: vec![ParamName::plain("self")],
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
        let failed = self.failed;
        let mut body = vec![];
        self.first_values(ci, c, &mut body);
        body.extend(first);
        if let Some(b) = m.and_then(|m| m.value.body.as_ref()) {
            let r = self.fn_body(&b.statements, Some(&Ty::Void), c.span);
            body.extend(self.told(r).map_or_else(Vec::new, |r| r.0));
        }
        if self.failed == failed {
            let r = self.all_set(c);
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

    fn starts_null(&self, c: &Class<'_>, st: usize, name: &str) -> Option<(Span, String)> {
        let ty = self.t.fields(st).iter().find(|(n, _)| n == name)?;
        let own = c.body.body.iter().find_map(|el| match el {
            ClassElement::PropertyDefinition(p) if p.key.static_name()? == name => Some(p),
            _ => None,
        })?;
        let end = own.type_annotation.as_ref()?.span.end;
        ty.1.nil().map(|_| (Span::empty(end), " = null".to_owned()))
    }

    pub(crate) fn all_set(&self, c: &Class<'_>) -> C<()> {
        let fr = self.fr();
        let Some(n) = fr.flow.first_unset().filter(|_| fr.flow.live) else {
            return Ok(());
        };
        let st = self.t.classes[fr.class.expect("a constructor has a class")].st;
        fail_fix(
            c.span,
            "field-needs-value",
            format!(
                "field `{n}` of {} is never set: give it a value or assign `this.{n} = ...` in the constructor",
                self.t.structs[st].name
            ),
            self.starts_null(c, st, n),
        )
    }
}
