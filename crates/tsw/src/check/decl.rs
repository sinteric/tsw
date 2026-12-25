use std::rc::Rc;

use oxc_ast::ast::{
    BindingPattern, Class, Declaration, FormalParameter, Function, Program, Statement,
    TSInterfaceDeclaration, TSNamespaceDeclaration, TSNamespaceDeclarationBody,
    TSNamespaceDeclarationKind, TSType, TSUnionType, VariableDeclaration,
};
use oxc_span::{GetSpan, Span};

use crate::files::EXPORT_FORM;
use crate::ir::{Export, Func, FuncId, Host, HostId, Shape};
use crate::syntax::builtin;
use crate::types::{FnSig, Ro, StructDef, Ty, UnionDef, Variant};

use super::flow::Fact;
use super::generic::{GenCx, GenDecl, GenFn, GenKind};
use super::resolve::{Alias, is_lit_union, is_object_union};
use super::{C, Check, Frame, Name, Var, fail, fail_fix};

const NAMESPACE_RULE: &str = "namespace-for-host";
const TOP_LEVEL: &str = "only functions, classes and types at top level";

#[derive(Default)]
pub(crate) struct Decls<'s> {
    aliases: Vec<(&'s str, &'s TSType<'s>, Span)>,
    ifaces: Vec<&'s TSInterfaceDeclaration<'s>>,
    funcs: Vec<(&'s Function<'s>, bool)>,
    host_decls: Vec<(&'s Function<'s>, Option<&'s str>)>,
    classes: Vec<&'s Class<'s>>,
    uclasses: Vec<&'s Class<'s>>,
    consts: Vec<&'s VariableDeclaration<'s>>,
}

pub(crate) struct Job<'s> {
    pub(crate) func: FuncId,
    pub(crate) gcx: GenCx<'s>,
    pub(crate) work: Work<'s>,
}

#[derive(Clone)]
pub(crate) enum Work<'s> {
    Body {
        f: &'s Function<'s>,
        name: Rc<str>,
        this: Option<usize>,
    },
    Ctor {
        class: usize,
        c: &'s Class<'s>,
    },
}

fn no_body(f: &Function, exported: bool) -> C<()> {
    let at = Span::new(f.span.start, f.span.start);
    fail_fix(
        f.span,
        "valid-syntax",
        "a function needs a body: write `declare function` for one that the host gives",
        (!exported).then(|| (at, "declare ".to_owned())),
    )
}

