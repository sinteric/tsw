use std::fmt::Write as _;

use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Statement};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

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
        let path = format!("lib/part{k}.ts");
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
        files.push((path, text, ns));
    }
    let mut head = String::new();
    for (p, _, ns) in &files {
        if !ns.is_empty() {
            let _ = writeln!(head, "import {{ {} }} from \"./{p}\";", ns.join(", "));
        }
    }
    let mut out = vec![("main.ts".to_owned(), format!("{head}\n{main}"))];
    out.extend(files.into_iter().map(|(p, t, _)| (p, t)));
    out
}
