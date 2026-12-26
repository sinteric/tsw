use std::fmt::Write as _;

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, ImportDeclarationSpecifier, Statement};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};

fn names(d: &Declaration<'_>) -> Vec<String> {
    match d {
        Declaration::FunctionDeclaration(f) => f.id.iter().map(|i| i.name.to_string()).collect(),
        Declaration::ClassDeclaration(c) => c.id.iter().map(|i| i.name.to_string()).collect(),
        Declaration::TSTypeAliasDeclaration(t) => vec![t.id.name.to_string()],
        Declaration::TSInterfaceDeclaration(i) => vec![i.id.name.to_string()],
        Declaration::VariableDeclaration(v) => v
            .declarations
            .iter()
            .flat_map(|d| d.id.get_binding_identifiers())
            .map(|i| i.name.to_string())
            .collect(),
        _ => vec![],
    }
}

pub fn split(src: &str, parts: usize) -> Vec<(String, String)> {
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    let mut shared = vec![];
    let mut main = String::new();
    for st in &ret.program.body {
        let text = &src[st.span().start as usize..st.span().end as usize];
        match st {
            Statement::ExportDeclaration(_) => {
                main.push_str(text);
                main.push_str("\n\n");
            }
            _ => {
                let ns = st.as_declaration().map_or_default(names);
                shared.push((format!("export {text}\n\n"), ns));
            }
        }
    }
    let parts = parts.clamp(1, shared.len().max(1));
    let per = shared.len().div_ceil(parts).max(1);
    let mut files: Vec<(String, String, Vec<String>)> = vec![];
    for (k, chunk) in shared.chunks(per).enumerate() {
        let mut text = String::new();
        for (p, _, ns) in files.iter().filter(|f| !f.2.is_empty()) {
            let name = p.trim_start_matches("lib/");
            let _ = writeln!(text, "import {{ {} }} from \"./{name}\";", ns.join(", "));
        }
        let mut ns = vec![];
        for (t, n) in chunk {
            text.push_str(t);
            ns.extend(n.iter().cloned());
        }
        files.push((format!("lib/part{k}.ts"), by_file(&text), ns));
    }
    let named: Vec<&(String, String, Vec<String>)> =
        files.iter().filter(|f| !f.2.is_empty()).collect();
    let mut head = String::new();
    let mut index = String::new();
    if parts.is_multiple_of(2) {
        for (p, _, _) in &named {
            let _ = writeln!(index, "export * from \"./{p}\";");
        }
        let all: Vec<&str> = named
            .iter()
            .flat_map(|f| &f.2)
            .map(String::as_str)
            .collect();
        let _ = writeln!(head, "import {{ {} }} from \"./index.ts\";", all.join(", "));
    } else {
        for (p, _, ns) in &named {
            let _ = writeln!(head, "import {{ {} }} from \"./{p}\";", ns.join(", "));
        }
    }
    let mut out = vec![("main.ts".to_owned(), by_file(&format!("{head}\n{main}")))];
    if !index.is_empty() {
        out.push(("index.ts".to_owned(), index));
    }
    out.extend(files.into_iter().map(|(p, t, _)| (p, t)));
    out
}

fn by_file(src: &str) -> String {
    let alloc = Allocator::default();
    let program = Parser::new(&alloc, src, SourceType::ts()).parse().program;
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&program)
        .semantic;
    let imports = program.body.iter().filter_map(|st| match st {
        Statement::ImportDeclaration(d) => d.specifiers.as_ref().map(|s| (d, s)),
        _ => None,
    });
    let mut edits: Vec<(Span, String)> = vec![];
    for (k, (d, specs)) in imports.enumerate().filter(|(k, _)| k % 2 == 0) {
        let file = format!("file{k}");
        let from = d.source.span.source_text(src);
        edits.push((d.span, format!("import * as {file} from {from};")));
        for local in specs.iter().map(ImportDeclarationSpecifier::local) {
            for r in sem.scoping().get_resolved_references(local.symbol_id()) {
                let node = sem.nodes().get_node(r.node_id());
                let name = &local.name;
                let short = matches!(
                    sem.nodes().parent_kind(node.id()),
                    AstKind::ObjectProperty(p) if p.shorthand
                );
                let key = if short {
                    format!("{name}: ")
                } else {
                    String::new()
                };
                edits.push((node.kind().span(), format!("{key}{file}.{name}")));
            }
        }
    }
    edits.sort_by_key(|(at, _)| at.start);
    let mut out = String::new();
    let mut from = 0;
    for (at, text) in edits {
        out.push_str(&src[from..at.start as usize]);
        out.push_str(&text);
        from = at.end as usize;
    }
    out.push_str(&src[from..]);
    out
}
