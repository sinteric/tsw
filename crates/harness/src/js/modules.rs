use std::fmt::Write as _;

use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, ImportDeclarationSpecifier, Program, Statement, StringLiteral};
use oxc_parser::Parser;
use oxc_span::SourceType;
use tsw::Module;

use super::print;

struct Links<'m> {
    path: &'m str,
    modules: &'m [Module],
}

impl Links<'_> {
    fn of(&self, source: &StringLiteral) -> Result<String, String> {
        let spec = source.value.as_str().unwrap_or("");
        let mut parts: Vec<&str> = self.path.split('/').collect();
        parts.pop();
        for part in spec.split('/') {
            match part {
                "." => {}
                ".." => {
                    parts.pop();
                }
                name => parts.push(name),
            }
        }
        let path = parts.join("/");
        let at = self.modules.iter().position(|m| m.path == path);
        at.map(|i| format!("$file{i}"))
            .ok_or_else(|| format!("no module `{path}`"))
    }

    fn imports(&self, program: &Program) -> Result<String, String> {
        let mut out = String::new();
        for st in &program.body {
            let Statement::ImportDeclaration(d) = st else {
                continue;
            };
            let from = self.of(&d.source)?;
            for s in d.specifiers.iter().flatten() {
                let here = &s.local().name;
                let _ = match s {
                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                        let name = s.imported.name();
                        writeln!(
                            out,
                            "const {{ {name}: {here}, __j_{name}: __j_{here} }} = {from};"
                        )
                    }
                    _ => writeln!(out, "const {here} = {from};"),
                };
            }
        }
        Ok(out)
    }

    fn exports(&self, program: &Program) -> Result<String, String> {
        let mut all = String::new();
        let mut named = String::new();
        for st in &program.body {
            match st {
                Statement::ExportAllDeclaration(d) => {
                    let _ = write!(all, "...{}, ", self.of(&d.source)?);
                }
                Statement::ExportFromDeclaration(d) => {
                    let from = self.of(&d.source)?;
                    for s in &d.specifiers {
                        let (name, given) = (s.local.name(), s.exported.name());
                        let _ = write!(
                            named,
                            "{given}: {from}.{name}, __j_{given}: {from}.__j_{name}, "
                        );
                    }
                }
                Statement::ExportDeclaration(d) => given(&d.declaration, &mut named),
                _ => {}
            }
        }
        Ok(format!("{all}{named}"))
    }
}

fn given(d: &Declaration, out: &mut String) {
    let _ = match d {
        Declaration::FunctionDeclaration(f) => {
            let name = f.id.as_ref().map_or("", |id| id.name.as_str());
            write!(
                out,
                "{name}: typeof {name} === \"undefined\" ? undefined : {name}, "
            )
        }
        Declaration::ClassDeclaration(c) => {
            let name = c.id.as_ref().map_or("", |id| id.name.as_str());
            write!(
                out,
                "{name}, __j_{name}: typeof __j_{name} === \"undefined\" ? undefined : __j_{name}, "
            )
        }
        Declaration::VariableDeclaration(v) => {
            let names = v.declarations.iter();
            names
                .flat_map(|d| d.id.get_binding_identifiers())
                .try_for_each(|id| write!(out, "{}, ", id.name))
        }
        Declaration::TSTypeAliasDeclaration(t) => write!(out, "__j_{}, ", t.id.name),
        Declaration::TSInterfaceDeclaration(t) => write!(out, "__j_{}, ", t.id.name),
        Declaration::TSNamespaceDeclaration(n) => write!(out, "{}, ", n.id.name),
        _ => Ok(()),
    };
}

pub(crate) fn to_modules(
    modules: &[Module],
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, m) in modules.iter().enumerate() {
        let src = read(&m.path).unwrap_or_default();
        let alloc = Allocator::default();
        let program = Parser::new(&alloc, &src, SourceType::ts()).parse().program;
        let links = Links {
            path: &m.path,
            modules,
        };
        let (imports, exports) = (links.imports(&program)?, links.exports(&program)?);
        let body = print(&program, &src, &m.numbers, &m.widened)
            .map_err(|e| format!("{}: {e}", m.path))?;
        let _ = writeln!(
            out,
            "const $file{i} = (() => {{\n{imports}{body}\nreturn {{ {exports} }};\n}})();"
        );
    }
    let _ = writeln!(
        out,
        "Object.assign(globalThis, $file{});",
        modules.len().saturating_sub(1)
    );
    Ok(out)
}
