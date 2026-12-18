use std::collections::HashMap;

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Declaration, ImportDeclaration, ImportDeclarationSpecifier, ModuleExportName, Statement,
};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};

use crate::sites::TrapSite;
use crate::sitetable::{line_starts, place};
use crate::{CompileError, Fix, in_prelude, line_col};

pub(crate) struct Unit {
    pub(crate) path: String,
    pub(crate) start: usize,
    pub(crate) len: usize,
}

pub(crate) struct Bundle {
    pub(crate) text: String,
    pub(crate) units: Vec<Unit>,
    pub(crate) prelude: usize,
}

struct Use {
    name: String,
    span: Span,
}

struct Imp {
    from: String,
    spec: Span,
    names: Vec<Use>,
}

struct Top {
    name: String,
    span: Span,
    stmt: u32,
    exported: bool,
}

struct File {
    path: String,
    src: String,
    imports: Vec<Imp>,
    tops: Vec<Top>,
    free: Vec<Use>,
    blanks: Vec<Span>,
}

pub(crate) const EXPORT_FORM: &str = "write `export` on the declaration itself, as in `export function f() {}`: export lists, `export default` and re-exports are not supported";

fn fail(
    path: &str,
    src: &str,
    span: Span,
    rule: Option<&'static str>,
    msg: String,
) -> CompileError {
    let (line, col) = line_col(src, span);
    CompileError {
        msg,
        line,
        col,
        file: Some(path.to_owned()),
        rule,
        ..CompileError::default()
    }
}

fn with_fix(mut e: CompileError, src: &str, at: Span, text: String) -> CompileError {
    let (line, col) = line_col(src, at);
    e.fix = Some(Box::new(Fix {
        start: at.start as usize,
        end: at.end as usize,
        line,
        col,
        text,
    }));
    e
}

