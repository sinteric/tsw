use std::collections::HashSet;

use oxc_ast::ast::{BindingPattern, FormalParameters, TSType};
use oxc_span::{GetSpan, Span};
use oxc_str::Ident;

use crate::CompileError;
use crate::files::{file_mark, unsealed};
use crate::ir::ParamName;
use crate::types::{Ro, Ty};
use crate::typetab::Types;
use crate::wit::{Wit, param_name};
use crate::world::WorldType;

use super::resolve::Alias;
use super::{Check, Checked};

struct Naming<'c, 's> {
    cx: Check<'s>,
    types: &'c Types,
    seen: HashSet<Ty>,
    out: Vec<(String, WorldType)>,
    clash: Option<CompileError>,
}

pub(crate) fn param_names(ps: &FormalParameters<'_>) -> Vec<ParamName> {
    let written = ps.items.iter().map(|p| match &p.pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    });
    let written: Vec<Option<&str>> = written.collect();
    let mut free = (0..)
        .map(param_name)
        .filter(|n| !written.contains(&Some(n.as_str())));
    let names = written.iter().zip(&ps.items).map(|(n, p)| ParamName {
        name: match n {
            Some(n) => (*n).to_owned(),
            None => free.next().unwrap_or_default(),
        },
        optional: p.optional,
    });
    names.collect()
}

fn is_name(n: &str) -> bool {
    n.chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

impl<'s> Naming<'_, 's> {
    fn all<'t>(&mut self, ts: impl IntoIterator<Item = &'t Ty>) {
        for t in ts {
            self.ty(t);
        }
    }

    fn ty(&mut self, t: &Ty) {
        let types = self.types;
        match t {
            Ty::Array(x, ..) | Ty::Null(x, _) => self.ty(x),
            Ty::Fn(k) => {
                let f = &types.fns[*k];
                self.all(f.params.iter().chain([&f.ret]));
            }
            Ty::Struct(i, _) if let Some(own) = &types.structs[*i].own => self.all(&own.args),
            Ty::Struct(i, _) => {
                let fields = types.fields(*i).iter().map(|(_, t)| t);
                self.shape(Ty::Struct(*i, Ro::Mut), &types.structs[*i].name, fields);
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) if types.unions[*u].tag.is_empty() => {
                let def = &types.unions[*u];
                let made = def.variants.iter().map(|st| Ty::Struct(*st, Ro::Mut));
                let made: Vec<Ty> = made.collect();
                self.shape(Ty::Union(*u, Ro::Mut), &def.name, &made);
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                let def = &types.unions[*u];
                let fields = def.variants.iter().flat_map(|v| types.fields(*v));
                let fields = fields.map(|(_, t)| t);
                self.shape(Ty::Union(*u, Ro::Mut), &def.name, fields);
            }
            Ty::Lits(i) if types.lits[*i].name.is_some() => {
                self.shape(t.clone(), &types.lits_name(*i), []);
            }
            Ty::Nums(..) | Ty::Forms(_) | Ty::Mix(_) if !self.seen.contains(&t.plain()) => {
                let t = t.plain();
                match self.alias_of(&t) {
                    Some(name) => self.shape(t.clone(), name, &types.parts(&t)),
                    None => {
                        self.seen.insert(t.clone());
                        self.all(&types.parts(&t));
                    }
                }
            }
            _ => {}
        }
    }

    fn alias_of(&mut self, t: &Ty) -> Option<&'s str> {
        let own = self.cx.library_from;
        let aliases = self.cx.aliases.iter();
        let mut written: Vec<(u32, &'s str, &'s TSType<'s>)> = aliases
            .filter_map(|(name, a)| match a {
                Alias::Plain(t) => Some((t.span().start, *name, *t)),
                Alias::Made(_) => None,
            })
            .filter(|(at, ..)| *at < own)
            .collect();
        written.sort_by_key(|(at, ..)| *at);
        let mut names = written.into_iter();
        names
            .find(|(.., w)| self.cx.resolve(w).is_ok_and(|w| w.plain() == *t))
            .map(|(_, name, _)| name)
    }

    fn shape<'t>(&mut self, t: Ty, name: &str, parts: impl IntoIterator<Item = &'t Ty>) {
        if !self.seen.insert(t.clone()) {
            return;
        }
        self.all(parts);
        let plain = unsealed(name);
        let (name, made) = if let Some((generic, _)) = self.cx.inst_args.get(&t) {
            (*generic, self.template(generic))
        } else if is_name(&plain) {
            let made = self
                .types
                .final_wit(&t)
                .map(|w| WorldType::plain(&plain, w));
            (name, made)
        } else {
            return;
        };
        let Some(made) = made else { return };
        match self.out.iter().find(|(_, o)| o.name == made.name) {
            None => self.out.push((name.to_owned(), made)),
            Some((first, o)) if first != name && *o != made => {
                let names = [first.clone(), name.to_owned()];
                self.clash.get_or_insert_with(|| self.cx.two_types(&names));
            }
            Some(_) => {}
        }
    }

    fn template(&mut self, generic: &str) -> Option<WorldType> {
        let (name, d) = self.cx.gtypes.get_key_value(generic)?;
        let (name, params) = (*name, d.params.clone());
        let args = params
            .names
            .iter()
            .map(|p| Ty::Res(self.cx.new_resource(p, (*p).to_owned())));
        let args = args.collect();
        let made = self.cx.inst_type(name, args, Span::default()).ok()?;
        let t = WorldType {
            name: unsealed(name),
            type_params: params.names.iter().map(|p| (*p).to_owned()).collect(),
            ty: self.cx.t.wit(&made)?,
        };
        (matches!(*t.ty.opened(), Wit::Tagged(..)) || t.unused_param().is_none()).then_some(t)
    }
}

impl Check<'_> {
    fn two_types(&self, names: &[String; 2]) -> CompileError {
        let root = self.scoping.root_scope_id();
        let [(at, name), (_, other)] = {
            let mut found = names.each_ref().map(|n| {
                let symbol = self.scoping.find_binding(root, Ident::from(n.as_str()));
                let at = symbol.map_or(Span::default(), |s| self.scoping.symbol_span(s));
                (at, n)
            });
            found.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
            found
        };
        let msg = format!(
            "the host knows a type by its name, and this `{}` and the one in {} both reach it: give one of them another name",
            unsealed(name),
            file_mark(other)
        );
        CompileError {
            msg,
            col: at.start as usize + 1,
            rule: Some("one-host-name"),
            ..CompileError::default()
        }
    }
}

pub(crate) fn name_types(cx: Check<'_>, c: &Checked) -> Result<Vec<WorldType>, CompileError> {
    let mut n = Naming {
        cx,
        types: &c.types,
        seen: HashSet::new(),
        out: vec![],
        clash: None,
    };
    for h in &c.hosts {
        n.all(h.params.iter().chain([&h.ret]));
    }
    for e in &c.exports {
        let Some(f) = &c.funcs[e.func] else { continue };
        n.all(f.params.iter().map(|p| &f.locals[*p].ty));
        n.ty(&f.ret);
    }
    match n.clash {
        Some(e) => Err(e),
        None => Ok(n.out.into_iter().map(|(_, w)| w).collect()),
    }
}
