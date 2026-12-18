use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BindingPattern, Class, ClassElement, Declaration,
    Expression, Function, MethodDefinitionKind, MethodDefinitionType, Program,
    PropertyDefinitionType, PropertyKey, Statement, TSAccessibility, TSInterfaceDeclaration,
    TSNamespaceDeclaration, TSNamespaceDeclarationBody, TSNamespaceDeclarationKind, TSType,
    TSTypeName, TSUnionType, VariableDeclaration,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::abi::{MAX_FLAT_PARAMS, is_compound};
use crate::budget::Made;
use crate::cx::{Cx, Job};
use crate::files::EXPORT_FORM;
use crate::generics::{GenDecl, GenFn, GenKind};
use crate::layout::{F_ALLOC, N_HELPERS};
use crate::syntax::{always_returns, builtin};
use crate::types::{
    Alias, AsyncSig, ClassDef, FnSig, Import, Local, Method, Narrow, Num, ResDef, Ro, StructDef,
    Ty, Variant,
};
use crate::{R, err, err_rule};

type Sig = (Vec<ValType>, Vec<ValType>);

const NAMESPACE_RULE: &str = "namespace-for-host";

#[derive(Default)]
struct Decls<'s> {
    aliases: Vec<(&'s str, &'s TSType<'s>, Span)>,
    ifaces: Vec<&'s TSInterfaceDeclaration<'s>>,
    funcs: Vec<(&'s Function<'s>, bool)>,
    host_decls: Vec<(&'s Function<'s>, Option<&'s str>)>,
    classes: Vec<&'s Class<'s>>,
    uclasses: Vec<&'s Class<'s>>,
    consts: Vec<&'s VariableDeclaration<'s>>,
}

fn not_a_declaration<T>(st: &Statement<'_>) -> R<T> {
    match st {
        Statement::ExportNamedDeclaration(_)
        | Statement::ExportDefaultDeclaration(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::TSExportAssignment(_)
        | Statement::TSNamespaceExportDeclaration(_) => {
            err_rule(st.span(), "export-on-declarations", EXPORT_FORM)
        }
        Statement::ImportDeclaration(x) => {
            let spec = x.source.value.as_str().unwrap_or("");
            err_rule(
                x.source.span,
                "import-from-files",
                format!(
                    "`{spec}` is not a file of this program: compile the program with its files"
                ),
            )
        }
        _ => err(st.span(), "only functions, classes and types at top level"),
    }
}

impl<'s> Cx<'s> {
    fn collect(&mut self, p: &'s Program<'s>) -> R<Decls<'s>> {
        let mut d = Decls::default();
        for st in &p.body {
            if let Statement::VariableDeclaration(v) = st {
                d.consts.push(v);
                continue;
            }
            let main = st.span().start >= self.entry_from;
            let (decl, exported) = match st {
                Statement::ExportDeclaration(x) if !main => {
                    if let Declaration::VariableDeclaration(v) = &x.declaration {
                        d.consts.push(v);
                        continue;
                    }
                    (&x.declaration, false)
                }
                Statement::ExportDeclaration(x) => (&x.declaration, true),
                _ => match st.as_declaration() {
                    Some(d) => (d, false),
                    None => return not_a_declaration(st),
                },
            };
            match decl {
                Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
                    d.host_decls.push((f, None))
                }
                Declaration::TSNamespaceDeclaration(n) => self.namespace(n, &mut d)?,
                Declaration::FunctionDeclaration(f) => d.funcs.push((f, exported)),
                Declaration::ClassDeclaration(c) if c.declare && c.type_parameters.is_some() => {
                    let Some(id) = &c.id else {
                        return err(c.span, "resource class needs a name");
                    };
                    let ps = self.type_params(c.type_parameters.as_deref())?;
                    self.gen_type(id.name.as_str(), ps, GenKind::Res(c), id.span)?;
                }
                Declaration::ClassDeclaration(c) if c.declare => d.classes.push(c),
                Declaration::ClassDeclaration(c) => {
                    if exported {
                        return err_rule(
                            c.span,
                            "no-export-class",
                            "classes are not exported: export a function that uses the class",
                        );
                    }
                    let n = self.class_checks(c)?;
                    if c.type_parameters.is_some() {
                        let ps = self.type_params(c.type_parameters.as_deref())?;
                        self.gen_type(n, ps, GenKind::Class(c), c.span)?;
                    } else {
                        d.uclasses.push(c)
                    }
                }
                Declaration::TSTypeAliasDeclaration(t) => {
                    if matches!(
                        t.type_annotation,
                        TSType::TSConditionalType(_) | TSType::TSMappedType(_)
                    ) {
                        self.resolve(&t.type_annotation)?;
                    }
                    if t.type_parameters.is_some() {
                        let ps = self.type_params(t.type_parameters.as_deref())?;
                        let kind = GenKind::Alias(&t.type_annotation);
                        self.gen_type(t.id.name.as_str(), ps, kind, t.span)?;
                    } else {
                        d.aliases
                            .push((t.id.name.as_str(), &t.type_annotation, t.id.span))
                    }
                }
                Declaration::TSInterfaceDeclaration(i) => {
                    if !i.extends.is_empty() {
                        return err(i.span, "interface extends is not supported");
                    }
                    if i.type_parameters.is_some() {
                        let ps = self.type_params(i.type_parameters.as_deref())?;
                        self.gen_type(i.id.name.as_str(), ps, GenKind::Iface(i), i.span)?;
                    } else {
                        d.ifaces.push(i)
                    }
                }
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
        Ok(d)
    }

    fn namespace(&mut self, n: &'s TSNamespaceDeclaration<'s>, d: &mut Decls<'s>) -> R<()> {
        let space = n.id.name.as_str();
        let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
            return err_rule(
                n.id.span,
                NAMESPACE_RULE,
                format!("a namespace is one name: write `declare namespace {space} {{ ... }}`"),
            );
        };
        if !n.declare || n.kind != TSNamespaceDeclarationKind::Namespace {
            return err_rule(
                n.span,
                NAMESPACE_RULE,
                format!(
                    "a namespace only declares the functions a host gives: write `declare namespace {space} {{ function f(...): T; }}`"
                ),
            );
        }
        if !self.spaces.contains(space) && self.taken(space) {
            return err(n.id.span, format!("`{space}` is already defined"));
        }
        self.spaces.insert(space);
        for st in &b.body {
            let decl = match st {
                Statement::ExportDeclaration(x) => Some(&x.declaration),
                _ => st.as_declaration(),
            };
            match decl {
                Some(Declaration::FunctionDeclaration(f)) if f.body.is_none() => {
                    d.host_decls.push((f, Some(space)));
                }
                _ => {
                    return err_rule(
                        st.span(),
                        NAMESPACE_RULE,
                        format!(
                            "`declare namespace {space}` holds only the host's functions, `function f(...): T;`: declare classes, types and constants at top level"
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    fn gen_type(
        &mut self,
        n: &'s str,
        params: Vec<&'s str>,
        kind: GenKind<'s>,
        span: Span,
    ) -> R<()> {
        if self.gtypes.contains_key(n) || self.spaces.contains(n) {
            return err(span, format!("`{n}` is already defined"));
        }
        Rc::make_mut(&mut self.gtypes).insert(n, GenDecl { params, kind });
        Ok(())
    }

    fn class_checks(&self, c: &'s Class<'s>) -> R<&'s str> {
        let Some(id) = &c.id else {
            return err(c.span, "class needs a name");
        };
        if c.heritage.is_some() {
            return err_rule(
                c.span,
                "no-extends",
                "class inheritance (`extends`) is not supported: keep the other object in a field, or use a union with `kind`",
            );
        }
        if !c.implements.is_empty() {
            return err_rule(
                c.span,
                "no-implements",
                "`implements` is not supported: a class is checked by its own fields and methods",
            );
        }
        if c.r#abstract {
            return err_rule(
                c.span,
                "no-abstract",
                "abstract classes are not supported (there is no inheritance)",
            );
        }
        if !c.decorators.is_empty() {
            return err(c.span, "decorators are not supported");
        }
        Ok(id.name.as_str())
    }

    fn fresh(&self, n: &str, span: Span) -> R<()> {
        if self.gtypes.contains_key(n) || self.aliases.contains_key(n) || self.spaces.contains(n) {
            return err(span, format!("`{n}` is already defined"));
        }
        Ok(())
    }

    fn register(&mut self, d: &Decls<'s>) -> R<()> {
        for (name, t, span) in &d.aliases {
            if self.gtypes.contains_key(name) || self.spaces.contains(name) {
                return err(*span, format!("`{name}` is already defined"));
            }
            let a = self.register_alias(name, t);
            self.aliases.insert(name, a);
        }
        for i in &d.ifaces {
            self.fresh(i.id.name.as_str(), i.id.span)?;
            self.structs.push(Rc::new(StructDef {
                name: i.id.name.to_string(),
                fields: vec![],
                cls: None,
                ro: vec![],
            }));
            self.aliases
                .insert(i.id.name.as_str(), Alias::Struct(self.structs.len() - 1));
        }
        for c in &d.classes {
            let Some(id) = &c.id else {
                return err(c.span, "resource class needs a name");
            };
            self.fresh(id.name.as_str(), id.span)?;
            self.resources.push(ResDef {
                name: id.name.to_string(),
                methods: vec![],
                drop_idx: 0,
                asy_methods: vec![],
            });
            self.aliases
                .insert(id.name.as_str(), Alias::Res(self.resources.len() - 1));
        }
        for c in &d.uclasses {
            let n = self.class_checks(c)?;
            if let Some(id) = &c.id {
                self.fresh(n, id.span)?;
            }
            self.structs.push(Rc::new(StructDef {
                name: n.to_owned(),
                fields: vec![],
                cls: Some(self.classes.len()),
                ro: vec![],
            }));
            self.classes.push(Rc::new(ClassDef {
                st: self.structs.len() - 1,
                methods: vec![],
                ctor: 0,
                ctor_params: vec![],
                readonly: vec![],
                private: vec![],
            }));
            self.aliases
                .insert(n, Alias::Struct(self.structs.len() - 1));
        }
        Ok(())
    }

    fn name_alias_lits(&mut self, name: &str, t: &'s TSType<'s>, span: Span) -> R<()> {
        let Ty::Lits(i) = self.resolve(t)? else {
            return Ok(());
        };
        match &self.lits[i].name {
            Some(other) if other != name => err_rule(
                span,
                "one-name-per-union",
                format!("`{name}` has the same literals as `{other}`: use `{other}`"),
            ),
            Some(_) => Ok(()),
            None => {
                self.lits[i].name = Some(name.to_owned());
                Ok(())
            }
        }
    }

    fn fill(&mut self, d: &Decls<'s>) -> R<()> {
        for (name, t, span) in &d.aliases {
            if crate::lits::is_lit_union(t) {
                self.name_alias_lits(name, t, *span)?;
            }
        }
        for (name, t, _) in &d.aliases {
            match (self.aliases.get(name), t) {
                (Some(Alias::Struct(i)), TSType::TSTypeLiteral(l)) => {
                    let i = *i;
                    let (f, ro) = self.fields(&l.members, None)?;
                    Rc::make_mut(&mut self.structs[i]).fields = f;
                    Rc::make_mut(&mut self.structs[i]).ro = ro;
                }
                (Some(Alias::Union(i)), TSType::TSUnionType(u)) => {
                    let i = *i;
                    self.unions[i].variants = self.variants(u)?;
                }
                _ => {}
            }
        }
        for i in &d.ifaces {
            let idx = match self.aliases.get(i.id.name.as_str()) {
                Some(Alias::Struct(x)) => *x,
                _ => unreachable!(),
            };
            let (f, ro) = self.fields(&i.body.body, None)?;
            Rc::make_mut(&mut self.structs[idx]).fields = f;
            Rc::make_mut(&mut self.structs[idx]).ro = ro;
        }
        for (ci, c) in d.uclasses.iter().enumerate() {
            self.class_fields(ci, c)?;
        }
        for (ri, c) in d.classes.iter().enumerate() {
            self.res_methods(ri, c)?;
        }
        Ok(())
    }

    pub(crate) fn variants(&mut self, u: &'s TSUnionType<'s>) -> R<Vec<Variant>> {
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
        Ok(vs)
    }

    pub(crate) fn res_methods(&mut self, ri: usize, c: &'s Class<'s>) -> R<()> {
        let rname = self.resources[ri].name.clone();
        for el in &c.body.body {
            let ClassElement::MethodDefinition(m) = el else {
                return err(el.span(), "a resource class only declares methods");
            };
            let PropertyKey::StaticIdentifier(k) = &m.key else {
                return err(m.span, "method names must be identifiers");
            };
            if m.value.type_parameters.is_some() {
                return err_rule(
                    m.span,
                    "no-generic-methods",
                    "generic methods are not supported yet: give the resource the type parameter, `declare class R<T>`",
                );
            }
            let (params, ret, promise, mut narrow) = self.decl_sig(&m.value, true)?;
            let iname = format!("[method]{rname}.{}", k.name);
            self.host_fn_params(&m.value, &iname, &params, &ret, promise)?;
            let mut all = vec![Ty::Res(ri)];
            all.extend(params.iter().cloned());
            narrow.params.insert(0, None);
            if promise {
                let sig = self.async_import(m.span, &iname, &all, &ret, narrow)?;
                self.resources[ri]
                    .asy_methods
                    .push((k.name.to_string(), FnSig { params, ..sig }));
                continue;
            }
            let (mut pv, mut rv) = self.host_sig(&all, &ret);
            self.narrow_sig(m.span, &iname, &all, narrow, &mut pv, &mut rv)?;
            self.wit_imports.push((iname.clone(), all, ret.clone()));
            let idx = self.add_import(Import {
                name: iname,
                params: pv,
                results: rv,
            });
            self.resources[ri]
                .methods
                .push((k.name.to_string(), idx, params, ret));
        }
        self.wit_imports.push((
            format!("[resource-drop]{rname}"),
            vec![Ty::Res(ri)],
            Ty::Void,
        ));
        let idx = self.add_import(Import {
            name: format!("[resource-drop]{rname}"),
            params: vec![ValType::I32],
            results: vec![],
        });
        self.resources[ri].drop_idx = idx;
        Ok(())
    }

    pub(crate) fn host_decl(&mut self, f: &'s Function<'s>, name: &str) -> R<FnSig> {
        let (params, ret, promise, narrow) = self.decl_sig(f, true)?;
        self.host_fn_params(f, name, &params, &ret, promise)?;
        if !promise {
            let (mut pv, mut rv) = self.host_sig(&params, &ret);
            self.narrow_sig(f.span, name, &params, narrow, &mut pv, &mut rv)?;
            self.wit_imports
                .push((name.to_owned(), params.clone(), ret.clone()));
            let idx = self.add_import(Import {
                name: name.to_owned(),
                params: pv,
                results: rv,
            });
            return Ok(FnSig {
                idx,
                params,
                ret,
                asy: None,
            });
        }
        self.async_import(f.span, name, &params, &ret, narrow)
    }

    fn async_import(
        &mut self,
        span: Span,
        name: &str,
        params: &[Ty],
        ret: &Ty,
        narrow: Narrow,
    ) -> R<FnSig> {
        let (mut pv, mut none) = self.host_sig(params, &Ty::Void);
        let at_result = Narrow {
            params: vec![],
            ret: narrow.ret,
        };
        let at_call = Narrow {
            params: narrow.params,
            ret: None,
        };
        self.narrow_sig(span, name, params, at_call, &mut pv, &mut none)?;
        self.wit_imports
            .push((name.to_owned(), params.to_vec(), Ty::Void));
        self.wit_imports
            .push((format!("[result]{name}"), vec![], ret.clone()));
        let (rp, mut rv) = self.host_sig(&[], ret);
        let rname = format!("[result]{name}");
        self.narrow_sig(span, &rname, &[], at_result, &mut [], &mut rv)?;
        let idx = self.add_import(Import {
            name: name.to_owned(),
            params: pv,
            results: vec![ValType::I32],
        });
        let ridx = self.add_import(Import {
            name: format!("[result]{name}"),
            params: rp,
            results: rv,
        });
        Ok(FnSig {
            idx,
            params: params.to_vec(),
            ret: ret.clone(),
            asy: Some(AsyncSig::Host { result: ridx }),
        })
    }

    fn taken(&self, name: &str) -> bool {
        self.fns.contains_key(name)
            || self.spaces.contains(name)
            || self.host_fns.contains_key(name)
            || self.gfns.contains_key(name)
            || builtin(name)
            || self.aliases.contains_key(name)
            || self.gtypes.contains_key(name)
            || self.const_names.contains_key(name)
    }

    fn host_decls(&mut self, d: &Decls<'s>) -> R<()> {
        for (f, space) in &d.host_decls {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let name = match space {
                Some(sp) => self.qualify(sp, id.name.as_str()),
                None => id.name.as_str(),
            };
            if self.taken(name) {
                return err(id.span, format!("`{name}` is already defined"));
            }
            if f.type_parameters.is_some() {
                let params = self.type_params(f.type_parameters.as_deref())?;
                Rc::make_mut(&mut self.gfns).insert(
                    name,
                    GenFn {
                        f,
                        params,
                        host: true,
                    },
                );
                continue;
            }
            let sig = self.host_decl(f, name)?;
            Rc::make_mut(&mut self.host_fns).insert(name, sig);
        }
        Ok(())
    }

    fn funcs(&mut self, d: &Decls<'s>, exports: &mut Vec<(String, u32)>) -> R<()> {
        for (f, exported) in &d.funcs {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let name = id.name.as_str();
            if self.taken(name) {
                return err(id.span, format!("`{name}` is already defined"));
            }
            if f.type_parameters.is_some() {
                if *exported {
                    return err_rule(
                        id.span,
                        "no-generic-export",
                        format!(
                            "an exported function cannot be generic, because the host calls it with fixed types: export a function that calls `{name}<...>` with the types it needs"
                        ),
                    );
                }
                let params = self.type_params(f.type_parameters.as_deref())?;
                Rc::make_mut(&mut self.gfns).insert(
                    name,
                    GenFn {
                        f,
                        params,
                        host: false,
                    },
                );
                continue;
            }
            let shape = self.fn_sig(f)?;
            if *exported {
                self.export_crossing(f, &shape.0, &shape.1)?;
            }
            let ex = if *exported { Some(&mut *exports) } else { None };
            let sig = self.push_fn(f, name, shape, None, ex);
            Rc::make_mut(&mut self.fns).insert(name, sig);
        }
        Ok(())
    }

    fn needs_wrapper(&self, params: &[Ty], ret: &Ty) -> bool {
        let flat: usize = params.iter().map(|t| self.cflat(t).len()).sum();
        flat > MAX_FLAT_PARAMS
            || params
                .iter()
                .chain([ret])
                .any(|t| *t == Ty::Str || is_compound(t))
            || params.iter().any(|t| matches!(t, Ty::Lits(_) | Ty::Bool))
    }

    pub(crate) fn program(&mut self, p: &'s Program<'s>, preset: Vec<Import>) -> R<Vec<u8>> {
        let d = self.collect(p)?;
        self.register(&d)?;
        self.fill(&d)?;
        self.host_decls(&d)?;
        let at = self.imports.len();
        self.imports.extend(preset);
        self.reserved = (at, self.imports.len());
        let generic_res = self
            .gtypes
            .values()
            .any(|g| matches!(g.kind, GenKind::Res(_)));
        if !self.resources.is_empty() || generic_res {
            self.keep_idx = Some(self.imports.len() as u32);
            self.imports.push(Import {
                name: "__keep".into(),
                params: vec![ValType::I32],
                results: vec![],
            });
        }
        self.module_consts(&d.consts)?;
        self.fb = self.imports.len() as u32;
        self.fb_ready = true;
        let base = self.fb + N_HELPERS;
        let mut exports = vec![];
        self.funcs(&d, &mut exports)?;
        for (ci, c) in d.uclasses.iter().enumerate() {
            self.class_jobs(ci, c)?;
        }
        self.flush_classes()?;
        let mut types = vec![];
        let mut bodies = vec![];
        let mut ltypes = vec![];
        let mut lbodies = vec![];
        let mut made = vec![];
        let mut lmade = vec![];
        let (mut ji, mut li) = (0, 0);
        loop {
            if ji < self.jobs.len() {
                let job = Rc::clone(&self.jobs[ji]);
                ji += 1;
                self.made = None;
                let (t, b) = self.unit(|s| s.job((*job).clone()))?;
                types.push(t);
                bodies.push(b);
                made.push(self.made.take());
            } else if li < self.lifts.len() {
                let g = self.lifts[li].gcx.clone();
                self.made = None;
                let (t, b) = self.unit(|s| s.in_gen(g.clone(), |s| s.lift_fn(li)))?;
                li += 1;
                ltypes.push(t);
                lbodies.push(b);
                lmade.push(self.made.take());
            } else {
                break;
            }
        }
        if !self.late.is_empty() {
            return Ok(vec![]);
        }
        let lift_base = base + self.jobs.len() as u32;
        types.extend(ltypes);
        bodies.extend(lbodies);
        let lifts_from = made.len();
        made.extend(lmade);
        self.spend_on_entry(base, lifts_from, made, &mut bodies);
        let mut next = lift_base + self.lifts.len() as u32;
        for (name, k) in self.fn_exports.clone() {
            let mut made = vec![(name.clone(), self.call_export(k))];
            if self.fn_types[k].asy {
                made.push((format!("{name}$resume"), self.kept_resume(k)));
                made.push((format!("{name}$result"), self.kept_result(k)));
            }
            for (n, (t, b)) in made {
                types.push(t);
                bodies.push(b);
                exports.push((n, next));
                next += 1;
            }
        }
        for ex in &mut exports {
            let Some((params, ret)) = self.boundary.get(&ex.0).cloned() else {
                continue;
            };
            if !self.needs_wrapper(&params, &ret) {
                continue;
            }
            let inner = types[(ex.1 - base) as usize].clone();
            let (t, b) = self.export_wrapper(ex.1, &params, &ret, inner);
            types.push(t);
            bodies.push(b);
            ex.1 = next;
            next += 1;
        }
        self.finish(types, bodies, exports, lift_base)
    }

    fn job(&mut self, job: Job<'s>) -> R<(Sig, WFunction)> {
        Ok(match job {
            Job::Plain { f, sig, this, gcx } => {
                let mut p: Vec<ValType> = if this.is_some() {
                    vec![ValType::I32]
                } else {
                    vec![]
                };
                p.extend(sig.params.iter().flat_map(Ty::vals));
                let body = self.in_gen(gcx, |s| s.function(f, &sig, this))?;
                ((p, sig.ret.vals()), body)
            }
            Job::Ctor { cls, c, gcx } => {
                let p: Vec<ValType> = self.classes[cls]
                    .ctor_params
                    .iter()
                    .flat_map(Ty::vals)
                    .collect();
                let body = self.in_gen(gcx, |s| s.ctor(cls, c))?;
                ((p, vec![ValType::I32]), body)
            }
            Job::ABody {
                f,
                sig,
                this,
                frame,
                gcx,
            } => {
                let body = self.in_gen(gcx, |s| s.async_body(f, &sig, this, frame))?;
                ((vec![ValType::I32], vec![]), body)
            }
            Job::AStart { sig, frame, this } => {
                let mut p: Vec<ValType> = if this.is_some() {
                    vec![ValType::I32]
                } else {
                    vec![]
                };
                p.extend(sig.params.iter().flat_map(Ty::vals));
                ((p, vec![ValType::I32]), self.async_start(&sig, frame, this))
            }
            Job::KBody {
                f,
                sig,
                caps,
                frame,
                gcx,
            } => {
                let body = self.in_gen(gcx, |s| s.kept_body(f, &sig, &caps, frame))?;
                ((vec![ValType::I32], vec![]), body)
            }
            Job::AResult { ret, frame } => {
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
        })
    }

    pub(crate) fn class_jobs(&mut self, ci: usize, c: &'s Class<'s>) -> R<()> {
        let st = self.classes[ci].st;
        let cname = self.structs[st].name.clone();
        let mut ctor_params = vec![];
        let mut ctor_defaults = vec![];
        for el in &c.body.body {
            let ClassElement::MethodDefinition(m) = el else {
                continue;
            };
            let PropertyKey::StaticIdentifier(k) = &m.key else {
                return err(m.span, "method names must be plain identifiers");
            };
            self.method_checks(m)?;
            match m.kind {
                MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                    return err_rule(
                        m.span,
                        "no-accessors",
                        "getters and setters are not supported: write a method",
                    );
                }
                MethodDefinitionKind::Constructor => {
                    let (ps, ds) = self.ctor_params(m)?;
                    ctor_params.extend(ps);
                    ctor_defaults.extend(ds);
                }
                MethodDefinitionKind::Method => {
                    self.add_method(ci, &cname, k.name.as_str(), m)?;
                }
            }
        }
        let ctor = self.fb + N_HELPERS + self.jobs.len() as u32;
        Rc::make_mut(&mut self.classes[ci]).ctor = ctor;
        Rc::make_mut(&mut self.classes[ci]).ctor_params = ctor_params;
        self.note_defaults(ctor, ctor_defaults);
        self.jobs.push(Rc::new(Job::Ctor {
            cls: ci,
            c,
            gcx: self.gcx.clone(),
        }));
        Ok(())
    }

    fn ctor_params(
        &mut self,
        m: &'s oxc_ast::ast::MethodDefinition<'s>,
    ) -> R<(Vec<Ty>, Vec<Option<&'s Expression<'s>>>)> {
        if m.value.body.is_none() {
            return err(
                m.span,
                "a class has one constructor, with a body: remove this `constructor(...);` line",
            );
        }
        if m.value.r#async {
            return err(
                m.span,
                "a constructor cannot be async: wait in an async function first, `const v = await f(...);`, then pass `v` to `new`",
            );
        }
        if let Some(r) = &m.value.params.rest {
            return err(r.span, "rest parameters are not supported");
        }
        let mut out = vec![];
        let mut ds = vec![];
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
            let t = self.resolve(&ta.type_annotation)?;
            ds.push(self.param_default(&m.value, prm, &t)?);
            out.push(t);
        }
        Ok((out, ds))
    }

    fn add_method(
        &mut self,
        ci: usize,
        cname: &str,
        mname: &str,
        m: &'s oxc_ast::ast::MethodDefinition<'s>,
    ) -> R<()> {
        let shape = self.fn_sig(&m.value)?;
        let st = self.classes[ci].st;
        if self.classes[ci].methods.iter().any(|x| x.name == mname)
            || self.structs[st].fields.iter().any(|(n, _)| n == mname)
        {
            return err(m.span, format!("`{mname}` is already a member of {cname}"));
        }
        let fname = format!("{cname}.{mname}");
        let sig = self.push_fn(&m.value, &fname, shape, Some(ci), None);
        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
        Rc::make_mut(&mut self.classes[ci]).methods.push(Method {
            name: mname.to_owned(),
            sig,
            private,
        });
        Ok(())
    }

    fn method_checks(&self, m: &'s oxc_ast::ast::MethodDefinition<'s>) -> R<()> {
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
        if m.value.type_parameters.is_some() {
            return err_rule(
                m.span,
                "no-generic-methods",
                "generic methods are not supported yet: give the class the type parameter, `class C<T>`, or write a top-level generic function",
            );
        }
        Ok(())
    }

    pub(crate) fn push_fn(
        &mut self,
        f: &'s Function<'s>,
        name: &str,
        (params, ret, is_async): (Vec<Ty>, Ty, bool),
        this: Option<usize>,
        exports: Option<&mut Vec<(String, u32)>>,
    ) -> FnSig {
        let base = self.fb + N_HELPERS;
        let gcx = self.gcx.clone();
        if is_async {
            self.structs.push(Rc::new(StructDef {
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
            }));
            let frame = self.structs.len() - 1;
            let body = base + self.jobs.len() as u32;
            let start = body + 1;
            let sig = FnSig {
                idx: start,
                params,
                ret: ret.clone(),
                asy: Some(AsyncSig::App { body, frame }),
            };
            self.jobs.push(Rc::new(Job::ABody {
                f,
                sig: sig.clone(),
                this,
                frame,
                gcx,
            }));
            self.jobs.push(Rc::new(Job::AStart {
                sig: sig.clone(),
                frame,
                this,
            }));
            if let Some(ex) = exports {
                let result = start + 1;
                Rc::make_mut(&mut self.boundary)
                    .insert(name.to_owned(), (sig.params.clone(), Ty::Void));
                Rc::make_mut(&mut self.boundary)
                    .insert(format!("{name}$result"), (vec![], ret.clone()));
                self.jobs.push(Rc::new(Job::AResult { ret, frame }));
                ex.push((name.to_owned(), start));
                ex.push((format!("{name}$resume"), body));
                ex.push((format!("{name}$result"), result));
            }
            sig
        } else {
            let idx = base + self.jobs.len() as u32;
            let sig = FnSig {
                idx,
                params,
                ret,
                asy: None,
            };
            self.jobs.push(Rc::new(Job::Plain {
                f,
                sig: sig.clone(),
                this,
                gcx,
            }));
            let ds = f
                .params
                .items
                .iter()
                .map(|p| p.initializer.as_deref())
                .collect();
            self.note_defaults(idx, ds);
            if let Some(ex) = exports {
                Rc::make_mut(&mut self.boundary)
                    .insert(name.to_owned(), (sig.params.clone(), sig.ret.clone()));
                ex.push((name.to_owned(), idx));
            }
            sig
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
                        return err_rule(
                            p.span,
                            "no-hash-private",
                            "field names must be plain identifiers (no `#private`, no computed names)",
                        );
                    };
                    if p.r#static {
                        return err_rule(
                            p.span,
                            "no-static",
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
                        return err_rule(
                            p.span,
                            "no-function-fields",
                            "function-valued fields are closures, which are not supported: write a method",
                        );
                    }
                    let Some(ta) = &p.type_annotation else {
                        return err(p.span, "a class field needs a type: `name: T`");
                    };
                    let t = self.resolve(&ta.type_annotation)?;
                    if let Ty::Null(inner) = &t
                        && !inner.is_ptr()
                    {
                        return err(
                            p.span,
                            "nullable number, boolean and string-union fields are not supported yet",
                        );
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
        Rc::make_mut(&mut self.structs[st]).fields = fields;
        Rc::make_mut(&mut self.classes[ci]).readonly = ro;
        Rc::make_mut(&mut self.classes[ci]).private = pv;
        Ok(())
    }

    pub(crate) fn promise_of(&mut self, t: &'s TSType<'s>) -> R<Option<Ty>> {
        if let TSType::TSTypeReference(r) = t
            && let TSTypeName::IdentifierReference(id) = &r.type_name
            && id.name.as_str() == "Promise"
        {
            let Some(ta) = &r.type_arguments else {
                return err(r.span, "write `Promise<T>`");
            };
            if ta.params.len() != 1 {
                return err(r.span, "write `Promise<T>`");
            }
            let inner = self.resolve(&ta.params[0])?;
            if let Ty::Null(x) = &inner
                && !x.is_ptr()
            {
                return err_rule(
                    r.span,
                    "async-nullable-number",
                    "an async result cannot be a nullable number yet: return a record, like `Promise<{ v: i64 } | null>`",
                );
            }
            return Ok(Some(inner));
        }
        Ok(None)
    }

    pub(crate) fn fn_sig(&mut self, f: &'s Function<'s>) -> R<(Vec<Ty>, Ty, bool)> {
        if f.generator {
            return err(f.span, "generator functions are not supported");
        }
        if f.this_param.is_some() {
            return err(f.span, "`this` parameters are not supported");
        }
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            let t = self.resolve(&ta.type_annotation)?;
            self.param_default(f, prm, &t)?;
            params.push(t);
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
            (true, None) => return self.needs_promise(rt.type_annotation.span()),
            (false, Some(_)) => return self.needs_async(rt.span, f.span.start),
            (false, None) => self.resolve(&rt.type_annotation)?,
        };
        Ok((params, ret, f.r#async))
    }

    pub(crate) fn decl_sig(
        &mut self,
        f: &'s Function<'s>,
        allow_fn: bool,
    ) -> R<(Vec<Ty>, Ty, bool, Narrow)> {
        self.host_params(f)?;
        let mut params = vec![];
        let mut narrow = Narrow::default();
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            if let Some((n, t)) = self.narrow_of(&ta.type_annotation) {
                params.push(t);
                narrow.params.push(Some(n));
                continue;
            }
            self.fn_ok = allow_fn;
            let t = self.resolve(&ta.type_annotation);
            self.fn_ok = false;
            params.push(t?);
            narrow.params.push(None);
        }
        let Some(rt) = &f.return_type else {
            return err(f.span, "host function needs a return type");
        };
        if let TSType::TSTypeReference(r) = &rt.type_annotation
            && let Some(ta) = &r.type_arguments
            && let TSTypeName::IdentifierReference(id) = &r.type_name
            && id.name == "Promise"
            && let [inner] = ta.params.as_slice()
            && let Some((n, t)) = self.narrow_of(inner)
        {
            narrow.ret = Some(n);
            return Ok((params, t, true, narrow));
        }
        if let Some(t) = self.promise_of(&rt.type_annotation)? {
            return Ok((params, t, true, narrow));
        }
        if let Some((n, t)) = self.narrow_of(&rt.type_annotation) {
            narrow.ret = Some(n);
            return Ok((params, t, false, narrow));
        }
        let ret = self.resolve(&rt.type_annotation)?;
        Ok((params, ret, false, narrow))
    }

    fn narrow_of(&self, t: &TSType<'_>) -> Option<(Num, Ty)> {
        let TSType::TSTypeReference(r) = t else {
            return None;
        };
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return None;
        };
        if r.type_arguments.is_some() || self.aliases.contains_key(id.name.as_str()) {
            return None;
        }
        Num::of(id.name.as_str())
    }

    fn narrow_sig(
        &mut self,
        span: Span,
        name: &str,
        params: &[Ty],
        narrow: Narrow,
        pv: &mut [ValType],
        rv: &mut Vec<ValType>,
    ) -> R<()> {
        if narrow.is_empty() {
            return Ok(());
        }
        let total: usize = params.iter().map(|t| self.cflat(t).len()).sum();
        if total > MAX_FLAT_PARAMS && narrow.params.iter().any(Option::is_some) {
            return err_rule(
                span,
                "narrow-at-host",
                format!(
                    "`{name}` passes more than {MAX_FLAT_PARAMS} flat values, so its parameters go through memory, where `f32`, `i32` and `u32` do not go yet: declare them `f64` or `i64`"
                ),
            );
        }
        let mut k = 0;
        for (t, n) in params.iter().zip(&narrow.params) {
            if let Some(n) = n {
                pv[k] = n.val();
            }
            k += self.cflat(t).len();
        }
        if let Some(n) = narrow.ret {
            *rv = vec![n.val()];
        }
        self.narrow.insert(name.to_owned(), narrow);
        Ok(())
    }

    fn export_crossing(&self, f: &'s Function<'s>, params: &[Ty], ret: &Ty) -> R<()> {
        for (prm, t) in f.params.items.iter().zip(params) {
            self.crossing_ok(t, prm.span)?;
        }
        if let Some(rt) = &f.return_type {
            self.crossing_ok(ret, rt.span)?;
        }
        Ok(())
    }

    fn host_fn_params(
        &mut self,
        f: &'s Function<'s>,
        name: &str,
        params: &[Ty],
        ret: &Ty,
        promise: bool,
    ) -> R<()> {
        if let Some(rt) = &f.return_type {
            self.crossing_ok(ret, rt.span)?;
        }
        let lead = usize::from(name.starts_with("[method]"));
        let flat: usize = params.iter().map(|t| self.cflat(t).len()).sum();
        for (i, (prm, t)) in f.params.items.iter().zip(params).enumerate() {
            let Ty::Fn(k) = t else {
                self.crossing_ok(t, prm.span)?;
                continue;
            };
            if flat > MAX_FLAT_PARAMS {
                return err(
                    prm.span,
                    format!(
                        "`{name}` passes more than {MAX_FLAT_PARAMS} flat values, so its parameters go through memory, where a function does not go: pass fewer or smaller values with the function"
                    ),
                );
            }
            if promise {
                return err(
                    prm.span,
                    "an async host function does not take a function yet: declare a host function without `Promise`",
                );
            }
            let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                return err(prm.span, "destructuring is not supported");
            };
            let export = format!("[fn]{name}.{}", b.name);
            self.fn_params.push(crate::abi::FnParam {
                import: name.to_owned(),
                index: lead + i,
                export: export.clone(),
            });
            self.fn_exports.push((export, *k));
        }
        Ok(())
    }

    pub(crate) fn begin_fn(&mut self, ret: &Ty, this: Option<usize>) {
        self.code.clear();
        self.locals.clear();
        self.ck = None;
        self.labels.clear();
        self.scopes = vec![HashMap::new()];
        self.var_types.clear();
        self.ret = ret.clone();
        self.cur_class = this;
        self.in_ctor = false;
        self.unset_until.clear();
        self.asy = None;
        self.guarded = false;
        self.frozen.clear();
        self.ro_init.clear();
        self.body_span = None;
    }

    pub(crate) fn bind(&mut self, name: &str, ty: Ty, idx: u32, mutable: bool) {
        self.var_types.insert(idx, ty.clone());
        self.scopes.last_mut().unwrap().insert(
            name.to_owned(),
            Local {
                ty,
                idx,
                mutable,
                lam: None,
                lit: None,
            },
        );
    }

    pub(crate) fn end_fn(&mut self) -> WFunction {
        self.e(I::End);
        let mut func = WFunction::new(self.locals.iter().map(|v| (1u32, *v)));
        for i in &self.code {
            func.instruction(i);
        }
        self.made = Some(Made::of(&self.code, &self.locals, self.body_span.take()));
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
        self.body_span = Some(f.span);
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
        self.body_span = Some(c.span);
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
            if let ClassElement::PropertyDefinition(p) = el
                && let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value)
            {
                let (off, ft) = self.field(&cty, k.name.as_str(), p.span)?;
                self.e(I::LocalGet(me));
                self.expr_as(v, &ft)?;
                self.store(&ft, off);
                assigned.push(k.name.to_string());
            }
        }
        if let Some(m) = ctor {
            let body = m.value.body.as_ref().unwrap();
            for (n, _) in &self.structs[st].fields {
                if !assigned.contains(n) {
                    self.unset_until.insert(n.clone(), u32::MAX);
                }
            }
            for (n, end) in this_sets(&body.statements) {
                if let Some(until) = self.unset_until.get_mut(n) {
                    *until = (*until).min(end);
                }
                assigned.push(n.to_owned());
            }
            self.stmts(&body.statements)?;
            self.unset_until.clear();
        }
        for (n, _) in self.structs[st].fields.clone() {
            if !assigned.contains(&n) {
                return err_rule(
                    c.span,
                    "field-needs-value",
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

fn this_sets<'a>(body: &'a [Statement<'a>]) -> Vec<(&'a str, u32)> {
    body.iter()
        .filter_map(|s| match s {
            Statement::ExpressionStatement(es) => match &es.expression {
                Expression::AssignmentExpression(a) if a.operator == AssignmentOperator::Assign => {
                    match &a.left {
                        AssignmentTarget::StaticMemberExpression(sm)
                            if matches!(sm.object, Expression::ThisExpression(_)) =>
                        {
                            Some((sm.property.name.as_str(), s.span().end))
                        }
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}