fn dir(path: &str) -> Vec<&str> {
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

fn relative(from: &str, to: &str) -> String {
    let a = dir(from);
    let b: Vec<&str> = to.split('/').collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let ups = a.len() - common;
    let rest = b[common..].join("/");
    if ups == 0 {
        format!("./{rest}")
    } else {
        format!("{}{rest}", "../".repeat(ups))
    }
}

fn decl_names(d: &Declaration<'_>) -> Vec<(String, Span)> {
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

fn import(path: &str, src: &str, d: &ImportDeclaration<'_>) -> Result<Imp, CompileError> {
    let bad = |span: Span, rule: &'static str, msg: String| fail(path, src, span, Some(rule), msg);
    let Some(specs) = &d.specifiers else {
        return Err(bad(
            d.span,
            "named-imports",
            "a file is imported for its names, as in `import { f } from \"./f.ts\"`: files have no effects to run".into(),
        ));
    };
    if d.with_clause.is_some() || d.phase.is_some() {
        return Err(bad(
            d.span,
            "named-imports",
            "import names only, as in `import { f } from \"./f.ts\"`".into(),
        ));
    }
    let mut names = vec![];
    for s in specs {
        let ImportDeclarationSpecifier::ImportSpecifier(s) = s else {
            return Err(bad(
                s.span(),
                "named-imports",
                "import each name by itself, as in `import { f } from \"./f.ts\"`: default and `* as` imports are not supported".into(),
            ));
        };
        let imported = match &s.imported {
            ModuleExportName::IdentifierName(i) => i.name.as_str(),
            ModuleExportName::IdentifierReference(i) => i.name.as_str(),
            ModuleExportName::StringLiteral(l) => {
                return Err(bad(
                    l.span,
                    "named-imports",
                    "import a name, not a string".into(),
                ));
            }
        };
        if imported != s.local.name.as_str() {
            return Err(bad(
                s.span,
                "named-imports",
                format!("`{imported}` keeps its name in every file: import it as `{imported}`"),
            ));
        }
        names.push(Use {
            name: imported.to_owned(),
            span: s.imported.span(),
        });
    }
    let spec = d.source.value.as_str().unwrap_or("");
    let from = resolve(path, spec).map_err(|m| bad(d.source.span, "import-from-files", m))?;
    if !from.ends_with(".ts") {
        let e = bad(
            d.source.span,
            "import-from-files",
            format!("write the file's whole name: `{spec}.ts`"),
        );
        return Err(with_fix(e, src, d.source.span, format!("\"{spec}.ts\"")));
    }
    Ok(Imp {
        from,
        spec: d.source.span,
        names,
    })
}

fn free_uses(
    sem: &Semantic<'_>,
    bad: &dyn Fn(Span, &'static str, String) -> CompileError,
) -> Result<Vec<Use>, CompileError> {
    let mut free = vec![];
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ImportExpression(e) => {
                return Err(bad(
                    e.span,
                    "named-imports",
                    "files are imported at the top, as in `import { f } from \"./f.ts\"`, not by `import()`".into(),
                ));
            }
            AstKind::IdentifierReference(id) => {
                let r = sem.scoping().get_reference(id.reference_id());
                if r.symbol_id().is_none() {
                    free.push(Use {
                        name: id.name.to_string(),
                        span: id.span,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(free)
}

fn scan(path: &str, src: String) -> Result<File, CompileError> {
    let peak = crate::limits::check(&src).map_err(|e| {
        let mut e = crate::locate(&src, e);
        e.file = Some(path.to_owned());
        e
    })?;
    let small = peak <= crate::limits::INLINE_OPEN && src.len() <= crate::limits::INLINE_BYTES;
    crate::deep_stack(small, &|| scan_here(path, src.clone()))
}

fn scan_here(path: &str, src: String) -> Result<File, CompileError> {
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, &src, SourceType::ts()).parse();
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
        return Err(fail(
            path,
            &src,
            span,
            None,
            format!("semantic: {}", d.message),
        ));
    }
    let bad = |span: Span, rule: &'static str, msg: String| fail(path, &src, span, Some(rule), msg);
    let mut imports = vec![];
    let mut tops = vec![];
    let mut blanks = vec![];
    for st in &ret.program.body {
        match st {
            Statement::ImportDeclaration(d) => {
                imports.push(import(path, &src, d)?);
                blanks.push(d.span);
            }
            Statement::ExportNamedDeclaration(_)
            | Statement::ExportDefaultDeclaration(_)
            | Statement::ExportAllDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::TSExportAssignment(_)
            | Statement::TSNamespaceExportDeclaration(_) => {
                return Err(bad(st.span(), "export-on-declarations", EXPORT_FORM.into()));
            }
            Statement::ExportDeclaration(x) => {
                for (name, span) in decl_names(&x.declaration) {
                    tops.push(Top {
                        name,
                        span,
                        stmt: x.span.start,
                        exported: true,
                    });
                }
            }
            _ => {
                if let Some(d) = st.as_declaration() {
                    for (name, span) in decl_names(d) {
                        tops.push(Top {
                            name,
                            span,
                            stmt: st.span().start,
                            exported: false,
                        });
                    }
                }
            }
        }
    }
    let free = free_uses(&sem.semantic, &bad)?;
    drop(sem);
    drop(ret);
    Ok(File {
        path: path.to_owned(),
        src,
        imports,
        tops,
        free,
        blanks,
    })
}

fn load(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<(Vec<File>, Vec<usize>), CompileError> {
    let entry = entry.trim_start_matches("./").to_owned();
    let Some(src) = read(&entry) else {
        return Err(CompileError {
            msg: format!("no file `{entry}`"),
            file: Some(entry),
            rule: Some("import-from-files"),
            ..CompileError::default()
        });
    };
    let mut files = vec![scan(&entry, src)?];
    let mut by_path = HashMap::from([(entry, 0usize)]);
    let mut done = vec![false];
    let mut order = vec![];
    let mut stack = vec![(0usize, 0usize)];
    while let Some(&(fi, k)) = stack.last() {
        if k == files[fi].imports.len() {
            stack.pop();
            done[fi] = true;
            order.push(fi);
            continue;
        }
        if let Some(top) = stack.last_mut() {
            top.1 += 1;
        }
        let imp = &files[fi].imports[k];
        let at = |rule: &'static str, msg: String| {
            fail(&files[fi].path, &files[fi].src, imp.spec, Some(rule), msg)
        };
        match by_path.get(&imp.from) {
            Some(&ti) if done[ti] => {}
            Some(&ti) => {
                let from = stack.iter().position(|&(f, _)| f == ti).unwrap_or(0);
                let mut ring: Vec<&str> = stack[from..]
                    .iter()
                    .map(|&(f, _)| files[f].path.as_str())
                    .collect();
                ring.push(&files[ti].path);
                return Err(at(
                    "no-import-cycles",
                    format!(
                        "imports go in a circle: {}. Move what both files need into a file that neither imports",
                        ring.join(" -> ")
                    ),
                ));
            }
            None => {
                let path = imp.from.clone();
                let Some(src) = read(&path) else {
                    return Err(at("import-from-files", format!("no file `{path}`")));
                };
                let f = scan(&path, src)?;
                by_path.insert(path, files.len());
                files.push(f);
                done.push(false);
                stack.push((files.len() - 1, 0));
            }
        }
    }
    Ok((files, order))
}

fn check(files: &[File], order: &[usize]) -> Result<(), CompileError> {
    let mut owner: HashMap<&str, usize> = HashMap::new();
    for &fi in order {
        for t in &files[fi].tops {
            match owner.get(t.name.as_str()) {
                Some(&o) if o != fi => {
                    return Err(fail(
                        &files[fi].path,
                        &files[fi].src,
                        t.span,
                        Some("one-name-per-program"),
                        format!(
                            "`{}` is declared in {} too: every top-level name in a program is different, so give one of them another name",
                            t.name, files[o].path
                        ),
                    ));
                }
                _ => {
                    owner.insert(&t.name, fi);
                }
            }
        }
    }
    let by_path: HashMap<&str, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.path.as_str(), i))
        .collect();
    for &fi in order {
        let f = &files[fi];
        for imp in &f.imports {
            let ti = by_path[imp.from.as_str()];
            let t = &files[ti];
            for u in &imp.names {
                match t.tops.iter().find(|x| x.name == u.name) {
                    Some(x) if x.exported => {}
                    Some(x) => {
                        let e = fail(
                            &t.path,
                            &t.src,
                            x.span,
                            Some("known-export"),
                            format!(
                                "`{}` is imported by {} but not exported: write `export` before it",
                                u.name, f.path
                            ),
                        );
                        return Err(with_fix(
                            e,
                            &t.src,
                            Span::new(x.stmt, x.stmt),
                            "export ".into(),
                        ));
                    }
                    None => {
                        return Err(fail(
                            &f.path,
                            &f.src,
                            u.span,
                            Some("known-export"),
                            format!("{} has no `{}`", t.path, u.name),
                        ));
                    }
                }
            }
        }
        for u in &f.free {
            let Some(&o) = owner.get(u.name.as_str()) else {
                continue;
            };
            if o == fi {
                continue;
            }
            let from = relative(&f.path, &files[o].path);
            let e = fail(
                &f.path,
                &f.src,
                u.span,
                Some("import-what-you-use"),
                format!(
                    "`{}` is declared in {}: import it with `import {{ {} }} from \"{from}\"`",
                    u.name, files[o].path, u.name
                ),
            );
            return Err(with_fix(
                e,
                &f.src,
                Span::new(0, 0),
                format!("import {{ {} }} from \"{from}\";\n", u.name),
            ));
        }
    }
    Ok(())
}

pub(crate) fn bundle(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prelude: &str,
) -> Result<Bundle, CompileError> {
    let (files, order) = load(entry, read)?;
    check(&files, &order)?;
    let mut text = prelude.to_owned();
    let mut units = vec![];
    for &fi in &order {
        let f = &files[fi];
        let mut bytes = f.src.clone().into_bytes();
        for b in &f.blanks {
            for c in &mut bytes[b.start as usize..b.end as usize] {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
        }
        let start = text.len();
        text.push_str(&String::from_utf8_lossy(&bytes));
        text.push('\n');
        units.push(Unit {
            path: f.path.clone(),
            start,
            len: f.src.len(),
        });
    }
    Ok(Bundle {
        text,
        units,
        prelude: prelude.len(),
    })
}

impl Bundle {
    pub(crate) fn unit_at(&self, off: usize) -> &Unit {
        let i = self.units.partition_point(|u| u.start <= off);
        &self.units[i.saturating_sub(1)]
    }

    pub(crate) fn relocate(&self, mut e: CompileError) -> CompileError {
        if e.line == 0 {
            return e;
        }
        let off = offset(&self.text, e.line, e.col);
        if off < self.prelude {
            return in_prelude(e);
        }
        let u = self.unit_at(off);
        let src = &self.text[u.start..u.start + u.len];
        let rel = (off - u.start).min(src.len()) as u32;
        let (line, col) = line_col(src, Span::new(rel, rel));
        e.line = line;
        e.col = col;
        e.file = Some(u.path.clone());
        if let Some(f) = &mut e.fix {
            f.start = f.start.saturating_sub(u.start).min(src.len());
            f.end = f.end.saturating_sub(u.start).min(src.len());
            let (line, col) = line_col(src, Span::new(f.start as u32, f.end as u32));
            f.line = line;
            f.col = col;
        }
        e
    }
}

impl Bundle {
    pub(crate) fn relocate_sites(&self, sites: &mut [TrapSite]) {
        let mut starts: Vec<Vec<usize>> = vec![vec![]; self.units.len()];
        for s in sites {
            let i = self
                .units
                .partition_point(|u| u.start <= s.start)
                .saturating_sub(1);
            let u = &self.units[i];
            if starts[i].is_empty() {
                starts[i] = line_starts(&self.text[u.start..u.start + u.len]);
            }
            s.start = s.start.saturating_sub(u.start).min(u.len);
            s.end = s.end.saturating_sub(u.start).min(u.len);
            (s.line, s.col) = place(&starts[i], s.start);
            (s.end_line, s.end_col) = place(&starts[i], s.end);
            s.file = Some(u.path.clone());
        }
    }
}

fn offset(text: &str, line: usize, col: usize) -> usize {
    let mut start = 0;
    for _ in 1..line {
        match text[start..].find('\n') {
            Some(p) => start += p + 1,
            None => break,
        }
    }
    (start + col.saturating_sub(1)).min(text.len())
}
