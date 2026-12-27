use std::collections::HashSet;

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Declaration, ExportAllDeclaration, ExportFromDeclaration, ImportDeclaration,
    ImportDeclarationSpecifier, ModuleExportName, Program, Statement, StringLiteral,
};
use oxc_parser::Parser;
use oxc_semantic::{NodeId, Semantic, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::keyword::is_reserved_keyword;

use crate::CompileError;

use super::{fail, with_fix};

pub(super) struct Use {
    pub(super) name: String,
    pub(super) here: String,
    pub(super) span: Span,
    pub(super) as_type: Option<Span>,
}

impl Use {
    fn plain(name: &str, span: Span) -> Use {
        Use {
            name: name.to_owned(),
            here: name.to_owned(),
            span,
            as_type: None,
        }
    }
}

pub(super) enum What {
    Names(Vec<Use>),
    File(String),
    Again(Vec<Use>),
    All,
}

pub(super) struct Link {
    pub(super) from: String,
    pub(super) spec: Span,
    pub(super) what: What,
}

pub(super) struct Through {
    pub(super) link: usize,
    pub(super) name: Use,
    pub(super) at: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sort {
    Type,
    Class,
    Generic,
    Value,
}

impl Sort {
    pub(super) fn is_type(self) -> bool {
        matches!(self, Sort::Type | Sort::Class)
    }
}

pub(super) struct Top {
    pub(super) name: String,
    pub(super) sort: Sort,
    pub(super) span: Span,
    pub(super) stmt: u32,
    pub(super) exported: bool,
    pub(super) host_class: bool,
}

pub(super) struct File {
    pub(super) path: String,
    pub(super) src: String,
    pub(super) links: Vec<Link>,
    pub(super) tops: Vec<Top>,
    pub(super) places: Vec<(Span, String)>,
    pub(super) free: Vec<Use>,
    pub(super) in_types: HashSet<u32>,
    pub(super) through: Vec<Through>,
    pub(super) blanks: Vec<Span>,
}

pub(crate) const EXPORT_FORM: &str = "write `export` on the declaration itself, as in `export function f() {}`: export lists and `export default` are not supported";

const NO_DEFAULT: &str = "a file has no default export here: import its names, as in `import { f } from \"./f.ts\"`, or all of them, `import * as f from \"./f.ts\"`";

pub(super) fn dir(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    parts
}

fn resolve(importer: &str, spec: &str) -> Result<String, String> {
    if !spec.starts_with("./") && !spec.starts_with("../") {
        return Err(format!(
            "`{spec}` is not a file of this program: import from a path that starts with `./` or `../`"
        ));
    }
    let mut parts = dir(importer);
    for seg in spec.split('/') {
        match seg {
            "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(format!(
                        "`{spec}` leaves the program's folder: import only files of this program"
                    ));
                }
            }
            "" => return Err(format!("`{spec}` has an empty part")),
            s => parts.push(s),
        }
    }
    Ok(parts.join("/"))
}

fn sort_of(d: &Declaration<'_>) -> Sort {
    match d {
        Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_) => {
            Sort::Type
        }
        Declaration::ClassDeclaration(_) => Sort::Class,
        Declaration::FunctionDeclaration(f) if f.type_parameters.is_some() => Sort::Generic,
        _ => Sort::Value,
    }
}

pub(crate) fn decl_names(d: &Declaration<'_>) -> Vec<(String, Span)> {
    match d {
        Declaration::FunctionDeclaration(f) => {
            f.id.iter().map(|i| (i.name.to_string(), i.span)).collect()
        }
        Declaration::ClassDeclaration(c) => {
            c.id.iter().map(|i| (i.name.to_string(), i.span)).collect()
        }
        Declaration::TSTypeAliasDeclaration(t) => vec![(t.id.name.to_string(), t.id.span)],
        Declaration::TSInterfaceDeclaration(i) => vec![(i.id.name.to_string(), i.id.span)],
        Declaration::TSEnumDeclaration(e) => vec![(e.id.name.to_string(), e.id.span)],
        Declaration::TSNamespaceDeclaration(n) => vec![(n.id.name.to_string(), n.id.span)],
        Declaration::VariableDeclaration(v) => v
            .declarations
            .iter()
            .flat_map(|d| d.id.get_binding_identifiers())
            .map(|i| (i.name.to_string(), i.span))
            .collect(),
        _ => vec![],
    }
}

