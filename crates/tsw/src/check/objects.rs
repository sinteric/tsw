use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use oxc_ast::ast::{
    Class, TSInterfaceDeclaration, TSInterfaceHeritage, TSSignature, TSType, TSTypeName,
    TSTypeReference, TSUnionType,
};
use oxc_span::{GetSpan, Span};

use crate::known::Value;
use crate::types::{Fields, Ro, Shape, StructDef, Ty, UnionDef};

use super::generic::{GenCx, GenKind};
use super::records::sole_index;
use super::resolve::Alias;
use super::{C, Check, fail};

pub(crate) const TAG_RULE: &str = "tag-in-unions";
const MAX_NAMES: usize = 64;
const LONG_NAME: usize = 200;

#[derive(Default)]
pub(crate) struct Names {
    at: HashMap<String, usize>,
    log: Vec<String>,
}

impl Names {
    fn get(&self, name: &str) -> Option<usize> {
        self.at.get(name).copied()
    }

    fn add(&mut self, name: String, i: usize) {
        self.log.push(name.clone());
        self.at.insert(name, i);
    }

    pub(crate) fn len(&self) -> usize {
        self.log.len()
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        for name in self.log.drain(len..) {
            self.at.remove(&name);
        }
    }
}

fn names_from(shown: &str) -> impl Iterator<Item = String> {
    (1usize..).map(move |k| match k {
        1 => shown.to_owned(),
        k => format!("{shown} ({k})"),
    })
}

#[derive(Clone, Copy)]
pub(crate) enum Body<'s> {
    Literal(&'s [TSSignature<'s>]),
    Iface(&'s TSInterfaceDeclaration<'s>),
    Class(&'s Class<'s>),
}

pub(crate) struct Filling<'s> {
    pub(crate) st: usize,
    pub(crate) body: Body<'s>,
    pub(crate) gcx: GenCx<'s>,
}

pub(crate) struct Unsettled {
    pub(crate) parts: Vec<(Ty, Span)>,
    pub(crate) span: Span,
}

fn is_null(t: &TSType<'_>) -> bool {
    matches!(t, TSType::TSNullKeyword(_))
}

pub(crate) fn bare<'s>(t: &'s TSType<'s>) -> &'s TSType<'s> {
    match t {
        TSType::TSParenthesizedType(p) => bare(&p.type_annotation),
        t => t,
    }
}

fn union_parts<'s>(u: &'s TSUnionType<'s>, out: &mut Vec<&'s TSType<'s>>) {
    for m in &u.types {
        match bare(m) {
            TSType::TSUnionType(u) => union_parts(u, out),
            m => out.push(m),
        }
    }
}

pub(crate) fn parts_of<'s>(t: &'s TSType<'s>) -> (Vec<&'s TSType<'s>>, bool) {
    let mut all = vec![];
    match bare(t) {
        TSType::TSUnionType(u) => union_parts(u, &mut all),
        t => all.push(t),
    }
    let count = all.len();
    all.retain(|m| !is_null(m));
    let null = all.len() < count;
    (all, null)
}

fn ref_name<'s>(r: &TSTypeReference<'s>) -> Option<&'s str> {
    match &r.type_name {
        TSTypeName::IdentifierReference(id) => Some(id.name.as_str()),
        _ => None,
    }
}

