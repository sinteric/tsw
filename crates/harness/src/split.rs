use std::fmt::Write as _;

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Declaration, ImportDeclarationSpecifier, Program, Statement};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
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

struct Shared {
    text: String,
    names: Vec<String>,
    may_change: bool,
    needs: usize,
}

fn last_needed(program: &Program<'_>) -> Vec<usize> {
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scoping = sem.scoping();
    let at = |span: Span| {
        program
            .body
            .partition_point(|st| st.span().end <= span.start)
    };
    let mut out: Vec<usize> = (0..program.body.len()).collect();
    for symbol in scoping.iter_bindings_in(scoping.root_scope_id()) {
        let made = at(scoping.symbol_span(symbol));
        for r in scoping.get_resolved_references(symbol) {
            let used = at(sem.nodes().get_node(r.node_id()).kind().span());
            out[used] = out[used].max(made);
        }
    }
    out
}

fn chunks(all: &[Shared], parts: usize) -> Vec<&[Shared]> {
    let per = all.len().div_ceil(parts).max(1);
    let mut out = vec![];
    let (mut from, mut needs) = (0, 0);
    for (i, s) in all.iter().enumerate() {
        needs = needs.max(s.needs);
        if i + 1 - from >= per && needs <= i {
            out.push(&all[from..=i]);
            from = i + 1;
        }
    }
    if from < all.len() {
        out.push(&all[from..]);
    }
    out
}

struct Top {
    name: String,
    given: String,
}

impl Top {
    fn listed(&self) -> String {
        if self.name == self.given {
            self.name.clone()
        } else {
            format!("{} as {}", self.given, self.name)
        }
    }
}

struct Part {
    path: String,
    text: String,
    tops: Vec<Top>,
}

impl Part {
    fn names(&self) -> String {
        let all: Vec<String> = self.tops.iter().map(Top::listed).collect();
        all.join(", ")
    }

    fn keeps_names(&self) -> bool {
        self.tops.iter().all(|t| t.name == t.given)
    }
}

fn may_change(st: &Statement<'_>) -> bool {
    match st.as_declaration() {
        Some(Declaration::FunctionDeclaration(f)) => !f.declare,
        Some(Declaration::ClassDeclaration(c)) => !c.declare,
        Some(Declaration::VariableDeclaration(v)) => {
            let mut all = v.declarations.iter();
            all.all(|d| matches!(d.id, BindingPattern::BindingIdentifier(_)))
        }
        _ => false,
    }
}

pub fn split(src: &str, parts: usize) -> Vec<(String, String)> {
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    let mut shared = vec![];
    let mut main = String::new();
    let needed = last_needed(&ret.program);
    let mut place = vec![0; needed.len()];
    for (i, st) in ret.program.body.iter().enumerate() {
        let text = &src[st.span().start as usize..st.span().end as usize];
        match st {
            Statement::ExportDeclaration(_) => {
                main.push_str(text);
                main.push_str("\n\n");
            }
            _ => {
                let ns = st.as_declaration().map_or_default(names);
                place[i] = shared.len();
                shared.push(Shared {
                    text: format!("export {text}\n\n"),
                    names: ns,
                    may_change: may_change(st),
                    needs: needed[i],
                });
            }
        }
    }
    for s in &mut shared {
        s.needs = place[s.needs];
    }
    let parts = parts.clamp(1, shared.len().max(1));
    let mut files: Vec<Part> = vec![];
    for (k, chunk) in chunks(&shared, parts).into_iter().enumerate() {
        let mut text = String::new();
        for f in files.iter().filter(|f| !f.tops.is_empty()) {
            let name = f.path.trim_start_matches("lib/");
            let _ = writeln!(text, "import {{ {} }} from \"./{name}\";", f.names());
        }
        let mut tops: Vec<Top> = vec![];
        for s in chunk {
            text.push_str(&s.text);
            for name in &s.names {
                let same = s.may_change && k % 3 != 1;
                let given = if same {
                    format!("same{}", tops.len())
                } else {
                    name.clone()
                };
                let name = name.clone();
                tops.push(Top { name, given });
            }
        }
        files.push(Part {
            path: format!("lib/part{k}.ts"),
            text: by_file(&renamed(&text, &tops)),
            tops,
        });
    }
    let named: Vec<&Part> = files.iter().filter(|f| !f.tops.is_empty()).collect();
    let mut head = String::new();
    let mut index = String::new();
    if parts.is_multiple_of(2) {
        for f in &named {
            let what = if f.keeps_names() {
                "*".to_owned()
            } else {
                format!("{{ {} }}", f.names())
            };
            let _ = writeln!(index, "export {what} from \"./{}\";", f.path);
        }
        let tops = named.iter().flat_map(|f| &f.tops);
        let all: Vec<&str> = tops.map(|t| t.name.as_str()).collect();
        let _ = writeln!(head, "import {{ {} }} from \"./index.ts\";", all.join(", "));
    } else {
        for f in &named {
            let _ = writeln!(head, "import {{ {} }} from \"./{}\";", f.names(), f.path);
        }
    }
    let mut out = vec![("main.ts".to_owned(), by_file(&format!("{head}\n{main}")))];
    if !index.is_empty() {
        out.push(("index.ts".to_owned(), index));
    }
    out.extend(files.into_iter().map(|f| (f.path, f.text)));
    out
}

fn edited(src: &str, mut edits: Vec<(Span, String)>) -> String {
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

fn uses(sem: &Semantic<'_>, symbol: SymbolId, name: &str, to: &str) -> Vec<(Span, String)> {
    let all = sem.scoping().get_resolved_references(symbol);
    let all = all.filter(|r| {
        let within = sem.nodes().parent_kind(r.node_id());
        !(["f32", "f64"].contains(&name) && matches!(within, AstKind::TSTypeReference(_)))
    });
    let edits = all.map(|r| {
        let node = sem.nodes().get_node(r.node_id());
        let short = matches!(
            sem.nodes().parent_kind(node.id()),
            AstKind::ObjectProperty(p) if p.shorthand
        );
        let key = if short {
            format!("{name}: ")
        } else {
            String::new()
        };
        (node.kind().span(), format!("{key}{to}"))
    });
    edits.collect()
}

fn renamed(src: &str, tops: &[Top]) -> String {
    let alloc = Allocator::default();
    let program = Parser::new(&alloc, src, SourceType::ts()).parse().program;
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&program)
        .semantic;
    let scoping = sem.scoping();
    let mut edits = vec![];
    for t in tops.iter().filter(|t| t.name != t.given) {
        let mut own = scoping.iter_bindings_in(scoping.root_scope_id());
        let Some(symbol) = own.find(|s| scoping.symbol_name(*s) == t.name) else {
            continue;
        };
        edits.push((scoping.symbol_span(symbol), t.given.clone()));
        edits.extend(uses(&sem, symbol, &t.name, &t.given));
    }
    edited(src, edits)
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
        for s in specs {
            let ImportDeclarationSpecifier::ImportSpecifier(s) = s else {
                continue;
            };
            let to = format!("{file}.{}", s.imported.name());
            edits.extend(uses(&sem, s.local.symbol_id(), &s.local.name, &to));
        }
    }
    edited(src, edits)
}