fn tops_of(d: &Declaration<'_>, stmt: u32, exported: bool) -> impl Iterator<Item = Top> {
    let sort = sort_of(d);
    let host_class = matches!(d, Declaration::ClassDeclaration(c) if c.declare);
    decl_names(d).into_iter().map(move |(name, span)| Top {
        name,
        sort,
        span,
        stmt,
        exported,
        host_class,
    })
}

type Bad<'b> = &'b dyn Fn(Span, &'static str, String) -> CompileError;

struct Reader<'b> {
    path: &'b str,
    src: &'b str,
    bad: Bad<'b>,
}

fn plain_name<'n>(n: &'n ModuleExportName<'_>) -> Option<&'n str> {
    match n {
        ModuleExportName::IdentifierName(i) => Some(i.name.as_str()),
        ModuleExportName::IdentifierReference(i) => Some(i.name.as_str()),
        ModuleExportName::StringLiteral(_) => None,
    }
}

impl Reader<'_> {
    fn file(&self, source: &StringLiteral<'_>) -> Result<String, CompileError> {
        let spec = source.value.as_str().unwrap_or("");
        let from = resolve(self.path, spec)
            .map_err(|m| (self.bad)(source.span, "import-from-files", m))?;
        if from.ends_with(".ts") {
            return Ok(from);
        }
        let e = (self.bad)(
            source.span,
            "import-from-files",
            format!("write the file's whole name: `{spec}.ts`"),
        );
        Err(with_fix(e, self.src, source.span, format!("\"{spec}.ts\"")))
    }

    fn name(&self, name: &ModuleExportName<'_>) -> Result<String, CompileError> {
        let bad = |msg: String| Err((self.bad)(name.span(), "named-imports", msg));
        match plain_name(name) {
            None => bad("write a plain name here, not a string".into()),
            Some("default") => bad(NO_DEFAULT.into()),
            Some(n) => Ok(n.to_owned()),
        }
    }

    fn given(&self, name: &ModuleExportName<'_>) -> Result<String, CompileError> {
        let given = self.name(name)?;
        if is_reserved_keyword(&given) {
            return Err((self.bad)(
                name.span(),
                "named-imports",
                format!("`{given}` is a word of the language: export it under another name"),
            ));
        }
        Ok(given)
    }

    fn type_word(&self, within: Span) -> Span {
        let text = within.source_text(self.src);
        let at = text.find("type").unwrap_or(0);
        let rest = &text[at + "type".len()..];
        let len = "type".len() + rest.len() - rest.trim_start().len();
        let from = within.start + at as u32;
        Span::new(from, from + len as u32)
    }

    fn types_only<'n>(&self, d: &'n ImportDeclaration<'_>) -> Vec<(&'n str, Span)> {
        let whole = d.import_kind.is_type().then_some(d.span);
        let names = d.specifiers.iter().flatten().filter_map(|s| {
            let own = match s {
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => {
                    Some(s.span)
                }
                _ => None,
            };
            let within = whole.or(own)?;
            Some((s.local().name.as_str(), self.type_word(within)))
        });
        names.collect()
    }

    fn import(&self, d: &ImportDeclaration<'_>) -> Result<Link, CompileError> {
        let Some(specs) = &d.specifiers else {
            return Err((self.bad)(
                d.span,
                "named-imports",
                "a file is imported for its names, as in `import { f } from \"./f.ts\"`: files have no effects to run".into(),
            ));
        };
        if d.with_clause.is_some() || d.phase.is_some() {
            return Err((self.bad)(
                d.span,
                "named-imports",
                "import names only, as in `import { f } from \"./f.ts\"`".into(),
            ));
        }
        let mut names = vec![];
        let mut whole = None;
        for s in specs {
            match s {
                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                    names.push(Use {
                        name: self.name(&s.imported)?,
                        here: s.local.name.to_string(),
                        span: s.imported.span(),
                        as_type: None,
                    });
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    whole = Some(s.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    return Err((self.bad)(s.span, "named-imports", NO_DEFAULT.into()));
                }
            }
        }
        Ok(Link {
            from: self.file(&d.source)?,
            spec: d.source.span,
            what: whole.map_or(What::Names(names), What::File),
        })
    }

    fn again(&self, d: &ExportFromDeclaration<'_>) -> Result<Link, CompileError> {
        let whole = d.export_kind.is_type().then(|| self.type_word(d.span));
        let mut names: Vec<Use> = vec![];
        for s in &d.specifiers {
            let own = s.export_kind.is_type().then(|| self.type_word(s.span));
            names.push(Use {
                name: self.name(&s.local)?,
                here: self.given(&s.exported)?,
                span: s.local.span(),
                as_type: whole.or(own),
            });
        }
        Ok(Link {
            what: What::Again(names),
            from: self.file(&d.source)?,
            spec: d.source.span,
        })
    }

    fn all(&self, d: &ExportAllDeclaration<'_>) -> Result<Link, CompileError> {
        if d.export_kind.is_type() {
            let e = (self.bad)(
                d.span,
                "export-on-declarations",
                "`export *` gives the types and the values of a file: write it without `type`"
                    .into(),
            );
            let at = self.type_word(d.span);
            return Err(with_fix(e, self.src, at, String::new()));
        }
        if let Some(name) = &d.exported {
            return Err((self.bad)(
                name.span(),
                "export-on-declarations",
                "a file is not exported as one name: write `export * from`, or let each file that needs it write `import * as`".into(),
            ));
        }
        Ok(Link {
            from: self.file(&d.source)?,
            spec: d.source.span,
            what: What::All,
        })
    }
}