impl<'s> Check<'s> {
    fn is_object(&self, t: &'s TSType<'s>, deep: usize) -> bool {
        match bare(t) {
            TSType::TSTypeLiteral(l) => sole_index(&l.members).is_none(),
            TSType::TSUnionType(_) => {
                let (all, null) = parts_of(t);
                !null && all.iter().all(|m| self.is_object(m, deep))
            }
            TSType::TSTypeReference(r) if deep < MAX_NAMES => {
                let Some(n) = ref_name(r) else {
                    return false;
                };
                if let Some(t) = self.gcx.get(n) {
                    return self.plain_object(t);
                }
                match self.aliases.get(n) {
                    Some(Alias::Made(t)) => return self.plain_object(t),
                    Some(Alias::Plain(t)) => return self.is_object(t, deep + 1),
                    None => {}
                }
                match self.gtypes.get(n).map(|g| g.kind) {
                    Some(GenKind::Iface(_)) => true,
                    Some(GenKind::Alias(t)) => self.is_object(t, deep + 1),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    pub(crate) fn all_objects(&self, all: &[&'s TSType<'s>]) -> bool {
        all.iter().all(|m| self.is_object(m, 0))
    }

    fn plain_object(&self, t: &Ty) -> bool {
        match t {
            Ty::Struct(i, r) => *r == Ro::Mut && self.t.plain_struct(*i),
            Ty::Union(_, r) => *r == Ro::Mut,
            _ => false,
        }
    }

    pub(crate) fn object_type(&mut self, name: &str, t: &'s TSType<'s>) -> Option<Ty> {
        let (all, null) = parts_of(t);
        let ty = match &all[..] {
            [TSType::TSTypeLiteral(l)] if sole_index(&l.members).is_none() => {
                Ty::Struct(self.new_struct(name, None), Ro::Mut)
            }
            [_, _, ..] if self.all_objects(&all) => Ty::Union(self.new_union(name), Ro::Mut),
            _ => return None,
        };
        Some(if null { ty.or_null() } else { ty })
    }

    pub(crate) fn fill_object(&mut self, name: &str, ty: &Ty, t: &'s TSType<'s>) -> C<()> {
        let ty = match ty {
            Ty::Null(t, _) => &**t,
            t => t,
        };
        let (all, _) = parts_of(t);
        match (ty, &all[..]) {
            (Ty::Struct(i, _), [TSType::TSTypeLiteral(l)]) => {
                self.fill_struct(*i, Body::Literal(&l.members))
            }
            (Ty::Union(u, _), all) => self.fill_union(*u, name, all, t.span()),
            _ => unreachable!("object_type made the type"),
        }
    }

    pub(crate) fn new_struct(&mut self, name: &str, cls: Option<usize>) -> usize {
        self.t.structs.push(Rc::new(StructDef {
            cls,
            ..StructDef::of(name.to_owned(), vec![])
        }));
        self.t.structs.len() - 1
    }

    pub(crate) fn new_union(&mut self, name: &str) -> usize {
        self.t.unions.push(Rc::new(UnionDef {
            name: name.to_owned(),
            tag: String::new(),
            told: vec![],
            in_place: false,
            variants: vec![],
        }));
        self.t.unions.len() - 1
    }

    pub(crate) fn fill_struct(&mut self, i: usize, body: Body<'s>) -> C<()> {
        self.bodies.remove(&i);
        let gcx = self.gcx.clone();
        self.filling.push(Filling { st: i, body, gcx });
        let r = self.fill_body(i, body);
        self.filling.pop();
        r
    }

    fn fill_body(&mut self, i: usize, body: Body<'s>) -> C<()> {
        let fields = match body {
            Body::Literal(members) => self.fields(members)?,
            Body::Iface(d) => {
                let own = self.fields(&d.body.body)?;
                self.extending.push(i);
                let r = self.with_parents(d, own);
                self.extending.pop();
                r?
            }
            Body::Class(c) => {
                let class = self.t.structs[i].cls.expect("a class has its struct");
                return self.class_fields(class, c);
            }
        };
        Rc::make_mut(&mut self.t.structs[i]).fill(fields);
        Ok(())
    }

    fn with_parents(&mut self, d: &'s TSInterfaceDeclaration<'s>, own: Fields) -> C<Fields> {
        let mut out = Fields::default();
        for h in &d.extends {
            let from = self.parent(h)?;
            let def = Rc::clone(&self.t.structs[from]);
            for (i, (name, t)) in def.fields.iter().enumerate() {
                match out.find(name) {
                    Some(k) if out.all[k].1 == *t => {}
                    Some(_) => {
                        return fail(
                            h.span,
                            "one-definition",
                            format!("two of the extended types have `{name}`, with other types"),
                        );
                    }
                    None => out.push(name.clone(), t.clone(), def.ro[i], def.opt[i]),
                }
            }
        }
        for (i, (name, t)) in own.all.into_iter().enumerate() {
            let (r, opt) = (own.ro[i], own.opt[i]);
            let Some(p) = out.find(&name) else {
                out.push(name, t, r, opt);
                continue;
            };
            let was = &out.all[p].1;
            if !self.t.same(&t, was) && !(r && self.t.stored_alike(&t, was)) {
                return fail(
                    d.span,
                    "type-mismatch",
                    format!(
                        "`{name}` is {} here and {} in the type it extends: a field keeps its type",
                        self.name(&t),
                        self.name(was)
                    ),
                );
            }
            out.all[p].1 = t;
            out.ro[p] = r;
            out.opt[p] = opt;
        }
        Ok(out)
    }

    pub(crate) fn parent(&mut self, h: &'s TSInterfaceHeritage<'s>) -> C<usize> {
        let TSTypeName::IdentifierReference(id) = &h.type_name else {
            return fail(
                h.span,
                "known-type-form",
                "an interface extends a type name",
            );
        };
        let t = self.named_type(id.name.as_str(), h.type_arguments.as_deref(), h.span)?;
        let Ty::Struct(i, Ro::Mut) = t else {
            return self.not_a_parent(&t, h.span);
        };
        if !self.t.plain_struct(i) {
            return self.not_a_parent(&t, h.span);
        }
        self.whole(&t, h.span)?;
        if self.extending.contains(&i) {
            return fail(
                h.span,
                "type-depth",
                format!("`{}` extends itself", self.t.structs[i].name),
            );
        }
        Ok(i)
    }

    fn not_a_parent<T>(&self, t: &Ty, span: Span) -> C<T> {
        fail(
            span,
            "known-type-form",
            format!(
                "an interface extends an object type, and {} is not one",
                self.name(t)
            ),
        )
    }

    pub(crate) fn literal_type(&mut self, members: &'s [TSSignature<'s>]) -> C<Ty> {
        let fields = self.fields(members)?;
        Ok(Ty::Struct(self.inline_struct(fields), Ro::Mut))
    }

    pub(crate) fn inline_struct(&mut self, mut f: Fields) -> usize {
        if f.known.iter().all(Option::is_none) {
            f.known.clear();
        }
        let shown = match f.shape {
            Shape::Object => self.shown_fields(&f),
            Shape::Tuple => self.shown_tuple(&f),
        };
        for name in names_from(&shown) {
            let Some(i) = self.inline_structs.get(&name) else {
                let i = self.new_struct(&name, None);
                Rc::make_mut(&mut self.t.structs[i]).fill(f);
                self.inline_structs.add(name, i);
                return i;
            };
            if self.t.structs[i].is(&f) {
                return i;
            }
        }
        unreachable!("one of the names is free")
    }

    fn shown_tuple(&self, f: &Fields) -> String {
        let all = f
            .all
            .iter()
            .enumerate()
            .map(|(k, (_, t))| match f.known.get(k) {
                Some(Some(k)) => k.shown(" | "),
                _ => self.name(t),
            });
        let kept = if f.ro.contains(&true) {
            "readonly "
        } else {
            ""
        };
        format!("{kept}[{}]", all.collect::<Vec<_>>().join(", "))
    }

    fn shown_fields(&self, f: &Fields) -> String {
        if f.all.is_empty() {
            return "{}".to_owned();
        }
        let mut out = String::from("{ ");
        for (k, (n, t)) in f.all.iter().enumerate() {
            if k > 0 {
                out.push_str("; ");
            }
            if out.len() > LONG_NAME {
                out.push_str("...");
                break;
            }
            if f.ro[k] {
                out.push_str("readonly ");
            }
            let mark = if f.opt[k] { "?" } else { "" };
            let ty = match f.known.get(k) {
                Some(Some(k)) => k.shown(" | "),
                _ if f.opt[k] => self.name(t.there()),
                _ => self.name(t),
            };
            let ty = if ty.len() > LONG_NAME { "..." } else { &ty };
            let colon = if matches!(t, Ty::Method(_)) { "" } else { ": " };
            let _ = write!(out, "{n}{mark}{colon}{ty}");
        }
        out.push_str(" }");
        out
    }

    pub(crate) fn inline_union(&mut self, all: &[&'s TSType<'s>], span: Span) -> C<Ty> {
        let mut parts = vec![];
        for m in all {
            parts.push((self.resolve(m)?, m.span()));
        }
        self.union_of(parts, span)
    }

    pub(crate) fn union_of(&mut self, parts: Vec<(Ty, Span)>, span: Span) -> C<Ty> {
        let shown: Vec<String> = parts.iter().map(|(t, _)| self.name(t)).collect();
        let types: Vec<Ty> = parts.iter().map(|(t, _)| t.clone()).collect();
        for name in names_from(&shown.join(" | ")) {
            match self.inline_unions.get(&name) {
                Some(k) if self.union_parts[k].1 == types => {
                    return Ok(Ty::Union(self.union_parts[k].0, Ro::Mut));
                }
                Some(_) => {}
                None => {
                    let union = self.new_union(&name);
                    Rc::make_mut(&mut self.t.unions[union]).in_place = true;
                    self.inline_unions.add(name, self.union_parts.len());
                    self.union_parts.push((union, types));
                    self.unsettled.insert(union, Unsettled { parts, span });
                    self.settle_now()?;
                    return Ok(Ty::Union(union, Ro::Mut));
                }
            }
        }
        unreachable!("one of the names is free")
    }

    pub(crate) fn fill_union(
        &mut self,
        u: usize,
        name: &str,
        all: &[&'s TSType<'s>],
        span: Span,
    ) -> C<()> {
        let mut parts = vec![];
        for m in all {
            let ty = match m {
                TSType::TSTypeLiteral(l) => {
                    let i = self.new_struct(name, None);
                    self.fill_struct(i, Body::Literal(&l.members))?;
                    self.variants.insert(i);
                    Ty::Struct(i, Ro::Mut)
                }
                m => self.resolve(m)?,
            };
            parts.push((ty, m.span()));
        }
        self.unsettled.insert(u, Unsettled { parts, span });
        self.settle_now()
    }

    fn settle_now(&mut self) -> C<()> {
        if self.filled {
            self.settle()?;
        }
        Ok(())
    }

    pub(crate) fn settle(&mut self) -> C<()> {
        while let Some((u, parts)) = self.unsettled.pop_first() {
            self.settle_one(u, parts)?;
        }
        Ok(())
    }

    pub(crate) fn settle_one(&mut self, union: usize, u: Unsettled) -> C<()> {
        let mut all: Vec<(usize, Span)> = vec![];
        for (t, span) in &u.parts {
            if let Ty::Union(w, _) = t {
                if let Some(first) = self.unsettled.remove(w) {
                    self.settle_one(*w, first)?;
                }
                self.has_members(*w, *span)?;
            }
            for i in self.t.members(t) {
                if !all.iter().any(|(j, _)| *j == i) {
                    all.push((i, *span));
                }
            }
        }
        let all = self.split_apart(all);
        let made: Vec<usize> = all.iter().map(|(i, _)| *i).collect();
        let mut told = None;
        let tag = match self.tag_of(&all, u.span) {
            Err(_) if self.t.told_by_make(&made) => String::new(),
            Err(e) => {
                told = Some(self.t.telling(&made).ok_or(e)?);
                String::new()
            }
            Ok(tag) => tag,
        };
        for &(i, _) in &all {
            let own = self.variants.remove(&i);
            if own && told.is_some() {
                let name = self.shown_fields(&self.t.structs[i].fields_there());
                Rc::make_mut(&mut self.t.structs[i]).name = name;
            } else if own && !tag.is_empty() {
                let p = self.t.field_named(i, &tag).expect("each case has the tag");
                let kind = self.t.only_value(&self.t.field(i, p).1);
                let kind = kind.expect("a tag is one literal").shown();
                let name = format!("{} ({tag} {kind})", self.t.unions[union].name);
                Rc::make_mut(&mut self.t.structs[i]).name = name;
            }
        }
        let def = Rc::make_mut(&mut self.t.unions[union]);
        def.tag = tag;
        def.told = told.unwrap_or_default();
        let all = all.into_iter().map(|(i, _)| i).collect();
        self.t.union_holds(union, all);
        Ok(())
    }

    pub(crate) fn has_members(&self, union: usize, span: Span) -> C<()> {
        let def = &self.t.unions[union];
        if !def.variants.is_empty() {
            return Ok(());
        }
        fail(
            span,
            "type-depth",
            format!("`{}` is one of its own members", def.name),
        )
    }

    fn tag_of(&self, all: &[(usize, Span)], span: Span) -> C<String> {
        let (first, rest) = all.split_first().expect("a union has members");
        let values = |i: usize, n: &str| match self.t.type_of_field(i, n) {
            Some(Ty::Lits(set)) => {
                let names = self.t.lits[*set].members.iter();
                names.map(|m| Value::Str(m.as_str().into())).collect()
            }
            Some(t) => self.t.only_value(t).into_iter().collect(),
            None => vec![],
        };
        let mut twice = None;
        for (n, _) in self.t.fields(first.0) {
            let mut seen = values(first.0, n);
            let mut whole = seen.len() == 1;
            for (i, at) in rest {
                let own = values(*i, n);
                whole &= own.len() == 1;
                if let Some(k) = own.iter().find(|k| seen.contains(k)) {
                    twice = twice.or_else(|| Some((*at, n, k.clone())));
                    whole = false;
                }
                seen.extend(own);
            }
            if whole {
                return Ok(n.clone());
            }
        }
        if let Some((at, n, k)) = twice {
            return fail(
                at,
                TAG_RULE,
                format!(
                    "two members of this union have `{n}: {}`: each needs its own",
                    k.shown()
                ),
            );
        }
        fail(
            span,
            TAG_RULE,
            "the members of a union share one field that tells them apart, each with a literal of its own: `{ kind: \"a\"; ... } | { kind: \"b\"; ... }` or `{ ok: true; ... } | { ok: false; ... }`, or each has a field that the others lack, and none of these may be left out",
        )
    }
}
