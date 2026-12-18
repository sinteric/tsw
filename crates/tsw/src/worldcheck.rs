use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Declaration, Function, Program, PropertyKey, Statement,
    TSNamespaceDeclarationBody, TSTypeParameterDeclaration,
};
use oxc_span::{GetSpan, Span};

use crate::wit::{Interface, Wit};
use crate::world::{
    World, WorldFunc, declare_class, declare_fn, param_ts, result_ts, space_fn, wit_ts,
};
use crate::{R, err_rule, err_rule_fix};

const RULE: &str = "export-matches-world";
const HOST_RULE: &str = "host-from-world";

fn shape(params: &[Wit], result: Option<&Wit>, is_async: bool, world: &World) -> String {
    let ps: Vec<String> = params
        .iter()
        .enumerate()
        .map(|(i, t)| format!("a{i}: {}", wit_ts(t, &world.types)))
        .collect();
    let r = result.map_or_else(|| "void".to_owned(), |w| wit_ts(w, &world.types));
    if is_async {
        format!("({}) => Promise<{r}>", ps.join(", "))
    } else {
        format!("({}) => {r}", ps.join(", "))
    }
}

fn exported<'a, 's>(program: &'a Program<'s>, from: u32) -> Vec<(Span, &'a Function<'s>)> {
    program
        .body
        .iter()
        .filter_map(|s| match s {
            Statement::ExportDeclaration(e) if e.span.start >= from => match &e.declaration {
                Declaration::FunctionDeclaration(f) if !f.declare && f.body.is_some() => {
                    Some((e.span, &**f))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

enum Host<'a, 's> {
    Fn(&'a Function<'s>, Option<&'a str>),
    Class(&'a Class<'s>),
}

fn hosts<'a, 's>(program: &'a Program<'s>) -> Vec<Host<'a, 's>> {
    let mut out = vec![];
    for st in &program.body {
        let d = match st {
            Statement::ExportDeclaration(e) => &e.declaration,
            _ => match st.as_declaration() {
                Some(d) => d,
                None => continue,
            },
        };
        match d {
            Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
                out.push(Host::Fn(f, None));
            }
            Declaration::ClassDeclaration(c) if c.declare => out.push(Host::Class(c)),
            Declaration::TSNamespaceDeclaration(n) => {
                let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
                    continue;
                };
                for st in &b.body {
                    let d = match st {
                        Statement::ExportDeclaration(e) => Some(&e.declaration),
                        _ => st.as_declaration(),
                    };
                    if let Some(Declaration::FunctionDeclaration(f)) = d {
                        out.push(Host::Fn(f, Some(n.id.name.as_str())));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = if ca == cb {
                prev
            } else {
                1 + prev.min(row[j]).min(row[j + 1])
            };
            prev = here;
        }
    }
    row[b.len()]
}

fn choices<'w>(name: &str, names: impl Iterator<Item = &'w str>) -> String {
    let mut ns: Vec<&str> = names.collect();
    if ns.is_empty() {
        return String::new();
    }
    ns.sort_by_key(|n| (distance(name, n), *n));
    let shown: Vec<String> = ns.iter().take(8).map(|n| format!("`{n}`")).collect();
    let more = if ns.len() > 8 {
        format!(" and {} more", ns.len() - 8)
    } else {
        String::new()
    };
    format!(" It gives {}{more}.", shown.join(", "))
}

fn same_fn(
    interface: &Interface,
    iname: &str,
    lead: usize,
    names: &[String],
    want: &WorldFunc,
) -> bool {
    let Some(item) = interface.import(iname) else {
        return false;
    };
    let result = if want.is_async {
        match interface.import(&format!("[result]{iname}")) {
            Some(r) => r.result.clone(),
            None => return false,
        }
    } else {
        if interface.import(&format!("[result]{iname}")).is_some() {
            return false;
        }
        item.result.clone()
    };
    if result != want.result || item.params.len() != lead + want.params.len() {
        return false;
    }
    item.params[lead..]
        .iter()
        .zip(&want.params)
        .zip(names)
        .all(|((got, w), pname)| match &w.func {
            None => *got == w.ty,
            Some(cb) => *got == Wit::Func && same_callback(interface, iname, pname, cb),
        })
}

fn same_callback(interface: &Interface, iname: &str, pname: &str, want: &WorldFunc) -> bool {
    let ename = format!("[fn]{iname}.{pname}");
    let Some(item) = interface.export(&ename) else {
        return false;
    };
    let result = if want.is_async {
        if item.result.is_some() {
            return false;
        }
        match interface.export(&format!("{ename}$result")) {
            Some(r) => r.result.clone(),
            None => return false,
        }
    } else {
        if interface.export(&format!("{ename}$result")).is_some() {
            return false;
        }
        item.result.clone()
    };
    let params: Vec<Wit> = want.params.iter().map(|p| p.ty.clone()).collect();
    result == want.result && item.params == params
}

fn param_names(f: &Function<'_>) -> Vec<String> {
    f.params
        .items
        .iter()
        .map(|p| match &p.pattern {
            BindingPattern::BindingIdentifier(b) => b.name.to_string(),
            _ => String::new(),
        })
        .collect()
}

fn generic_count(n: Option<usize>, want: &[String]) -> bool {
    n.unwrap_or(0) == want.len()
}

fn norm(text: &str, rename: &[(&str, &str)]) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if !(c.is_alphanumeric() || c == '_' || c == '$') {
            if !c.is_whitespace() {
                out.push(c);
            }
            i += 1;
            continue;
        }
        let start = i;
        while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') {
            i += 1;
        }
        let word: String = cs[start..i].iter().collect();
        let mut j = i;
        while j < cs.len() && cs[j].is_whitespace() {
            j += 1;
        }
        if cs.get(j) == Some(&':') {
            i = j + 1;
            continue;
        }
        if word == "readonly" {
            continue;
        }
        let word = rename
            .iter()
            .find(|(from, _)| *from == word)
            .map_or(word.as_str(), |(_, to)| *to);
        out.push_str(word);
    }
    out
}

fn same_text(
    src: &str,
    f: &Function<'_>,
    rename: &[(&str, &str)],
    want: &WorldFunc,
    named: &[(String, Wit)],
) -> bool {
    if f.params.rest.is_some() || f.params.items.len() != want.params.len() {
        return false;
    }
    let fits = f.params.items.iter().zip(&want.params).all(|(p, w)| {
        p.type_annotation.as_ref().is_some_and(|ta| {
            norm(ta.type_annotation.span().source_text(src), rename)
                == norm(&param_ts(w, named), &[])
        })
    });
    let got = f.return_type.as_ref().map_or_else(
        || "void".to_owned(),
        |ta| norm(ta.type_annotation.span().source_text(src), rename),
    );
    fits && got == norm(&result_ts(want, named), &[])
}

fn renames<'a>(
    params: Option<&'a oxc_allocator::Box<'_, TSTypeParameterDeclaration<'_>>>,
    want: &'a [String],
) -> Vec<(&'a str, &'a str)> {
    params.map_or_else(Vec::new, |t| {
        t.params
            .iter()
            .zip(want)
            .map(|(p, w)| (p.name.name.as_str(), w.as_str()))
            .collect()
    })
}

fn check_fn(
    src: &str,
    f: &Function<'_>,
    space: Option<&str>,
    interface: &Interface,
    world: &World,
) -> R<()> {
    let Some(id) = &f.id else { return Ok(()) };
    let qualified = space.map(|sp| format!("{sp}.{}", id.name));
    let name = qualified.as_deref().unwrap_or(id.name.as_str());
    let Some(want) = world.import(name) else {
        return err_rule(
            id.span,
            HOST_RULE,
            format!(
                "the host gives no function `{name}`: an app calls only the functions its host's world gives, so call one of those or write this step in the app.{}",
                choices(name, world.imports.iter().map(|f| f.name.as_str()))
            ),
        );
    };
    let n = f.type_parameters.as_ref().map(|t| t.params.len());
    let fits = if want.type_params.is_empty() && n.is_none() {
        same_fn(interface, name, 0, &param_names(f), want)
    } else {
        generic_count(n, &want.type_params)
            && same_text(
                src,
                f,
                &renames(f.type_parameters.as_ref(), &want.type_params),
                want,
                &world.types,
            )
    };
    if fits {
        return Ok(());
    }
    let decl = match space {
        Some(_) => space_fn(want, &world.types),
        None => declare_fn(want, &world.types),
    };
    let names = param_names(f);
    let other = world
        .imports
        .iter()
        .find(|o| {
            o.name != name && o.type_params.is_empty() && same_fn(interface, name, 0, &names, o)
        })
        .map_or_else(String::new, |o| {
            format!(", or to pass this shape, call `{}`", o.name)
        });
    err_rule_fix(
        id.span,
        HOST_RULE,
        format!("the host gives `{name}` as `{decl}`: declare it that way{other}"),
        Some((f.span, decl)),
    )
}

fn check_class(src: &str, c: &Class<'_>, interface: &Interface, world: &World) -> R<()> {
    let Some(id) = &c.id else { return Ok(()) };
    let name = id.name.as_str();
    let Some(want) = world.resource(name) else {
        return err_rule(
            id.span,
            HOST_RULE,
            format!(
                "the host gives no resource `{name}`: an app uses only the resources its host's world gives.{}",
                choices(name, world.resources.iter().map(|r| r.name.as_str()))
            ),
        );
    };
    let decl = declare_class(want, &world.types);
    let wrong = || {
        err_rule_fix(
            id.span,
            HOST_RULE,
            format!("the host gives `{name}` as `{decl}`: declare it that way"),
            Some((c.span, decl.clone())),
        )
    };
    let n = c.type_parameters.as_ref().map(|t| t.params.len());
    if !generic_count(n, &want.type_params) {
        return wrong();
    }
    let rename = renames(c.type_parameters.as_ref(), &want.type_params);
    for el in &c.body.body {
        let ClassElement::MethodDefinition(m) = el else {
            continue;
        };
        let PropertyKey::StaticIdentifier(k) = &m.key else {
            continue;
        };
        let Some(wm) = want.methods.iter().find(|w| w.name == k.name.as_str()) else {
            return err_rule(
                k.span,
                HOST_RULE,
                format!(
                    "the host gives `{name}` no method `{}`.{}",
                    k.name,
                    choices(&k.name, want.methods.iter().map(|m| m.name.as_str()))
                ),
            );
        };
        let fits = if want.type_params.is_empty() {
            same_fn(
                interface,
                &format!("[method]{name}.{}", k.name),
                1,
                &param_names(&m.value),
                wm,
            )
        } else {
            m.value.type_parameters.is_none() && same_text(src, &m.value, &rename, wm, &world.types)
        };
        if !fits {
            return wrong();
        }
    }
    Ok(())
}

pub(crate) fn check(
    program: &Program<'_>,
    from: u32,
    interface: &Interface,
    world: &World,
) -> R<()> {
    for h in hosts(program) {
        match h {
            Host::Fn(f, space) => check_fn(program.source_text, f, space, interface, world)?,
            Host::Class(c) => check_class(program.source_text, c, interface, world)?,
        }
    }
    let decls = exported(program, from);
    for (at, f) in &decls {
        let Some(id) = &f.id else { continue };
        let name = id.name.as_str();
        let Some(want) = world.exports.iter().find(|w| w.name == name) else {
            return err_rule_fix(
                id.span,
                RULE,
                format!(
                    "the host does not call `{name}`: its world has no export by that name, so drop `export`"
                ),
                Some((Span::new(at.start, f.span.start), String::new())),
            );
        };
        let wanted = shape(&want.params, want.result.as_ref(), want.is_async, world);
        if f.r#async && !want.is_async {
            return err_rule(
                id.span,
                RULE,
                format!(
                    "`{name}` is async, but the host calls it as {wanted}, which returns at once: drop `async` and `await` here; to wait on the host from it, hand an `async` arrow to a host function that takes a function returning `Promise`"
                ),
            );
        }
        if !f.r#async && want.is_async {
            return err_rule(
                id.span,
                RULE,
                format!(
                    "the host calls `{name}` as {wanted} and waits for it: declare it `export async function {name}(...): Promise<...>`"
                ),
            );
        }
        let Some(item) = interface.export(name) else {
            continue;
        };
        let result = if f.r#async {
            interface
                .export(&format!("{name}$result"))
                .and_then(|r| r.result.clone())
        } else {
            item.result.clone()
        };
        if item.params != want.params || result != want.result {
            let got = shape(&item.params, result.as_ref(), f.r#async, world);
            return err_rule(
                id.span,
                RULE,
                format!("the host calls `{name}` as {wanted}, but it is {got}"),
            );
        }
    }
    for want in &world.exports {
        let found = decls.iter().any(|(_, f)| {
            f.id.as_ref()
                .is_some_and(|id| id.name == want.name.as_str())
        });
        if !found {
            let wanted = shape(&want.params, want.result.as_ref(), want.is_async, world);
            let head = if want.is_async {
                "export async function"
            } else {
                "export function"
            };
            return err_rule(
                Span::new(from, from),
                RULE,
                format!(
                    "the host calls `{}` as {wanted}: add `{head} {}(...)`",
                    want.name, want.name
                ),
            );
        }
    }
    Ok(())
}
