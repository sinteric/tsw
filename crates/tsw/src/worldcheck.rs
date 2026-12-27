use oxc_ast::ast::{
    BindingIdentifier, Declaration, Function, Program, Statement, TSNamespaceDeclarationBody,
};
use oxc_span::{GetSpan, Span};

use crate::files::{self, decl_names, unsealed};
use crate::trees::Pairs;
use crate::wit::{Field, Interface, Wit};
use crate::world::{World, wit_ts};
use crate::{R, err_rule, err_rule_fix};

const RULE: &str = "export-matches-world";
pub(crate) const HOST_RULE: &str = "host-from-world";

fn shape(params: &[Wit], result: Option<&Wit>, is_async: bool, world: &World) -> String {
    let ps: Vec<String> = params
        .iter()
        .enumerate()
        .map(|(i, t)| format!("a{i}: {}", wit_ts(t, world.names())))
        .collect();
    let r = result.map_or_else(|| "void".to_owned(), |w| wit_ts(w, world.names()));
    if is_async {
        format!("({}) => Promise<{r}>", ps.join(", "))
    } else {
        format!("({}) => {r}", ps.join(", "))
    }
}

#[derive(Default)]
struct Alike(Pairs);

impl Alike {
    fn all<'w>(
        &mut self,
        a: impl IntoIterator<Item = &'w Wit>,
        b: impl IntoIterator<Item = &'w Wit>,
    ) -> bool {
        let (mut a, mut b) = (a.into_iter(), b.into_iter());
        loop {
            match (a.next(), b.next()) {
                (None, None) => return true,
                (Some(x), Some(y)) if self.two(x, y) => {}
                _ => return false,
            }
        }
    }

    fn fields(&mut self, a: &[Field], b: &[Field]) -> bool {
        a.iter().map(|f| &f.name).eq(b.iter().map(|f| &f.name))
            && self.all(a.iter().map(|f| &f.ty), b.iter().map(|f| &f.ty))
    }

    fn two(&mut self, a: &Wit, b: &Wit) -> bool {
        match (a, b) {
            (Wit::Tree(_), _) | (_, Wit::Tree(_)) => {
                self.0.met(a, b) || self.two(&a.opened(), &b.opened())
            }
            (Wit::List(a), Wit::List(b))
            | (Wit::Option(a), Wit::Option(b))
            | (Wit::Set(a), Wit::Set(b)) => self.two(a, b),
            (Wit::Tuple(a), Wit::Tuple(b)) => self.all(a, b),
            (Wit::Union(a), Wit::Union(b)) => self.all(a.members(), b.members()),
            (Wit::Map(m, j, a), Wit::Map(n, k, b)) => m == n && self.two(j, k) && self.two(a, b),
            (Wit::Record(a), Wit::Record(b)) => self.fields(a, b),
            (Wit::Func(a), Wit::Func(b)) => {
                let (p, q) = (a.params.iter(), b.params.iter());
                a.is_async == b.is_async
                    && self.all(p.map(|p| &p.ty), q.map(|p| &p.ty))
                    && self.all(&a.result, &b.result)
            }
            (Wit::Enum(_, a), Wit::Enum(_, b)) => a == b,
            (Wit::Tagged(_, s, a), Wit::Tagged(_, t, b)) => {
                let mut cases = a.iter().zip(b);
                s == t
                    && a.len() == b.len()
                    && cases.all(|((j, x), (k, y))| j == k && self.fields(x, y))
            }
            _ => a == b,
        }
    }
}

pub(crate) struct Given<'g> {
    pub(crate) from: u32,
    pub(crate) also: &'g files::Given,
}

struct Exported<'a, 's> {
    at: Span,
    id: &'a BindingIdentifier<'s>,
    name: String,
    func: &'a Function<'s>,
}

