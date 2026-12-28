use std::rc::Rc;

use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Class, Declaration, Expression, Function, Program,
    PropertyDefinition, Statement, StringLiteral, TSInterfaceDeclaration, TSNamespaceDeclaration,
    TSNamespaceDeclarationBody, TSNamespaceDeclarationKind, TSType, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::files::{EXPORT_FORM, file_mark, unsealed};
use crate::ir::{Export, Expr, Func, FuncId, Host, HostId, Kind, LocalId, Shape, Stmt};
use crate::syntax::{builtin, unparen};
use crate::types::{FnSig, Ro, Ty};
use crate::wit::Wit;

use super::arrows::Given;
use super::destructure::{From, Holds};
use super::flow::Fact;
use super::generic::{GenCx, GenDecl, GenFn, GenKind};
use super::given::GIVEN;
use super::infer::Code;
use super::inherit::ERROR;
use super::json::Coder;
use super::left_out::{no_enum, one_signature};
use super::named::param_names;
use super::objects::{Body, parts_of};
use super::params::Params;
use super::resolve::{Alias, is_lit_union};
use super::sigs::host_rest;
use super::stmt::NewVar;
use super::values::Lift;
use super::{C, Check, Fail, Frame, Goal, fail, fail_fix};

const NAMESPACE_RULE: &str = "namespace-for-host";
const TOP_LEVEL: &str = "only functions, classes and types at top level";

#[derive(Default)]
pub(crate) struct Decls<'s> {
    aliases: Vec<(&'s str, &'s TSType<'s>, Span)>,
    ifaces: Vec<&'s TSInterfaceDeclaration<'s>>,
    funcs: Vec<Named<'s>>,
    host_decls: Vec<(&'s Function<'s>, Option<&'s str>)>,
    classes: Vec<&'s Class<'s>>,
    uclasses: Vec<&'s Class<'s>>,
    consts: Vec<&'s VariableDeclaration<'s>>,
}

struct Named<'s> {
    name: &'s str,
    span: Span,
    code: Code<'s>,
    exported: bool,
}

pub(crate) struct Job<'s> {
    pub(crate) func: FuncId,
    pub(crate) gcx: GenCx<'s>,
    pub(crate) work: Work<'s>,
    pub(crate) ran: bool,
}

impl Job<'_> {
    pub(crate) fn named(&self) -> (Rc<str>, Span) {
        match &self.work {
            Work::Body { code, name, .. } => (Rc::clone(name), code.named_at()),
            Work::Ctor { c, .. } | Work::Init { c, .. } => ("constructor".into(), c.span),
            Work::Fields { c, .. } => ("a field".into(), c.span),
            Work::Field { p, .. } => ("a field".into(), p.span),
            Work::Json(coder) => ("JSON".into(), coder.span),
            Work::Value(l) => ("function value".into(), l.code.span()),
        }
    }

    pub(crate) fn code_span(&self) -> Option<Span> {
        match &self.work {
            Work::Body { code, .. } => Some(code.span()),
            Work::Value(l) => Some(l.code.span()),
            Work::Ctor { c, .. } | Work::Init { c, .. } | Work::Fields { c, .. } => Some(c.span),
            Work::Field { p, .. } => Some(p.span),
            Work::Json(_) => None,
        }
    }

    pub(crate) fn for_every_type(&self) -> bool {
        let generic = matches!(&self.work, Work::Body { code, .. } if code.generics().is_some());
        generic && self.gcx.from.is_empty()
    }
}

#[derive(Clone)]
pub(crate) enum Work<'s> {
    Body {
        code: Code<'s>,
        name: Rc<str>,
        this: Option<usize>,
    },
    Ctor {
        class: usize,
        c: &'s Class<'s>,
    },
    Init {
        class: usize,
        c: &'s Class<'s>,
    },
    Fields {
        class: usize,
        c: &'s Class<'s>,
    },
    Field {
        class: usize,
        at: usize,
        p: &'s PropertyDefinition<'s>,
    },
    Json(Coder),
    Value(Box<Lift<'s>>),
}