fn not_a_declaration<T>(st: &Statement<'_>) -> C<T> {
    match st {
        Statement::ExportNamedDeclaration(_)
        | Statement::ExportDefaultDeclaration(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::TSExportAssignment(_)
        | Statement::TSNamespaceExportDeclaration(_) => {
            fail(st.span(), "export-on-declarations", EXPORT_FORM)
        }
        Statement::ImportDeclaration(x) => {
            let spec = x.source.value.as_str().unwrap_or("");
            fail(
                x.source.span,
                "import-from-files",
                format!(
                    "`{spec}` is not a file of this program: compile the program with its files"
                ),
            )
        }
        _ => fail(st.span(), "top-level-declarations", TOP_LEVEL),
    }
}

pub(crate) fn taken_name<T>(span: Span, n: &str) -> C<T> {
    fail(span, "one-definition", format!("`{n}` is already defined"))
}

impl<'s> Check<'s> {
    pub(crate) fn program(&mut self, p: &'s Program<'s>) -> Vec<Export> {
        let mut d = Decls::default();
        for st in &p.body {
            let r = self.collect(st, &mut d);
            self.told(r);
        }
        self.register(&d);
        if !self.diags.is_empty() {
            return vec![];
        }
        self.fill(&d);
        self.host_decls(&d);
        if !self.diags.is_empty() {
            return vec![];
        }
        self.module_consts(&d.consts);
        self.flush_classes();
        let mut exports = vec![];
        for (f, exported) in &d.funcs {
            let r = self.declare_fn(f, *exported, &mut exports);
            self.told(r);
        }
        for (ci, c) in d.uclasses.iter().enumerate() {
            let r = self.class_members(ci, c);
            self.told(r);
        }
        if self.diags.is_empty() {
            self.run_jobs();
        }
        exports
    }

    fn collect(&mut self, st: &'s Statement<'s>, d: &mut Decls<'s>) -> C<()> {
        if let Statement::VariableDeclaration(v) = st {
            d.consts.push(v);
            return Ok(());
        }
        let main = st.span().start >= self.entry_from;
        let (decl, exported) = match st {
            Statement::ExportDeclaration(x) => (&x.declaration, main),
            _ => match st.as_declaration() {
                Some(d) => (d, false),
                None => return not_a_declaration(st),
            },
        };
        match decl {
            Declaration::FunctionDeclaration(f) if f.declare => d.host_decls.push((f, None)),
            Declaration::FunctionDeclaration(f) if f.body.is_none() => {
                return no_body(f, exported);
            }
            Declaration::TSNamespaceDeclaration(n) => self.namespace(n, d)?,
            Declaration::FunctionDeclaration(f) => d.funcs.push((f, exported)),
            Declaration::ClassDeclaration(c) => self.collect_class(c, exported, d)?,
            Declaration::TSTypeAliasDeclaration(t) => {
                let ty = &t.type_annotation;
                if matches!(ty, TSType::TSConditionalType(_) | TSType::TSMappedType(_)) {
                    self.resolve(ty)?;
                }
                let n = t.id.name.as_str();
                if t.type_parameters.is_some() {
                    let ps = self.type_params(t.type_parameters.as_deref())?;
                    self.gen_type(n, ps, GenKind::Alias(ty), t.span)?;
                } else {
                    d.aliases.push((n, ty, t.id.span));
                }
            }
            Declaration::TSInterfaceDeclaration(i) => {
                if !i.extends.is_empty() {
                    return fail(
                        i.span,
                        "no-extends",
                        "interface extends is not supported: write the fields in one `interface` or `type`",
                    );
                }
                if i.type_parameters.is_some() {
                    let ps = self.type_params(i.type_parameters.as_deref())?;
                    self.gen_type(i.id.name.as_str(), ps, GenKind::Iface(i), i.span)?;
                } else {
                    d.ifaces.push(i);
                }
            }
            Declaration::VariableDeclaration(v) if !exported => d.consts.push(v),
            Declaration::VariableDeclaration(v) => {
                return fail(
                    v.span,
                    "no-export-constant",
                    "a constant is not exported: export a function that returns it",
                );
            }
            other => return fail(other.span(), "top-level-declarations", TOP_LEVEL),
        }
        Ok(())
    }

    fn collect_class(&mut self, c: &'s Class<'s>, exported: bool, d: &mut Decls<'s>) -> C<()> {
        let generic = c.type_parameters.is_some();
        if c.declare {
            let Some(id) = &c.id else {
                return fail(c.span, "valid-syntax", "resource class needs a name");
            };
            if !generic {
                d.classes.push(c);
                return Ok(());
            }
            let ps = self.type_params(c.type_parameters.as_deref())?;
            return self.gen_type(id.name.as_str(), ps, GenKind::Res(c), id.span);
        }
        if exported {
            return fail(
                c.span,
                "no-export-class",
                "classes are not exported: export a function that uses the class",
            );
        }
        let n = self.class_checks(c)?;
        if generic {
            let ps = self.type_params(c.type_parameters.as_deref())?;
            return self.gen_type(n, ps, GenKind::Class(c), c.span);
        }
        d.uclasses.push(c);
        Ok(())
    }

    fn namespace(&mut self, n: &'s TSNamespaceDeclaration<'s>, d: &mut Decls<'s>) -> C<()> {
        let space = n.id.name.as_str();
        let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
            return fail(
                n.id.span,
                NAMESPACE_RULE,
                format!("a namespace is one name: write `declare namespace {space} {{ ... }}`"),
            );
        };
        if !n.declare || n.kind != TSNamespaceDeclarationKind::Namespace {
            return fail(
                n.span,
                NAMESPACE_RULE,
                format!(
                    "a namespace only declares the functions a host gives: write `declare namespace {space} {{ function f(...): T; }}`"
                ),
            );
        }
        if self.gtypes.contains_key(space) {
            return taken_name(n.id.span, space);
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
                    return fail(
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
    ) -> C<()> {
        if self.gtypes.contains_key(n) || self.spaces.contains(n) {
            return taken_name(span, n);
        }
        self.gtypes.insert(n, GenDecl { params, kind });
        Ok(())
    }

    fn fresh(&self, n: &str, span: Span) -> C<()> {
        if self.gtypes.contains_key(n) || self.aliases.contains_key(n) || self.spaces.contains(n) {
            return taken_name(span, n);
        }
        Ok(())
    }

    pub(crate) fn new_struct(&mut self, name: &str, cls: Option<usize>) -> usize {
        self.t.structs.push(Rc::new(StructDef {
            name: name.to_owned(),
            fields: vec![],
            cls,
            ro: vec![],
        }));
        self.t.structs.len() - 1
    }

    pub(crate) fn new_union(&mut self, name: &str) -> usize {
        self.t.unions.push(Rc::new(UnionDef {
            name: name.to_owned(),
            variants: vec![],
        }));
        self.t.unions.len() - 1
    }

    fn register(&mut self, d: &Decls<'s>) {
        for (name, t, span) in &d.aliases {
            let r = self.fresh(name, *span);
            if self.told(r).is_none() {
                continue;
            }
            let a = match t {
                TSType::TSTypeLiteral(_) => Alias::Struct(self.new_struct(name, None)),
                TSType::TSUnionType(u) if is_object_union(u) => Alias::Union(self.new_union(name)),
                _ => Alias::Plain(t),
            };
            self.aliases.insert(name, a);
        }
        for i in &d.ifaces {
            let n = i.id.name.as_str();
            let r = self.fresh(n, i.id.span);
            if self.told(r).is_some() {
                let st = self.new_struct(n, None);
                self.aliases.insert(n, Alias::Struct(st));
            }
        }
        for c in &d.classes {
            let Some(id) = &c.id else { continue };
            let n = id.name.as_str();
            let r = self.fresh(n, id.span);
            if self.told(r).is_some() {
                let ri = self.new_resource(n);
                self.aliases.insert(n, Alias::Res(ri));
            }
        }
        for c in &d.uclasses {
            let Some(id) = &c.id else { continue };
            let n = id.name.as_str();
            let r = self.fresh(n, id.span);
            if self.told(r).is_some() {
                let st = self.new_class(n);
                self.aliases.insert(n, Alias::Struct(st));
            }
        }
    }

    fn name_alias_lits(&mut self, name: &str, t: &'s TSType<'s>, span: Span) -> C<()> {
        let Ty::Lits(i) = self.resolve(t)? else {
            return Ok(());
        };
        match &self.t.lits[i].name {
            Some(other) if other != name => fail(
                span,
                "one-name-per-union",
                format!("`{name}` has the same literals as `{other}`: use `{other}`"),
            ),
            Some(_) => Ok(()),
            None => {
                self.t.lits[i].name = Some(name.to_owned());
                Ok(())
            }
        }
    }

    fn fill(&mut self, d: &Decls<'s>) {
        for (name, t, span) in &d.aliases {
            if is_lit_union(t) {
                let r = self.name_alias_lits(name, t, *span);
                self.told(r);
            }
        }
        for (name, t, _) in &d.aliases {
            let r = match (self.aliases.get(name).copied(), t) {
                (Some(Alias::Struct(i)), TSType::TSTypeLiteral(l)) => {
                    self.fill_struct(i, &l.members)
                }
                (Some(Alias::Union(i)), TSType::TSUnionType(u)) => self.fill_union(i, u),
                (_, t) => self.resolve(t).map(|_| ()),
            };
            self.told(r);
        }
        for i in &d.ifaces {
            if let Some(Alias::Struct(x)) = self.aliases.get(i.id.name.as_str()).copied() {
                let r = self.fill_struct(x, &i.body.body);
                self.told(r);
            }
        }
        for (ci, c) in d.uclasses.iter().enumerate() {
            let r = self.class_fields(ci, c);
            self.told(r);
        }
        for (ri, c) in d.classes.iter().enumerate() {
            let r = self.res_methods(ri, c);
            self.told(r);
        }
    }

    pub(crate) fn fill_struct(
        &mut self,
        i: usize,
        members: &'s [oxc_ast::ast::TSSignature<'s>],
    ) -> C<()> {
        let (fields, ro) = self.fields(members, None)?;
        let st = Rc::make_mut(&mut self.t.structs[i]);
        st.fields = fields;
        st.ro = ro;
        Ok(())
    }

    pub(crate) fn fill_union(&mut self, i: usize, u: &'s TSUnionType<'s>) -> C<()> {
        let mut vs: Vec<Variant> = vec![];
        for m in &u.types {
            let TSType::TSTypeLiteral(l) = m else {
                unreachable!("an object union holds object types");
            };
            let mut kind = None;
            let (fields, ro) = self.fields(&l.members, Some(&mut kind))?;
            let Some(kind) = kind else {
                return fail(
                    l.span,
                    "kind-in-unions",
                    "each union member needs `kind: \"...\"`",
                );
            };
            if vs.iter().any(|v| v.kind == kind) {
                return fail(
                    l.span,
                    "one-definition",
                    format!("duplicate kind \"{kind}\""),
                );
            }
            vs.push(Variant { kind, fields, ro });
        }
        Rc::make_mut(&mut self.t.unions[i]).variants = vs;
        Ok(())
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

    fn host_decls(&mut self, d: &Decls<'s>) {
        for (f, space) in &d.host_decls {
            let r = self.host_fn(f, *space);
            self.told(r);
        }
    }

    fn host_fn(&mut self, f: &'s Function<'s>, space: Option<&'s str>) -> C<()> {
        let Some(id) = &f.id else {
            return fail(f.span, "valid-syntax", "function needs a name");
        };
        let name = match space {
            Some(sp) => self.qualify(sp, id.name.as_str()),
            None => id.name.as_str(),
        };
        if self.taken(name) {
            return taken_name(id.span, name);
        }
        if f.type_parameters.is_some() {
            let params = self.type_params(f.type_parameters.as_deref())?;
            let host = true;
            self.gfns.insert(name, GenFn { f, params, host });
            return Ok(());
        }
        let h = self.host_decl(f, name)?;
        self.host_fns.insert(name, h);
        Ok(())
    }

    pub(crate) fn new_host(&mut self, host: Host) -> HostId {
        match self.hosts.iter().position(|h| h.name == host.name) {
            Some(h) => h,
            None => {
                self.hosts.push(host);
                self.hosts.len() - 1
            }
        }
    }

    pub(crate) fn host_decl(&mut self, f: &'s Function<'s>, name: &str) -> C<HostId> {
        let sig = self.host_sig(f)?;
        self.crossing_sig(f, &sig)?;
        Ok(self.new_host(Host {
            name: name.to_owned(),
            params: sig.params,
            ret: sig.ret,
            asy: sig.asy,
        }))
    }

    pub(crate) fn crossing_sig(&self, f: &'s Function<'s>, sig: &FnSig) -> C<()> {
        for (prm, t) in f.params.items.iter().zip(&sig.params) {
            self.crossing_ok(t, prm.span)?;
        }
        if let Some(rt) = &f.return_type {
            self.crossing_ok(&sig.ret, rt.span)?;
        }
        Ok(())
    }

    fn declare_fn(
        &mut self,
        f: &'s Function<'s>,
        exported: bool,
        exports: &mut Vec<Export>,
    ) -> C<()> {
        let Some(id) = &f.id else {
            return fail(f.span, "valid-syntax", "function needs a name");
        };
        let name = id.name.as_str();
        if self.taken(name) {
            return taken_name(id.span, name);
        }
        if f.type_parameters.is_some() {
            if exported {
                return fail(
                    id.span,
                    "no-generic-export",
                    format!(
                        "an exported function cannot be generic, because the host calls it with fixed types: export a function that calls `{name}<...>` with the types it needs"
                    ),
                );
            }
            let params = self.type_params(f.type_parameters.as_deref())?;
            let host = false;
            self.gfns.insert(name, GenFn { f, params, host });
            return Ok(());
        }
        let sig = self.fn_sig(f)?;
        if exported {
            self.crossing_sig(f, &sig)?;
        }
        let func = self.push_fn(f, name, sig, None);
        self.fns.insert(name, func);
        if exported {
            exports.push(Export {
                name: name.to_owned(),
                func,
            });
        }
        Ok(())
    }

    pub(crate) fn reserve(&mut self, sig: Rc<FnSig>) -> FuncId {
        self.done.push(None);
        self.sigs.push(sig);
        self.done.len() - 1
    }

    pub(crate) fn push_fn(
        &mut self,
        f: &'s Function<'s>,
        name: &str,
        sig: FnSig,
        this: Option<usize>,
    ) -> FuncId {
        let func = self.reserve(Rc::new(sig));
        let ds: Vec<_> = f
            .params
            .items
            .iter()
            .map(|p| p.initializer.as_deref())
            .collect();
        self.note_defaults(func, ds);
        let work = Work::Body {
            f,
            name: name.into(),
            this,
        };
        let gcx = self.gcx.clone();
        self.jobs.push(Job { func, gcx, work });
        func
    }

    fn run_jobs(&mut self) {
        let mut at = 0;
        while at < self.jobs.len() {
            let Job { func, gcx, work } = &self.jobs[at];
            let (func, gcx, work) = (*func, gcx.clone(), work.clone());
            at += 1;
            self.heads.clear();
            let sig = Rc::clone(&self.sigs[func]);
            let r = self.in_gen(gcx, |s| {
                Ok(match work {
                    Work::Body { f, name, this } => s.function(f, &name, &sig, this),
                    Work::Ctor { class, c } => s.ctor(class, c, &sig),
                })
            });
            if let Some(done) = self.told(r) {
                self.done[func] = Some(done);
            }
        }
    }

    pub(crate) fn bind_param(
        &mut self,
        prm: &'s FormalParameter<'s>,
        t: &Fact,
    ) -> crate::ir::LocalId {
        let id = self.new_local(t.ty.clone());
        let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
            let r = fail(
                prm.span,
                "plain-parameters",
                "destructuring is not supported in a parameter: name it, and take the fields in the body",
            );
            self.told::<()>(r);
            return id;
        };
        if let Some(sym) = b.symbol_id.get() {
            let v = Var {
                id,
                mutable: false,
                last: 0,
                read: None,
                known: t.known.clone(),
                fixed: None,
                ro_init: None,
                frozen: false,
            };
            self.f().names.insert(sym, Name::Var(v));
        }
        id
    }

    fn function(
        &mut self,
        f: &'s Function<'s>,
        name: &str,
        sig: &FnSig,
        this: Option<usize>,
    ) -> Func {
        self.frames.push(Frame::new());
        let mut params = vec![];
        if let Some(ci) = this {
            let me = Ty::Struct(self.t.classes[ci].st, Ro::Mut);
            let id = self.new_local(me);
            let fr = self.f();
            fr.this = Some(id);
            fr.class = Some(ci);
            params.push(id);
        }
        for (prm, t) in f.params.items.iter().zip(&sig.params) {
            params.push(self.bind_param(prm, &Fact::bare(t.clone())));
        }
        self.f().asy = sig.asy;
        let mut body = vec![];
        if let Some(b) = &f.body {
            body = self.fn_body(&b.statements, &sig.ret, f.span);
        }
        let fr = self.frames.pop().expect("the frame pushed above");
        Func {
            name: name.to_owned(),
            span: f.span,
            shape: Shape::Plain,
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret: sig.ret.clone(),
            asy: sig.asy,
            body,
        }
    }
}