fn exported<'a, 's>(program: &'a Program<'s>, given: &Given<'_>) -> Vec<Exported<'a, 's>> {
    let mut out = vec![];
    for s in &program.body {
        let Statement::ExportDeclaration(e) = s else {
            continue;
        };
        let Declaration::FunctionDeclaration(func) = &e.declaration else {
            continue;
        };
        let (Some(id), false, true) = (&func.id, func.declare, func.body.is_some()) else {
            continue;
        };
        let names = if e.span.start >= given.from {
            vec![unsealed(id.name.as_str())]
        } else {
            let also = given.also.get(id.name.as_str());
            also.cloned().unwrap_or_default()
        };
        out.extend(names.into_iter().map(|name| Exported {
            at: e.span,
            id,
            name,
            func,
        }));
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

enum Host<'a> {
    Fn(String, Span),
    Class(&'a str, Span),
    Type(&'a str, Span),
}

fn hosts<'a>(st: &'a Statement<'_>) -> Vec<Host<'a>> {
    let d = match st {
        Statement::ExportDeclaration(e) => &e.declaration,
        _ => match st.as_declaration() {
            Some(d) => d,
            None => return vec![],
        },
    };
    match d {
        Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
            f.id.iter()
                .map(|id| Host::Fn(id.name.to_string(), id.span))
                .collect()
        }
        Declaration::ClassDeclaration(c) if c.declare => {
            c.id.iter()
                .map(|id| Host::Class(id.name.as_str(), id.span))
                .collect()
        }
        Declaration::TSNamespaceDeclaration(n) => {
            let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
                return vec![];
            };
            b.body
                .iter()
                .filter_map(|st| {
                    let d = match st {
                        Statement::ExportDeclaration(e) => Some(&e.declaration),
                        _ => st.as_declaration(),
                    };
                    let Some(Declaration::FunctionDeclaration(f)) = d else {
                        return None;
                    };
                    let id = f.id.as_ref()?;
                    Some(Host::Fn(format!("{}.{}", n.id.name, id.name), id.span))
                })
                .collect()
        }
        Declaration::TSTypeAliasDeclaration(t) => vec![Host::Type(t.id.name.as_str(), t.id.span)],
        Declaration::TSInterfaceDeclaration(i) => vec![Host::Type(i.id.name.as_str(), i.id.span)],
        _ => vec![],
    }
}

fn redeclared(st: &Statement<'_>, at: Span, what: &str) -> R<()> {
    err_rule_fix(
        at,
        HOST_RULE,
        format!(
            "the host's world already declares {what}, and the app sees the world's declarations: drop this declaration"
        ),
        Some((st.span(), String::new())),
    )
}

fn not_the_worlds(st: &Statement<'_>, world: &World) -> R<()> {
    let d = match st {
        Statement::ExportDeclaration(e) => Some(&e.declaration),
        _ => st.as_declaration(),
    };
    let names = d.map_or_default(decl_names);
    let clash = names.into_iter().find(|(name, _)| world.declares(name));
    clash.map_or(Ok(()), |(name, at)| {
        err_rule(
            at,
            HOST_RULE,
            format!("the host's world already declares `{name}`: give this another name"),
        )
    })
}

pub(crate) fn hosts_fit(program: &Program<'_>, prelude: u32, world: &World) -> R<()> {
    for st in &program.body {
        if st.span().start < prelude {
            continue;
        }
        for h in hosts(st) {
            match h {
                Host::Fn(name, at) if world.import(&name).is_some() => {
                    return redeclared(st, at, &format!("function `{name}`"));
                }
                Host::Fn(name, at) => {
                    return err_rule(
                        at,
                        HOST_RULE,
                        format!(
                            "the host gives no function `{name}`: an app calls only the functions its host's world gives, so call one of those or write this step in the app.{}",
                            choices(&name, world.imports.iter().map(|f| f.name.as_str()))
                        ),
                    );
                }
                Host::Class(name, at) if world.resource(name).is_some() => {
                    return redeclared(st, at, &format!("class `{name}`"));
                }
                Host::Class(name, at) => {
                    return err_rule(
                        at,
                        HOST_RULE,
                        format!(
                            "the host gives no resource `{name}`: an app uses only the resources its host's world gives.{}",
                            choices(name, world.resources.iter().map(|r| r.name.as_str()))
                        ),
                    );
                }
                Host::Type(name, at) if world.named_type(name).is_some() => {
                    return redeclared(st, at, &format!("type `{name}`"));
                }
                Host::Type(..) => {}
            }
        }
        not_the_worlds(st, world)?;
    }
    Ok(())
}

pub(crate) fn check(
    program: &Program<'_>,
    given: &Given<'_>,
    interface: &Interface,
    world: &World,
) -> R<()> {
    let decls = exported(program, given);
    for Exported {
        at,
        id,
        name,
        func: f,
    } in &decls
    {
        let Some(want) = world.exports.iter().find(|w| w.name == *name) else {
            if world.open_exports {
                continue;
            }
            if at.start < given.from {
                return err_rule(
                    id.span,
                    RULE,
                    format!(
                        "the host does not call `{name}`: its world has no export by that name, so the main file does not export it again"
                    ),
                );
            }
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
        let params = item.func.param_types();
        let result = item.func.result.as_ref();
        let mut alike = Alike::default();
        if !alike.all(&params, &want.params) || !alike.all(result, &want.result) {
            let got = shape(&params, result, f.r#async, world);
            return err_rule(
                id.span,
                RULE,
                format!("the host calls `{name}` as {wanted}, but it is {got}"),
            );
        }
    }
    for want in &world.exports {
        let found = decls.iter().any(|d| d.name == want.name);
        if !found {
            let wanted = shape(&want.params, want.result.as_ref(), want.is_async, world);
            let head = if want.is_async {
                "export async function"
            } else {
                "export function"
            };
            return err_rule(
                Span::new(given.from, given.from),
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