fn through_at(sem: &Semantic<'_>, node: NodeId, file: Span) -> Option<(Use, Span)> {
    let (name, at) = match sem.nodes().parent_kind(node) {
        AstKind::StaticMemberExpression(m) if m.object.span() == file => (&m.property, m.span),
        AstKind::TSQualifiedName(q) if q.left.span() == file => (&q.right, q.span),
        _ => return None,
    };
    Some((Use::plain(name.name.as_str(), name.span), at))
}

fn through_uses(
    sem: &Semantic<'_>,
    program: &Program<'_>,
    bad: Bad<'_>,
) -> Result<Vec<Through>, CompileError> {
    let mut out = vec![];
    let imports = program.body.iter().filter_map(|st| match st {
        Statement::ImportDeclaration(d) => Some(d.specifiers.as_deref()),
        Statement::ExportFromDeclaration(_) | Statement::ExportAllDeclaration(_) => Some(None),
        _ => None,
    });
    let scoping = sem.scoping();
    for (link, specs) in imports.enumerate() {
        let spaces = specs.into_iter().flatten().filter_map(|s| match s {
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => Some(&s.local),
            _ => None,
        });
        for local in spaces {
            for r in scoping.get_resolved_references(local.symbol_id()) {
                let span = sem.nodes().get_node(r.node_id()).kind().span();
                let Some((name, at)) = through_at(sem, r.node_id(), span) else {
                    let m = &local.name;
                    return Err(bad(
                        span,
                        "file-is-no-value",
                        format!(
                            "`{m}` stands for a file, not for a value: name what you use from it, as in `{m}.f`"
                        ),
                    ));
                };
                out.push(Through { link, name, at });
            }
        }
    }
    Ok(out)
}

type Outer = (Vec<(Span, String)>, Vec<Use>, HashSet<u32>);

