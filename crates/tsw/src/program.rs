use std::collections::HashMap;

use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Class, ClassElement, Declaration, Expression, Function,
    MethodDefinitionKind, MethodDefinitionType, Program, PropertyDefinitionType, PropertyKey,
    Statement, TSAccessibility, TSInterfaceDeclaration, TSType, TSTypeName, VariableDeclaration,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::cx::{Cx, Job};
use crate::layout::{F_ALLOC, N_HELPERS};
use crate::syntax::{always_returns, builtin};
use crate::types::{
    Alias, AsyncSig, ClassDef, FnSig, Import, Local, Method, ResDef, Ro, StructDef, Ty, UnionDef,
    Variant,
};
use crate::{R, err};

impl<'s> Cx<'s> {
    pub(crate) fn program(&mut self, p: &'s Program<'s>) -> R<Vec<u8>> {
        let mut aliases: Vec<(&'s str, &'s TSType<'s>, Span)> = vec![];
        let mut ifaces: Vec<&'s TSInterfaceDeclaration<'s>> = vec![];
        let mut funcs: Vec<(&'s Function<'s>, bool)> = vec![];
        let mut host_decls: Vec<&'s Function<'s>> = vec![];
        let mut classes: Vec<&'s Class<'s>> = vec![];
        let mut uclasses: Vec<&'s Class<'s>> = vec![];
        let mut consts: Vec<&'s VariableDeclaration<'s>> = vec![];
        for st in &p.body {
            if let Statement::VariableDeclaration(v) = st {
                consts.push(v);
                continue;
            }
            let (decl, exported) = match st {
                Statement::ExportDeclaration(x) => (&x.declaration, true),
                Statement::ExportNamedDeclaration(x) => {
                    return err(x.span, "only `export function` is supported");
                }
                _ => match st.as_declaration() {
                    Some(d) => (d, false),
                    None => {
                        return err(st.span(), "only functions, classes and types at top level");
                    }
                },
            };
            match decl {
                Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
                    host_decls.push(f)
                }
                Declaration::FunctionDeclaration(f) => funcs.push((f, exported)),
                Declaration::ClassDeclaration(c) if c.declare => classes.push(c),
                Declaration::ClassDeclaration(c) => {
                    if exported {
                        return err(
                            c.span,
                            "classes are not exported: export a function that uses the class",
                        );
                    }
                    uclasses.push(c)
                }
                Declaration::TSTypeAliasDeclaration(t) => {
                    if t.type_parameters.is_some() {
                        return err(t.span, "generic types are not supported yet");
                    }
                    aliases.push((t.id.name.as_str(), &t.type_annotation, t.span))
                }
                Declaration::TSInterfaceDeclaration(i) => ifaces.push(i),
                Declaration::VariableDeclaration(v) => {
                    return err(
                        v.span,
                        "a constant is not exported: export a function that returns it",
                    );
                }
                other => {
                    return err(
                        other.span(),
                        "only functions, classes and types at top level",
                    );
                }
            }
        }
        for (name, t, _) in &aliases {
            let a = match t {
                TSType::TSTypeLiteral(_) => {
                    self.structs.push(StructDef {
                        name: name.to_string(),
                        fields: vec![],
                        cls: None,
                        ro: vec![],
                    });
                    Alias::Struct(self.structs.len() - 1)
                }
                TSType::TSUnionType(u)
                    if u.types
                        .iter()
                        .all(|m| matches!(m, TSType::TSTypeLiteral(_))) =>
                {
                    self.unions.push(UnionDef {
                        name: name.to_string(),
                        variants: vec![],
                    });
                    Alias::Union(self.unions.len() - 1)
                }
                _ => Alias::Plain(t),
            };
            self.aliases.insert(name, a);
        }
        for i in &ifaces {
            self.structs.push(StructDef {
                name: i.id.name.to_string(),
                fields: vec![],
                cls: None,
                ro: vec![],
            });
            self.aliases
                .insert(i.id.name.as_str(), Alias::Struct(self.structs.len() - 1));
        }
        for c in &classes {
            let Some(id) = &c.id else {
                return err(c.span, "resource class needs a name");
            };
            self.resources.push(ResDef {
                name: id.name.to_string(),
                methods: vec![],
                drop_idx: 0,
            });
            self.aliases
                .insert(id.name.as_str(), Alias::Res(self.resources.len() - 1));
        }
        for c in &uclasses {
            let Some(id) = &c.id else {
                return err(c.span, "class needs a name");
            };
            if c.heritage.is_some() {
                return err(
                    c.span,
                    "class inheritance (`extends`) is not supported: keep the other object in a field, or use a union with `kind`",
                );
            }
            if !c.implements.is_empty() {
                return err(
                    c.span,
                    "`implements` is not supported: a class is checked by its own fields and methods",
                );
            }
            if c.r#abstract {
                return err(
                    c.span,
                    "abstract classes are not supported (there is no inheritance)",
                );
            }
            if c.type_parameters.is_some() {
                return err(c.span, "generic classes are not supported yet");
            }
            if !c.decorators.is_empty() {
                return err(c.span, "decorators are not supported");
            }
            let n = id.name.as_str();
            if self.aliases.contains_key(n) {
                return err(id.span, format!("`{n}` is already defined"));
            }
            self.structs.push(StructDef {
                name: n.to_string(),
                fields: vec![],
                cls: Some(self.classes.len()),
                ro: vec![],
            });
            self.classes.push(ClassDef {
                st: self.structs.len() - 1,
                methods: vec![],
                ctor: 0,
                ctor_params: vec![],
                readonly: vec![],
                private: vec![],
            });
            self.aliases
                .insert(n, Alias::Struct(self.structs.len() - 1));
        }
        for (name, t, span) in &aliases {
            match (self.aliases.get(name), t) {
                (Some(Alias::Struct(i)), TSType::TSTypeLiteral(l)) => {
                    let i = *i;
                    let (f, ro) = self.fields(&l.members, None)?;
                    self.structs[i].fields = f;
                    self.structs[i].ro = ro;
                }
                (Some(Alias::Union(i)), TSType::TSUnionType(u)) => {
                    let i = *i;
                    let mut vs: Vec<Variant> = vec![];
                    for m in &u.types {
                        let TSType::TSTypeLiteral(l) = m else {
                            unreachable!()
                        };
                        let mut kind = None;
                        let (f, ro) = self.fields(&l.members, Some(&mut kind))?;
                        let Some(kind) = kind else {
                            return err(l.span, "each union member needs `kind: \"...\"`");
                        };
                        if vs.iter().any(|v| v.kind == kind) {
                            return err(l.span, format!("duplicate kind \"{kind}\""));
                        }
                        vs.push(Variant {
                            kind,
                            fields: f,
                            ro,
                        });
                    }
                    self.unions[i].variants = vs;
                }
                _ => {
                    let _ = span;
                }
            }
        }
        for i in &ifaces {
            if !i.extends.is_empty() {
                return err(i.span, "interface extends is not supported");
            }
            let idx = match self.aliases.get(i.id.name.as_str()) {
                Some(Alias::Struct(x)) => *x,
                _ => unreachable!(),
            };
            let (f, ro) = self.fields(&i.body.body, None)?;
            self.structs[idx].fields = f;
            self.structs[idx].ro = ro;
        }
        for (ci, c) in uclasses.iter().enumerate() {
            self.class_fields(ci, c)?;
        }
        for (ri, c) in classes.iter().enumerate() {
            let rname = self.resources[ri].name.clone();
            for el in &c.body.body {
                let ClassElement::MethodDefinition(m) = el else {
                    return err(el.span(), "a resource class only declares methods");
                };
                let PropertyKey::StaticIdentifier(k) = &m.key else {
                    return err(m.span, "method names must be identifiers");
                };
                let (params, ret, promise) = self.decl_sig(&m.value, true)?;
                if promise {
                    return err(
                        m.span,
                        "async resource methods are not supported yet: declare an async host function",
                    );
                }
                self.host_fn_params(
                    &m.value,
                    &format!("[method]{rname}.{}", k.name),
                    &params,
                    false,
                )?;
                let mut pv = vec![ValType::I32];
                pv.extend(params.iter().flat_map(|t| t.vals()));
                let idx = self.imports.len() as u32;
                self.imports.push(Import {
                    name: format!("[method]{rname}.{}", k.name),
                    params: pv,
                    results: ret.vals(),
                });
                self.resources[ri]
                    .methods
                    .push((k.name.to_string(), idx, params, ret));
            }
            let idx = self.imports.len() as u32;
            self.imports.push(Import {
                name: format!("[resource-drop]{rname}"),
                params: vec![ValType::I32],
                results: vec![],
            });
            self.resources[ri].drop_idx = idx;
        }
        for f in &host_decls {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let (params, ret, promise) = self.decl_sig(f, true)?;
            self.host_fn_params(f, id.name.as_str(), &params, promise)?;
            let idx = self.imports.len() as u32;
            let pv: Vec<ValType> = params.iter().flat_map(|t| t.vals()).collect();
            if promise {
                if !matches!(ret, Ty::I64 | Ty::F64 | Ty::Bool | Ty::Res(_)) {
                    return err(
                        f.span,
                        "an awaited host result must be i64, f64, boolean or a resource handle for now",
                    );
                }
                self.imports.push(Import {
                    name: id.name.to_string(),
                    params: pv,
                    results: vec![ValType::I32],
                });
                let ridx = self.imports.len() as u32;
                self.imports.push(Import {
                    name: format!("[result]{}", id.name),
                    params: vec![],
                    results: ret.vals(),
                });
                self.host_fns.insert(
                    id.name.as_str(),
                    FnSig {
                        idx,
                        params,
                        ret,
                        asy: Some(AsyncSig::Host { result: ridx }),
                    },
                );
            } else {
                self.imports.push(Import {
                    name: id.name.to_string(),
                    params: pv,
                    results: ret.vals(),
                });
                self.host_fns.insert(
                    id.name.as_str(),
                    FnSig {
                        idx,
                        params,
                        ret,
                        asy: None,
                    },
                );
            }
        }
        if !self.resources.is_empty() {
            self.keep_idx = Some(self.imports.len() as u32);
            self.imports.push(Import {
                name: "__keep".into(),
                params: vec![ValType::I32],
                results: vec![],
            });
        }
        self.module_consts(&consts)?;
        self.fb = self.imports.len() as u32;
        let base = self.fb + N_HELPERS;
        let mut jobs: Vec<Job<'s>> = vec![];
        let mut exports = vec![];
        for (f, exported) in &funcs {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let (params, ret, is_async) = self.fn_sig(f)?;
            let name = id.name.as_str();
            if self.fns.contains_key(name)
                || self.host_fns.contains_key(name)
                || builtin(name)
                || self.aliases.contains_key(name)
                || self.const_names.contains_key(name)
            {
                return err(id.span, format!("`{name}` is already defined"));
            }
            let sig = self.push_fn(
                &mut jobs,
                f,
                name,
                params,
                ret,
                is_async,
                None,
                if *exported { Some(&mut exports) } else { None },
            )?;
            self.fns.insert(name, sig);
        }
        for (ci, c) in uclasses.iter().enumerate() {
            let st = self.classes[ci].st;
            let cname = self.structs[st].name.clone();
            let mut ctor_params = vec![];
            let mut has_ctor = false;
            for el in &c.body.body {
                let ClassElement::MethodDefinition(m) = el else {
                    continue;
                };
                let PropertyKey::StaticIdentifier(k) = &m.key else {
                    return err(m.span, "method names must be plain identifiers");
                };
                if m.r#static {
                    return err(
                        m.span,
                        "static methods are not supported: write a top-level function",
                    );
                }
                if m.r#override || m.r#type == MethodDefinitionType::TSAbstractMethodDefinition {
                    return err(
                        m.span,
                        "override/abstract need inheritance, which is not supported",
                    );
                }
                if !m.decorators.is_empty() {
                    return err(m.span, "decorators are not supported");
                }
                if m.optional {
                    return err(m.span, "optional methods are not supported");
                }
                if matches!(m.accessibility, Some(TSAccessibility::Protected)) {
                    return err(
                        m.span,
                        "`protected` needs inheritance, which is not supported: use `private`",
                    );
                }
                match m.kind {
                    MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                        return err(
                            m.span,
                            "getters and setters are not supported: write a method",
                        );
                    }
                    MethodDefinitionKind::Constructor => {
                        if m.value.r#async {
                            return err(m.span, "a constructor cannot be async");
                        }
                        for prm in &m.value.params.items {
                            if prm.accessibility.is_some() || prm.readonly {
                                return err(
                                    prm.span,
                                    "parameter properties are not supported: declare the field and assign it",
                                );
                            }
                            let Some(ta) = &prm.type_annotation else {
                                return err(prm.span, "parameter needs a type");
                            };
                            ctor_params.push(self.resolve(&ta.type_annotation)?);
                        }
                        has_ctor = true;
                    }
                    MethodDefinitionKind::Method => {
                        let (params, ret, is_async) = self.fn_sig(&m.value)?;
                        let mname = k.name.as_str();
                        if self.classes[ci].methods.iter().any(|x| x.name == mname)
                            || self.structs[st].fields.iter().any(|(n, _)| n == mname)
                        {
                            return err(
                                m.span,
                                format!("`{mname}` is already a member of {cname}"),
                            );
                        }
                        let fname = format!("{cname}.{mname}");
                        let sig = self.push_fn(
                            &mut jobs,
                            &m.value,
                            &fname,
                            params,
                            ret,
                            is_async,
                            Some(ci),
                            None,
                        )?;
                        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
                        self.classes[ci].methods.push(Method {
                            name: mname.to_string(),
                            sig,
                            private,
                        });
                    }
                }
            }
            let _ = has_ctor;
            self.classes[ci].ctor = base + jobs.len() as u32;
            self.classes[ci].ctor_params = ctor_params;
            jobs.push(Job::Ctor { cls: ci, c });
        }
        let mut types = vec![];
        let mut bodies = vec![];
        for job in &jobs {
            let (t, b) = match job {
                Job::Plain { f, sig, this } => {
                    let mut p: Vec<ValType> = if this.is_some() {
                        vec![ValType::I32]
                    } else {
                        vec![]
                    };
                    p.extend(sig.params.iter().flat_map(|t| t.vals()));
                    ((p, sig.ret.vals()), self.function(f, sig, *this)?)
                }
                Job::Ctor { cls, c } => {
                    let p: Vec<ValType> = self.classes[*cls]
                        .ctor_params
                        .iter()
                        .flat_map(|t| t.vals())
                        .collect();
                    ((p, vec![ValType::I32]), self.ctor(*cls, c)?)
                }
                Job::ABody {
                    f,
                    sig,
                    this,
                    frame,
                } => (
                    (vec![ValType::I32], vec![]),
                    self.async_body(f, sig, *this, *frame)?,
                ),
                Job::AStart { sig, frame, this } => {
                    let mut p: Vec<ValType> = if this.is_some() {
                        vec![ValType::I32]
                    } else {
                        vec![]
                    };
                    p.extend(sig.params.iter().flat_map(|t| t.vals()));
                    (
                        (p, vec![ValType::I32]),
                        self.async_start(sig, *frame, *this),
                    )
                }
                Job::AResult { ret, frame } => {
                    let ret = ret.clone();
                    let _ = frame;
                    self.code.clear();
                    self.e(I::LocalGet(0));
                    if ret != Ty::Void {
                        self.load(&ret, 8);
                    } else {
                        self.e(I::Drop);
                    }
                    self.e(I::End);
                    let mut func = WFunction::new([]);
                    for i in &self.code {
                        func.instruction(i);
                    }
                    ((vec![ValType::I32], ret.vals()), func)
                }
            };
            types.push(t);
            bodies.push(b);
        }
        let lift_base = base + jobs.len() as u32;
        let mut li = 0;
        while li < self.lifts.len() {
            let (t, b) = self.lift_fn(li)?;
            types.push(t);
            bodies.push(b);
            li += 1;
        }
        let call_base = lift_base + self.lifts.len() as u32;
        for (j, (name, k)) in self.fn_exports.clone().into_iter().enumerate() {
            let (t, b) = self.call_export(k);
            types.push(t);
            bodies.push(b);
            exports.push((name, call_base + j as u32));
        }
        self.finish(types, bodies, exports, lift_base)
    }

    pub(crate) fn push_fn(
        &mut self,
        jobs: &mut Vec<Job<'s>>,
        f: &'s Function<'s>,
        name: &str,
        params: Vec<Ty>,
        ret: Ty,
        is_async: bool,
        this: Option<usize>,
        exports: Option<&mut Vec<(String, u32)>>,
    ) -> R<FnSig> {
        let base = self.fb + N_HELPERS;
        if is_async {
            self.structs.push(StructDef {
                name: format!("{name}$frame"),
                fields: vec![
                    ("$state".into(), Ty::I64),
                    (
                        "$ret".into(),
                        if ret == Ty::Void {
                            Ty::I64
                        } else {
                            ret.clone()
                        },
                    ),
                ],
                cls: None,
                ro: vec![],
            });
            let frame = self.structs.len() - 1;
            let body = base + jobs.len() as u32;
            let start = body + 1;
            let sig = FnSig {
                idx: start,
                params,
                ret: ret.clone(),
                asy: Some(AsyncSig::App { body, frame }),
            };
            jobs.push(Job::ABody {
                f,
                sig: sig.clone(),
                this,
                frame,
            });
            jobs.push(Job::AStart {
                sig: sig.clone(),
                frame,
                this,
            });
            if let Some(ex) = exports {
                let result = start + 1;
                jobs.push(Job::AResult { ret, frame });
                ex.push((name.to_string(), start));
                ex.push((format!("{name}$resume"), body));
                ex.push((format!("{name}$result"), result));
            }
            Ok(sig)
        } else {
            let idx = base + jobs.len() as u32;
            let sig = FnSig {
                idx,
                params,
                ret,
                asy: None,
            };
            jobs.push(Job::Plain {
                f,
                sig: sig.clone(),
                this,
            });
            if let Some(ex) = exports {
                ex.push((name.to_string(), idx));
            }
            Ok(sig)
        }
    }

    pub(crate) fn class_fields(&mut self, ci: usize, c: &'s Class<'s>) -> R<()> {
        let st = self.classes[ci].st;
        let mut fields = vec![];
        let mut ro = vec![];
        let mut pv = vec![];
        for el in &c.body.body {
            match el {
                ClassElement::PropertyDefinition(p) => {
                    let PropertyKey::StaticIdentifier(k) = &p.key else {
                        return err(
                            p.span,
                            "field names must be plain identifiers (no `#private`, no computed names)",
                        );
                    };
                    if p.r#static {
                        return err(
                            p.span,
                            "static fields are not supported: for a fixed value write a module constant, `const START: i64 = 0;`; anything that changes is not kept between calls",
                        );
                    }
                    if p.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition
                        || p.r#override
                    {
                        return err(
                            p.span,
                            "abstract/override fields need inheritance, which is not supported",
                        );
                    }
                    if p.optional {
                        return err(
                            p.span,
                            "optional fields (`?:`) are not allowed: write `name: T | null`",
                        );
                    }
                    if p.definite {
                        return err(p.span, "`!:` is not allowed: give the field a value");
                    }
                    if p.declare || !p.decorators.is_empty() {
                        return err(p.span, "declare/decorated fields are not supported");
                    }
                    if matches!(p.accessibility, Some(TSAccessibility::Protected)) {
                        return err(
                            p.span,
                            "`protected` needs inheritance, which is not supported: use `private`",
                        );
                    }
                    if let Some(
                        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_),
                    ) = &p.value
                    {
                        return err(
                            p.span,
                            "function-valued fields are closures, which are not supported: write a method",
                        );
                    }
                    let Some(ta) = &p.type_annotation else {
                        return err(p.span, "a class field needs a type: `name: T`");
                    };
                    let t = self.resolve(&ta.type_annotation)?;
                    if let Ty::Null(inner) = &t {
                        if !inner.is_ptr() {
                            return err(
                                p.span,
                                "nullable number/boolean fields are not supported yet",
                            );
                        }
                    }
                    let n = k.name.to_string();
                    if fields.iter().any(|(f, _): &(String, Ty)| *f == n) {
                        return err(p.span, format!("duplicate field `{n}`"));
                    }
                    fields.push((n, t));
                    ro.push(p.readonly);
                    pv.push(matches!(p.accessibility, Some(TSAccessibility::Private)));
                }
                ClassElement::MethodDefinition(_) => {}
                ClassElement::StaticBlock(b) => {
                    return err(b.span, "static blocks are not supported");
                }
                ClassElement::AccessorProperty(a) => {
                    return err(a.span, "accessor fields are not supported");
                }
                ClassElement::TSIndexSignature(s) => {
                    return err(s.span, "index signatures are not supported");
                }
            }
        }
        self.structs[st].fields = fields;
        self.classes[ci].readonly = ro;
        self.classes[ci].private = pv;
        Ok(())
    }

    pub(crate) fn promise_of(&mut self, t: &'s TSType<'s>) -> R<Option<Ty>> {
        if let TSType::TSTypeReference(r) = t {
            if let TSTypeName::IdentifierReference(id) = &r.type_name {
                if id.name.as_str() == "Promise" {
                    let Some(ta) = &r.type_arguments else {
                        return err(r.span, "write `Promise<T>`");
                    };
                    if ta.params.len() != 1 {
                        return err(r.span, "write `Promise<T>`");
                    }
                    let inner = self.resolve(&ta.params[0])?;
                    if let Ty::Null(x) = &inner {
                        if !x.is_ptr() {
                            return err(r.span, "an async result cannot be a nullable number yet");
                        }
                    }
                    return Ok(Some(inner));
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn fn_sig(&mut self, f: &'s Function<'s>) -> R<(Vec<Ty>, Ty, bool)> {
        if f.generator {
            return err(f.span, "generator functions are not supported");
        }
        if f.type_parameters.is_some() {
            return err(f.span, "generic functions are not supported yet");
        }
        if f.this_param.is_some() {
            return err(f.span, "`this` parameters are not supported");
        }
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            if prm.optional || prm.initializer.is_some() {
                return err(
                    prm.span,
                    "optional and default parameters are not supported",
                );
            }
            params.push(self.resolve(&ta.type_annotation)?);
        }
        if f.params.rest.is_some() {
            return err(f.span, "rest parameters are not supported");
        }
        let Some(rt) = &f.return_type else {
            return err(f.span, "function needs a return type");
        };
        let p = self.promise_of(&rt.type_annotation)?;
        let ret = match (f.r#async, p) {
            (true, Some(t)) => t,
            (true, None) => return err(rt.span, "an async function returns `Promise<T>`"),
            (false, Some(_)) => {
                return err(
                    rt.span,
                    "only an async function returns `Promise<T>`: add `async`",
                );
            }
            (false, None) => self.resolve(&rt.type_annotation)?,
        };
        Ok((params, ret, f.r#async))
    }

    pub(crate) fn decl_sig(
        &mut self,
        f: &'s Function<'s>,
        allow_fn: bool,
    ) -> R<(Vec<Ty>, Ty, bool)> {
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            self.fn_ok = allow_fn;
            let t = self.resolve(&ta.type_annotation);
            self.fn_ok = false;
            params.push(t?);
        }
        let Some(rt) = &f.return_type else {
            return err(f.span, "host function needs a return type");
        };
        if let Some(t) = self.promise_of(&rt.type_annotation)? {
            return Ok((params, t, true));
        }
        let ret = self.resolve(&rt.type_annotation)?;
        Ok((params, ret, false))
    }

    fn host_fn_params(
        &mut self,
        f: &'s Function<'s>,
        name: &str,
        params: &[Ty],
        promise: bool,
    ) -> R<()> {
        for (prm, t) in f.params.items.iter().zip(params) {
            let Ty::Fn(k) = t else {
                continue;
            };
            if promise {
                return err(
                    prm.span,
                    "an async host function does not take a function yet: declare a host function without `Promise`",
                );
            }
            let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                return err(prm.span, "destructuring is not supported");
            };
            self.fn_exports.push((format!("[fn]{name}.{}", b.name), *k));
        }
        Ok(())
    }

    pub(crate) fn begin_fn(&mut self, ret: &Ty, this: Option<usize>) {
        self.code.clear();
        self.locals.clear();
        self.labels.clear();
        self.scopes = vec![HashMap::new()];
        self.var_types.clear();
        self.ret = ret.clone();
        self.cur_class = this;
        self.in_ctor = false;
        self.asy = None;
        self.guarded = false;
        self.frozen.clear();
        self.ro_init.clear();
    }

    pub(crate) fn bind(&mut self, name: &str, ty: Ty, idx: u32, mutable: bool) {
        self.var_types.insert(idx, ty.clone());
        self.scopes.last_mut().unwrap().insert(
            name.to_string(),
            Local {
                ty,
                idx,
                mutable,
                lam: None,
            },
        );
    }

    pub(crate) fn end_fn(&mut self) -> WFunction {
        self.e(I::End);
        let mut func = WFunction::new(self.locals.iter().map(|v| (1u32, *v)));
        for i in &self.code {
            func.instruction(i);
        }
        self.cur_class = None;
        self.asy = None;
        func
    }

    pub(crate) fn function(
        &mut self,
        f: &'s Function<'s>,
        sig: &FnSig,
        this: Option<usize>,
    ) -> R<WFunction> {
        self.begin_fn(&sig.ret, this);
        let mut idx = 0u32;
        if let Some(ci) = this {
            self.bind("this", Ty::Struct(self.classes[ci].st, Ro::Mut), 0, false);
            idx = 1;
        }
        for (prm, t) in f.params.items.iter().zip(&sig.params) {
            let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                return err(prm.span, "destructuring is not supported");
            };
            self.bind(b.name.as_str(), t.clone(), idx, false);
            idx += t.vals().len() as u32;
        }
        self.n_params = idx;
        let body = f.body.as_ref().unwrap();
        self.stmts(&body.statements)?;
        if sig.ret != Ty::Void {
            if !body.statements.iter().any(always_returns) {
                return err(f.span, "not every path returns a value");
            }
            self.e(I::Unreachable);
        }
        Ok(self.end_fn())
    }

    pub(crate) fn ctor(&mut self, ci: usize, c: &'s Class<'s>) -> R<WFunction> {
        let st = self.classes[ci].st;
        let cty = Ty::Struct(st, Ro::Mut);
        self.begin_fn(&cty, Some(ci));
        self.in_ctor = true;
        let ctor = c.body.body.iter().find_map(|el| match el {
            ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
                Some(m)
            }
            _ => None,
        });
        let params = self.classes[ci].ctor_params.clone();
        let mut idx = 0u32;
        if let Some(m) = ctor {
            for (prm, t) in m.value.params.items.iter().zip(&params) {
                let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                    return err(prm.span, "destructuring is not supported");
                };
                self.bind(b.name.as_str(), t.clone(), idx, false);
                idx += t.vals().len() as u32;
            }
        }
        self.n_params = idx;
        let size = (8 * self.structs[st].fields.len() as u32).max(8);
        let tid = self.tid_of(&cty);
        let me = self.tmp(ValType::I32);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(me));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size as i32));
        self.e(I::MemoryFill(0));
        self.bind("this", cty.clone(), me, false);
        let mut assigned: Vec<String> = vec![];
        for el in &c.body.body {
            if let ClassElement::PropertyDefinition(p) = el {
                if let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value) {
                    let (off, ft) = self.field(&cty, k.name.as_str(), p.span)?;
                    self.e(I::LocalGet(me));
                    self.expr_as(v, &ft)?;
                    self.store(&ft, off);
                    assigned.push(k.name.to_string());
                }
            }
        }
        if let Some(m) = ctor {
            let body = m.value.body.as_ref().unwrap();
            for s in &body.statements {
                if let Statement::ExpressionStatement(es) = s {
                    if let Expression::AssignmentExpression(a) = &es.expression {
                        if let AssignmentTarget::StaticMemberExpression(sm) = &a.left {
                            if matches!(sm.object, Expression::ThisExpression(_)) {
                                assigned.push(sm.property.name.to_string());
                            }
                        }
                    }
                }
            }
            self.stmts(&body.statements)?;
        }
        for (n, _) in self.structs[st].fields.clone() {
            if !assigned.contains(&n) {
                return err(
                    c.span,
                    format!(
                        "field `{n}` of {} is never set: give it a value or assign `this.{n} = ...` in the constructor",
                        self.structs[st].name
                    ),
                );
            }
        }
        self.e(I::LocalGet(me));
        Ok(self.end_fn())
    }
}