fn export_word(src: &str, at: u32) -> Option<Span> {
    let head = &src[..at as usize];
    let from = head.rfind("export")?;
    let after = &head[from + "export".len()..];
    let between = |w: &str| matches!(w, "const" | "async" | "function" | "function*" | "*");
    let gap = after.len() - after.trim_start().len();
    let end = at as usize - after.len() + gap;
    let alone = gap > 0 && after.split_whitespace().all(between);
    alone.then(|| Span::new(from as u32, end as u32))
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

fn no_file<T>(source: &StringLiteral<'_>) -> C<T> {
    let spec = source.value.as_str().unwrap_or("");
    fail(
        source.span,
        "import-from-files",
        format!("`{spec}` is not a file of this program: compile the program with its files"),
    )
}

fn not_a_declaration<T>(st: &Statement<'_>) -> C<T> {
    match st {
        Statement::ExportNamedDeclaration(_)
        | Statement::ExportDefaultDeclaration(_)
        | Statement::TSExportAssignment(_)
        | Statement::TSNamespaceExportDeclaration(_) => {
            fail(st.span(), "export-on-declarations", EXPORT_FORM)
        }
        Statement::ImportDeclaration(x) => no_file(&x.source),
        Statement::ExportFromDeclaration(x) => no_file(&x.source),
        Statement::ExportAllDeclaration(x) => no_file(&x.source),
        _ => fail(st.span(), "top-level-declarations", TOP_LEVEL),
    }
}

pub(crate) fn taken_name<T>(span: Span, n: &str) -> C<T> {
    let msg = if n == ERROR {
        "`Error` is the class of errors: give this another name".to_owned()
    } else if builtin(n) {
        format!("`{n}` is a function of the language: use it, or give this another name")
    } else {
        format!("`{n}` is already defined")
    };
    fail(span, "one-definition", msg)
}

impl<'s> Check<'s> {
    pub(crate) fn program(&mut self, p: &'s Program<'s>) -> Vec<Export> {
        let Some((d, exports)) = self.declared(p) else {
            return vec![];
        };
        if self.diags.is_empty() {
            self.run_jobs();
            self.all_implemented();
            self.results_cross(&d.funcs);
            self.wire_types(&exports);
            self.no_memory();
            self.fill_through();
            self.run_jobs();
        }
        exports
    }

    fn note_starts(&mut self, d: &Decls<'s>) {
        let generic = self.gtypes.iter().filter_map(|(n, g)| match g.kind {
            GenKind::Class(c) => Some((*n, c.span.start)),
            _ => None,
        });
        let generic: Vec<(&'s str, u32)> = generic.collect();
        let plain = d.uclasses.iter().filter_map(|c| {
            let id = c.id.as_ref()?;
            Some((id.name.as_str(), c.span.start))
        });
        self.tops.class_from.extend(plain.chain(generic));
        for at in self.tops.class_from.values() {
            self.tops.top_from.insert(*at, *at);
        }
        for f in &d.funcs {
            let owner = f.name.split_once('.').map(|(owner, _)| owner);
            let from = match f.code {
                Code::Fn(_) => owner.and_then(|c| self.tops.class_from.get(c).copied()),
                _ => Some(f.span.start),
            };
            if let Some(from) = from {
                self.tops.top_from.insert(f.code.span().start, from);
            }
            self.fn_from.insert(f.name, from);
        }
    }

    pub(crate) fn declared(&mut self, p: &'s Program<'s>) -> Option<(Decls<'s>, Vec<Export>)> {
        let mut d = Decls::default();
        for (i, st) in p.body.iter().enumerate() {
            if self.in_library(st.span()) && matches!(st, Statement::EmptyStatement(_)) {
                continue;
            }
            let one = one_signature(st, p.body.get(i + 1));
            let r = one.and_then(|()| self.collect(st, &mut d));
            self.told(r);
        }
        d.uclasses.sort_by_key(|c| !self.in_library(c.span));
        self.register(&d);
        if !self.diags.is_empty() {
            return None;
        }
        let mut exports = vec![];
        let library = |f: &&Named<'s>| f.span.start >= self.library_from;
        let (own, rest): (Vec<_>, Vec<_>) = d.funcs.iter().partition(library);
        for f in own {
            let r = self.declare_fn(f, &mut exports);
            self.told(r);
        }
        self.note_consts(&d.consts);
        self.fill(&d);
        self.host_decls(&d);
        if !self.diags.is_empty() {
            return None;
        }
        self.note_starts(&d);
        let later = self.module_consts(&d.consts);
        self.keep_widened(false);
        self.flush_classes();
        for f in rest {
            let r = self.declare_fn(f, &mut exports);
            self.told(r);
        }
        self.error_members();
        for c in &d.uclasses {
            if let Some(ci) = self.class_at(c) {
                let r = self.class_members(ci, c);
                self.told(r);
            }
        }
        self.fns_known = true;
        self.later_consts(later);
        self.tops.consts_known = true;
        self.keep_widened(false);
        Some((d, exports))
    }

    fn collect(&mut self, st: &'s Statement<'s>, d: &mut Decls<'s>) -> C<()> {
        if let Statement::VariableDeclaration(v) = st {
            collect_consts(v, &|_| false, d);
            return Ok(());
        }
        let (decl, exported) = match st {
            Statement::ExportDeclaration(x) => (&x.declaration, true),
            _ => match st.as_declaration() {
                Some(d) => (d, false),
                None => return not_a_declaration(st),
            },
        };
        let main = st.span().start >= self.entry_from;
        let also = &self.spelling.main;
        let given = |name: &str| exported && (main || also.contains_key(name));
        match decl {
            Declaration::FunctionDeclaration(f) if f.declare => d.host_decls.push((f, None)),
            Declaration::FunctionDeclaration(f) if f.body.is_none() => {
                return no_body(f, exported);
            }
            Declaration::TSNamespaceDeclaration(n) => self.namespace(n, d)?,
            Declaration::FunctionDeclaration(f) => {
                let Some(id) = &f.id else {
                    return fail(f.span, "valid-syntax", "function needs a name");
                };
                d.funcs.push(Named {
                    name: id.name.as_str(),
                    span: id.span,
                    code: Code::Fn(f),
                    exported: given(id.name.as_str()),
                });
            }
            Declaration::ClassDeclaration(c) => self.collect_class(c, d)?,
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
                if i.type_parameters.is_some() {
                    let ps = self.type_params(i.type_parameters.as_deref())?;
                    self.gen_type(i.id.name.as_str(), ps, GenKind::Iface(i), i.span)?;
                } else {
                    d.ifaces.push(i);
                }
            }
            Declaration::VariableDeclaration(v) => collect_consts(v, &given, d),
            Declaration::TSEnumDeclaration(e) => return no_enum(e),
            other => return fail(other.span(), "top-level-declarations", TOP_LEVEL),
        }
        Ok(())
    }

    fn collect_class(&mut self, c: &'s Class<'s>, d: &mut Decls<'s>) -> C<()> {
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
        if GIVEN.contains(&space) {
            return fail_fix(
                n.id.span,
                "one-definition",
                format!("`{space}` is part of the language: drop this declaration"),
                Some((n.span, String::new())),
            );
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

    fn gen_type(&mut self, n: &'s str, params: Params<'s>, kind: GenKind<'s>, span: Span) -> C<()> {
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

    fn register(&mut self, d: &Decls<'s>) {
        self.add_error_class();
        for (name, t, span) in &d.aliases {
            let r = self.fresh(name, *span);
            if self.told(r).is_none() {
                continue;
            }
            self.aliases.insert(name, Alias::Plain(t));
        }
        for i in &d.ifaces {
            let n = i.id.name.as_str();
            let r = self.fresh(n, i.id.span);
            if self.told(r).is_some() {
                let st = self.new_struct(n, None);
                self.bodies.insert(st, Body::Iface(i));
                self.made_type(n, Ty::Struct(st, Ro::Mut));
            }
        }
        for c in &d.classes {
            let Some(id) = &c.id else { continue };
            let n = id.name.as_str();
            let r = self.fresh(n, id.span);
            if self.told(r).is_some() {
                let ri = self.new_resource(n, n.to_owned());
                self.made_type(n, Ty::Res(ri));
            }
        }
        for c in &d.uclasses {
            let Some(id) = &c.id else { continue };
            let n = id.name.as_str();
            let r = self.fresh(n, id.span);
            if self.told(r).is_some() {
                let st = self.new_class(n, c.span);
                self.bodies.insert(st, Body::Class(c));
                self.made_type(n, Ty::Struct(st, Ro::Mut));
            }
        }
        for (name, t, _) in &d.aliases {
            if let Some(Alias::Plain(p)) = self.aliases.get(name)
                && std::ptr::eq(*p, *t)
                && let Some(ty) = self.object_type(name, t)
            {
                self.note_body(name, &ty, t);
                self.made_type(name, ty);
            }
        }
        self.note_errors();
        self.note_dates();
        self.note_patterns();
    }

    fn note_body(&mut self, name: &'s str, ty: &Ty, t: &'s TSType<'s>) {
        match (ty.there(), &parts_of(t).0[..]) {
            (Ty::Struct(i, _), [TSType::TSTypeLiteral(l)]) => {
                self.bodies.insert(*i, Body::Literal(&l.members));
            }
            (Ty::Union(u, _), _) => {
                self.cases.insert(*u, (name, t));
            }
            _ => unreachable!("object_type made the type"),
        }
    }

    fn class_at(&self, c: &Class<'s>) -> Option<usize> {
        match self.aliases.get(c.id.as_ref()?.name.as_str()) {
            Some(Alias::Made(t)) => self.t.class_of(t),
            _ => None,
        }
    }

    fn made_type(&mut self, name: &'s str, ty: Ty) {
        self.aliases.insert(name, Alias::Made(ty));
    }

    fn name_alias_lits(&mut self, name: &str, t: &'s TSType<'s>) -> C<()> {
        let t = self.resolve(t)?;
        self.t.name_lits(&t, name);
        Ok(())
    }

    fn fill(&mut self, d: &Decls<'s>) {
        for (name, t, _) in &d.aliases {
            if is_lit_union(t) {
                let r = self.name_alias_lits(name, t);
                self.told(r);
            }
        }
        for (name, t, _) in &d.aliases {
            let r = match self.aliases.get(name).cloned() {
                Some(Alias::Made(ty)) => self.fill_once(&ty),
                _ => self.resolve(t).map(|_| ()),
            };
            self.told(r);
        }
        let ifaces = d.ifaces.iter().map(|i| i.id.name.as_str());
        let classes = d
            .uclasses
            .iter()
            .filter_map(|c| Some(c.id.as_ref()?.name.as_str()));
        for name in ifaces.chain(classes) {
            if let Some(Alias::Made(ty)) = self.aliases.get(name).cloned() {
                let r = self.fill_once(&ty);
                self.told(r);
            }
        }
        for (ri, c) in d.classes.iter().enumerate() {
            let r = self.res_methods(ri, c);
            self.told(r);
        }
        let r = self.settle();
        self.told(r);
        self.filled = true;
        self.asked_all();
    }

    pub(crate) fn taken(&self, name: &str) -> bool {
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
            let own = GenFn {
                host: true,
                ..GenFn::plain(Code::Fn(f), params)
            };
            self.gfns.insert(name, own);
            return Ok(());
        }
        let h = self.host_decl(f, name)?;
        self.host_fns.insert(name, h);
        Ok(())
    }

    fn one_host(&self, h: HostId, name: &str, span: Span) -> C<()> {
        let own = &self.hosts[h];
        let shape = |h: &Host| {
            let params: Vec<Option<Wit>> = h.params.iter().map(|t| self.t.wit(t)).collect();
            (params, self.t.wit(&h.ret), h.asy)
        };
        let mut same = self.hosts.iter().filter(|o| o.name == own.name);
        if same.all(|o| shape(o) == shape(own)) {
            return Ok(());
        }
        let name = name.split('<').next().unwrap_or(name);
        let plain = unsealed(name);
        let mut declared = self.host_fns.keys().chain(self.gfns.keys());
        let other = declared.find(|o| **o != name && unsealed(o) == plain);
        fail(
            span,
            "one-host-name",
            format!(
                "the host's `{plain}` is declared in {} with other types, and the host has one function by that name: declare it once, export it there and import it here",
                other.map_or_else(|| "another file".into(), |o| file_mark(o))
            ),
        )
    }

    pub(crate) fn new_host(&mut self, host: Host) -> HostId {
        let host = Host {
            name: unsealed(&host.name),
            ..host
        };
        let own = (&host.name, &host.params, &host.ret, host.asy);
        match self
            .hosts
            .iter()
            .position(|h| (&h.name, &h.params, &h.ret, h.asy) == own)
        {
            Some(h) => h,
            None => {
                self.hosts.push(host);
                self.hosts.len() - 1
            }
        }
    }

    pub(crate) fn host_decl(&mut self, f: &'s Function<'s>, name: &str) -> C<HostId> {
        let sig = self.host_sig(f)?;
        self.crossing_sig(Code::Fn(f), &sig)?;
        let h = self.new_host(Host {
            name: name.to_owned(),
            names: param_names(&f.params),
            params: sig.params,
            ret: sig.ret,
            asy: sig.asy,
        });
        let at = f.id.as_ref().map_or(f.span, |id| id.span);
        self.one_host(h, name, at)?;
        Ok(h)
    }

    pub(crate) fn crossing_sig(&self, code: Code<'s>, sig: &FnSig) -> C<()> {
        for (prm, t) in code.params().items.iter().zip(&sig.params) {
            self.crossing_ok(t, prm.span)?;
        }
        if let Some(rt) = code.ret() {
            self.crossing_result(&sig.ret, rt.span)?;
        }
        Ok(())
    }

    fn results_cross(&mut self, funcs: &[Named<'s>]) {
        for f in funcs.iter().filter(|f| f.exported) {
            let Some(func) = self.fns.get(f.name) else {
                continue;
            };
            let r = self.crossing_result(&self.sigs[*func].ret, f.span);
            self.told(r);
        }
    }

    fn declare_fn(&mut self, f: &Named<'s>, exports: &mut Vec<Export>) -> C<()> {
        let Named {
            name,
            span,
            code,
            exported,
        } = *f;
        if self.taken(name) {
            return taken_name(span, name);
        }
        if self.in_library(span) {
            let params = self.type_params(code.generics())?;
            self.gfns.insert(name, GenFn::plain(code, params));
            return Ok(());
        }
        if let (Some(ps), Code::Fn(_) | Code::Arrow(_, None)) = (code.generics(), code) {
            if exported {
                return fail_fix(
                    span,
                    "no-generic-export",
                    format!(
                        "an exported function cannot be generic, because the host calls it with fixed types: export a function that calls `{name}<...>` with the types it needs"
                    ),
                    export_word(self.src, span.start).map(|at| (at, String::new())),
                );
            }
            let params = self.type_params(Some(ps))?;
            self.gfns.insert(name, GenFn::plain(code, params));
            return Ok(());
        }
        let (sig, open) = self.fn_sig(code)?;
        if exported {
            if let Some(r) = &code.params().rest {
                return host_rest(r.span);
            }
            if self.given_by(&sig.ret).is_some() {
                return self.no_generator_export(&sig.ret, span);
            }
            self.crossing_sig(code, &sig)?;
        }
        let func = self.push_fn(code, name, sig, open, None);
        self.fns.insert(name, func);
        if exported {
            exports.extend(self.host_names(name, span).into_iter().map(|name| Export {
                name,
                names: param_names(code.params()),
                func,
            }));
        }
        Ok(())
    }

    fn no_generator_export<T>(&self, t: &Ty, span: Span) -> C<T> {
        fail_fix(
            span,
            "stays-in-program",
            format!(
                "{} cannot cross to the host: export a function that gives a list of what it gives, `[...x]`, and leave out `export` here",
                self.name(t)
            ),
            export_word(self.src, span.start).map(|at| (at, String::new())),
        )
    }

    fn host_names(&self, name: &str, span: Span) -> Vec<String> {
        if span.start >= self.entry_from {
            return vec![unsealed(name)];
        }
        self.spelling.main.get(name).cloned().unwrap_or_default()
    }

    pub(crate) fn reserve(&mut self, sig: Rc<FnSig>) -> FuncId {
        self.done.push(None);
        self.sigs.push(sig);
        self.done.len() - 1
    }

    pub(crate) fn push_fn(
        &mut self,
        code: Code<'s>,
        name: &str,
        sig: FnSig,
        open: bool,
        this: Option<usize>,
    ) -> FuncId {
        let guard = self.guard_of(code, &sig.params);
        let guard = self.told(guard).flatten();
        let form = (sig.params.len(), sig.rest);
        let func = self.reserve(Rc::new(sig));
        self.note_defaults(func, self.fills_in(code, form));
        if let Code::Arrow(_, Some(t)) = code
            && let Ok(Ty::Fn(k)) = self.resolve(t)
            && self.names_more(code, k)
        {
            self.fills.typed.insert(func, k);
        }
        self.guards.extend(guard.map(|g| (func, g)));
        if open {
            self.open.insert(func, self.jobs.len());
        }
        let work = Work::Body {
            code,
            name: name.into(),
            this,
        };
        self.push_job(func, work);
        func
    }

    pub(crate) fn push_job(&mut self, func: FuncId, work: Work<'s>) {
        let gcx = self.gcx.clone();
        self.jobs.push(Job {
            func,
            gcx,
            work,
            ran: false,
        });
    }

    pub(crate) fn run_job(&mut self, at: usize) -> Option<(Func, Fact)> {
        let job = &self.jobs[at];
        let (func, gcx, work) = (job.func, job.gcx.clone(), job.work.clone());
        self.heads.clear();
        self.held.clear();
        self.refused_loops.clear();
        let sig = Rc::clone(&self.sigs[func]);
        let open = !self.readers.has(func)
            && (self.open.contains_key(&func) || self.t.unknown.contains(&func));
        let reading = self.reading_of(func, job.code_span());
        let around = std::mem::replace(&mut self.readers.reading, reading);
        let r = self.in_gen(gcx, |s| match work {
            Work::Body { code, name, this } => {
                let want = (!open).then_some(&sig.ret);
                let read = s.readers.reads_object(func);
                let this = this.map(|class| (class, s.object_ty(class, read)));
                s.function(code, &name, &sig, want, this)
            }
            Work::Ctor { class, c } => {
                let made = s.ctor(class, c, &sig);
                Ok((made, Fact::bare(sig.ret.clone())))
            }
            Work::Init { class, c } => Ok((s.init(class, c, &sig), Fact::bare(Ty::Void))),
            Work::Fields { class, c } => {
                s.field_types(func, class, c);
                Err(Fail::Told)
            }
            Work::Field { class, at, p } => {
                s.arrow_type(func, (class, at), p);
                Err(Fail::Told)
            }
            Work::Json(coder) => {
                let made = s.json_code(&coder, &sig)?;
                Ok((made, Fact::bare(sig.ret.clone())))
            }
            Work::Value(l) => {
                let made = s.value_code(func, *l)?;
                Ok((made, Fact::bare(sig.ret.clone())))
            }
        });
        self.readers.reading = around;
        self.told(r)
    }

    fn object_ty(&self, class: usize, read: bool) -> Ty {
        let own = Ty::Struct(self.t.classes[class].st, Ro::Mut);
        if read { own.deep() } else { own }
    }

    pub(crate) fn bind_param(
        &mut self,
        pattern: &'s BindingPattern<'s>,
        typed: bool,
        given: &Given<'s>,
        first: &mut Vec<Stmt>,
    ) -> LocalId {
        let t = &given.fact;
        let id = self.new_local(t.ty.clone());
        let named = pattern.get_binding_identifier().filter(|b| !self.is_set(b));
        let new = NewVar {
            known: t.known.clone(),
            loose: t.ty == Ty::I64
                && !typed
                && given.from.as_ref().is_some_and(|o| self.loose_origin(o)),
            ..NewVar::constant()
        };
        if let Some(b) = named {
            self.declare(b, id, &new);
            self.note_origin(b, given.from.clone());
            return id;
        }
        let x = Expr::new(Kind::Local(id), t.ty.clone(), pattern.span()).with(t.known.clone());
        let from = From::value(x, given.from.clone().filter(|_| !typed));
        let r = self.bind(pattern, from, Holds::Given, first);
        self.told(r);
        self.no_names(pattern);
        id
    }

    fn function(
        &mut self,
        code: Code<'s>,
        name: &str,
        sig: &FnSig,
        want: Option<&Ty>,
        this: Option<(usize, Ty)>,
    ) -> C<(Func, Fact)> {
        self.frames.push(Frame::new());
        self.within_itself(code);
        let mut params = vec![];
        if let Some((ci, me)) = this {
            let id = self.new_local(me);
            let fr = self.f();
            fr.this = Some(id);
            fr.class = Some(ci);
            params.push(id);
        }
        let given: Vec<Given<'s>> = sig.params.iter().cloned().map(Given::bare).collect();
        let (named, mut first) = self.bind_given(code.params(), &given);
        params.extend(named);
        self.f().asy = sig.asy;
        let made = self.code_body(code, want, Goal::Value);
        let fr = self.frames.pop().expect("the frame pushed above");
        let (body, ret, gives) = made?;
        let given = first.len();
        first.extend(body);
        let func = Func {
            name: name.to_owned(),
            span: code.span(),
            shape: Shape::Plain,
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret,
            asy: sig.asy,
            body: first,
        };
        let func = match code.generator() {
            true => self.in_steps(func, given),
            false => func,
        };
        Ok((func, gives))
    }
}

fn collect_consts<'s>(
    v: &'s VariableDeclaration<'s>,
    given: &dyn Fn(&str) -> bool,
    d: &mut Decls<'s>,
) {
    d.consts.push(v);
    d.funcs.extend(v.declarations.iter().filter_map(|x| {
        let (b, code) = const_fn(v, x)?;
        Some(Named {
            name: b.name.as_str(),
            span: b.span,
            code,
            exported: given(b.name.as_str()),
        })
    }));
}

pub(crate) fn const_fn<'s>(
    v: &VariableDeclaration<'s>,
    d: &'s VariableDeclarator<'s>,
) -> Option<(&'s BindingIdentifier<'s>, Code<'s>)> {
    let Some(Expression::ArrowFunctionExpression(f)) = d.init.as_ref().map(unparen) else {
        return None;
    };
    let BindingPattern::BindingIdentifier(b) = &d.id else {
        return None;
    };
    let written = d.type_annotation.as_ref().map(|t| &t.type_annotation);
    (v.kind == VariableDeclarationKind::Const).then_some((b, Code::Arrow(f, written)))
}