fn outer_names(sem: &Semantic<'_>, bad: Bad<'_>) -> Result<Outer, CompileError> {
    let scoping = sem.scoping();
    let mut places = vec![];
    let mut free = vec![];
    let mut in_types = HashSet::new();
    for n in sem.nodes().iter() {
        let (name, span, symbol) = match n.kind() {
            AstKind::ImportExpression(e) => {
                return Err(bad(
                    e.span,
                    "named-imports",
                    "files are imported at the top, as in `import { f } from \"./f.ts\"`, not by `import()`".into(),
                ));
            }
            AstKind::IdentifierReference(id) => {
                let r = scoping.get_reference(id.reference_id());
                if let AstKind::TSTypeReference(_) = sem.nodes().parent_kind(n.id()) {
                    in_types.insert(id.span.start);
                }
                if r.symbol_id().is_none() {
                    free.push(Use::plain(id.name.as_str(), id.span));
                }
                (id.name.as_str(), id.span, r.symbol_id())
            }
            AstKind::BindingIdentifier(id) => (id.name.as_str(), id.span, id.symbol_id.get()),
            _ => continue,
        };
        if symbol.is_some_and(|s| scoping.symbol_scope_id(s) == scoping.root_scope_id()) {
            places.push((span, name.to_owned()));
        }
    }
    Ok((places, free, in_types))
}

pub(super) fn scan(path: &str, src: String) -> Result<File, CompileError> {
    let scanned = crate::limits::check(&src).map_err(|e| {
        let mut e = crate::locate(&src, e);
        e.file = Some(path.to_owned());
        e
    })?;
    let small =
        scanned.peak <= crate::limits::INLINE_OPEN && src.len() <= crate::limits::INLINE_BYTES;
    crate::deep_stack(small, &|| scan_here(path, src.clone()))
}

fn scan_here(path: &str, src: String) -> Result<File, CompileError> {
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, &src, SourceType::ts().with_module(true)).parse();
    if let Some(d) = ret.diagnostics.first() {
        let span = d.labels.first().map_or(Span::new(0, 0), |l| {
            Span::new(l.offset(), l.offset() + l.len())
        });
        let (msg, rule) = crate::syntax_message(&d.message);
        return Err(fail(path, &src, span, rule, msg));
    }
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&ret.program);
    if let Some(d) = sem.diagnostics.first() {
        let span = d.labels.first().map_or(Span::new(0, 0), |l| {
            Span::new(l.offset(), l.offset() + l.len())
        });
        let (msg, rule) = crate::semantic_message(&d.message);
        return Err(fail(path, &src, span, rule, msg));
    }
    let bad = |span: Span, rule: &'static str, msg: String| fail(path, &src, span, Some(rule), msg);
    let read = Reader {
        path,
        src: &src,
        bad: &bad,
    };
    let mut links = vec![];
    let mut types_only = vec![];
    let mut tops = vec![];
    let mut blanks = vec![];
    for st in &ret.program.body {
        match st {
            Statement::ImportDeclaration(d) => {
                links.push(read.import(d)?);
                types_only.extend(read.types_only(d));
                blanks.push(d.span);
            }
            Statement::ExportFromDeclaration(d) => {
                links.push(read.again(d)?);
                blanks.push(d.span);
            }
            Statement::ExportAllDeclaration(d) => {
                links.push(read.all(d)?);
                blanks.push(d.span);
            }
            Statement::ExportNamedDeclaration(_)
            | Statement::ExportDefaultDeclaration(_)
            | Statement::TSExportAssignment(_)
            | Statement::TSNamespaceExportDeclaration(_) => {
                return Err(bad(st.span(), "export-on-declarations", EXPORT_FORM.into()));
            }
            Statement::ExportDeclaration(x) => {
                tops.extend(tops_of(&x.declaration, x.span.start, true));
            }
            _ => {
                if let Some(d) = st.as_declaration() {
                    tops.extend(tops_of(d, st.span().start, false));
                }
            }
        }
    }
    let (places, free, in_types) = outer_names(&sem.semantic, &bad)?;
    if let Some((u, word)) = free.iter().find_map(|u| {
        let (_, word) = types_only.iter().find(|(name, _)| *name == u.name)?;
        Some((u, *word))
    }) {
        let e = bad(
            u.span,
            "import-what-you-use",
            format!(
                "`{}` is imported for its type only: import it without `type`",
                u.name
            ),
        );
        return Err(with_fix(e, &src, word, String::new()));
    }
    let through = through_uses(&sem.semantic, &ret.program, &bad)?;
    drop(sem);
    drop(ret);
    Ok(File {
        path: path.to_owned(),
        src,
        links,
        tops,
        places,
        free,
        in_types,
        through,
        blanks,
    })
}
