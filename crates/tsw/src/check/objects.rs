use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use oxc_ast::ast::{
    TSInterfaceDeclaration, TSInterfaceHeritage, TSSignature, TSType, TSTypeName, TSTypeReference,
    TSUnionType,
};
use oxc_span::{GetSpan, Span};

use crate::known::Known;
use crate::types::{Ro, StructDef, Ty, UnionDef};

use super::generic::GenKind;
use super::resolve::{Alias, Fields};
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
}

pub(crate) struct Unsettled {
    parts: Vec<(Ty, Span)>,
    span: Span,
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
            TSType::TSTypeLiteral(_) => true,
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
            Ty::Struct(i, r) => *r == Ro::Mut && self.t.structs[*i].cls.is_none(),
            Ty::Union(_, r) => *r == Ro::Mut,
            _ => false,
        }
    }

    pub(crate) fn object_type(&mut self, name: &str, t: &'s TSType<'s>) -> Option<Ty> {
        let (all, null) = parts_of(t);
        let ty = match &all[..] {
            [TSType::TSTypeLiteral(_)] => Ty::Struct(self.new_struct(name, None), Ro::Mut),
            [_, _, ..] if self.all_objects(&all) => Ty::Union(self.new_union(name), Ro::Mut),
            _ => return None,
        };
        Some(if null { ty.or_null() } else { ty })
    }

    pub(crate) fn fill_object(&mut self, name: &str, ty: &Ty, t: &'s TSType<'s>) -> C<()> {
        let ty = match ty {
            Ty::Null(t) => &**t,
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
            name: name.to_owned(),
            fields: vec![],
            cls,
            ro: vec![],
            known: vec![],
        }));
        self.t.structs.len() - 1
    }

    pub(crate) fn new_union(&mut self, name: &str) -> usize {
        self.t.unions.push(Rc::new(UnionDef {
            name: name.to_owned(),
            tag: String::new(),
            variants: vec![],
        }));
        self.t.unions.len() - 1
    }

    pub(crate) fn fill_struct(&mut self, i: usize, body: Body<'s>) -> C<()> {
        self.bodies.remove(&i);
        let (fields, ro) = match body {
            Body::Literal(members) => self.fields(members)?,
            Body::Iface(d) => {
                let own = self.fields(&d.body.body)?;
                self.extending.push(i);
                let r = self.with_parents(d, own);
                self.extending.pop();
                r?
            }
        };
        let st = Rc::make_mut(&mut self.t.structs[i]);
        st.fields = fields;
        st.ro = ro;
        Ok(())
    }

    fn with_parents(&mut self, d: &'s TSInterfaceDeclaration<'s>, own: Fields) -> C<Fields> {
        let (mut fields, mut ro) = (vec![], vec![]);
        for h in &d.extends {
            let from = self.parent(h)?;
            let def = Rc::clone(&self.t.structs[from]);
            for ((name, t), r) in def.fields.iter().zip(&def.ro) {
                let known = fields.iter().find(|(n, _): &&(String, Ty)| n == name);
                match known {
                    Some((_, k)) if k == t => {}
                    Some(_) => {
                        return fail(
                            h.span,
                            "one-definition",
                            format!("two of the extended types have `{name}`, with other types"),
                        );
                    }
                    None => {
                        fields.push((name.clone(), t.clone()));
                        ro.push(*r);
                    }
                }
            }
        }
        for ((name, t), r) in own.0.into_iter().zip(own.1) {
            let Some(p) = fields.iter().position(|(n, _)| *n == name) else {
                fields.push((name, t));
                ro.push(r);
                continue;
            };
            if !self.t.same(&t, &fields[p].1) && !(r && self.t.stored_alike(&t, &fields[p].1)) {
                return fail(
                    d.span,
                    "type-mismatch",
                    format!(
                        "`{name}` is {} here and {} in the type it extends: a field keeps its type",
                        self.name(&t),
                        self.name(&fields[p].1)
                    ),
                );
            }
            fields[p].1 = t;
            ro[p] = r;
        }
        Ok((fields, ro))
    }

    fn parent(&mut self, h: &'s TSInterfaceHeritage<'s>) -> C<usize> {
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
        if self.t.structs[i].cls.is_some() {
            return self.not_a_parent(&t, h.span);
        }
        if let Some(body) = self.bodies.get(&i).copied() {
            self.fill_struct(i, body)?;
        }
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
        let (fields, ro) = self.fields(members)?;
        Ok(Ty::Struct(self.inline_struct(fields, ro, vec![]), Ro::Mut))
    }

    pub(crate) fn inline_struct(
        &mut self,
        fields: Vec<(String, Ty)>,
        ro: Vec<bool>,
        mut known: Vec<Option<Known>>,
    ) -> usize {
        if known.iter().all(Option::is_none) {
            known.clear();
        }
        let shown = self.shown_fields(&fields, &ro, &known);
        for name in names_from(&shown) {
            let Some(i) = self.inline_structs.get(&name) else {
                let i = self.new_struct(&name, None);
                let st = Rc::make_mut(&mut self.t.structs[i]);
                st.fields = fields;
                st.ro = ro;
                st.known = known;
                self.inline_structs.add(name, i);
                return i;
            };
            let st = &self.t.structs[i];
            if st.fields == fields && st.ro == ro && st.known == known {
                return i;
            }
        }
        unreachable!("one of the names is free")
    }

    fn shown_fields(
        &self,
        fields: &[(String, Ty)],
        ro: &[bool],
        known: &[Option<Known>],
    ) -> String {
        if fields.is_empty() {
            return "{}".to_owned();
        }
        let mut out = String::from("{ ");
        for (k, ((n, t), r)) in fields.iter().zip(ro).enumerate() {
            if k > 0 {
                out.push_str("; ");
            }
            if out.len() > LONG_NAME {
                out.push_str("...");
                break;
            }
            if *r {
                out.push_str("readonly ");
            }
            let ty = match known.get(k) {
                Some(Some(k)) => k.shown(" | "),
                _ => self.name(t),
            };
            let ty = if ty.len() > LONG_NAME { "..." } else { &ty };
            let _ = write!(out, "{n}: {ty}");
        }
        out.push_str(" }");
        out
    }

    pub(crate) fn inline_union(&mut self, all: &[&'s TSType<'s>], span: Span) -> C<Ty> {
        let mut parts = vec![];
        for m in all {
            parts.push((self.resolve(m)?, m.span()));
        }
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

    fn fill_union(&mut self, u: usize, name: &str, all: &[&'s TSType<'s>], span: Span) -> C<()> {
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

    fn settle_one(&mut self, union: usize, u: Unsettled) -> C<()> {
        let mut all: Vec<(usize, Span)> = vec![];
        for (t, span) in &u.parts {
            if let Ty::Union(w, _) = t {
                if let Some(first) = self.unsettled.remove(w) {
                    self.settle_one(*w, first)?;
                }
                if self.t.unions[*w].variants.is_empty() {
                    return fail(
                        *span,
                        "type-depth",
                        format!("`{}` is one of its own members", self.t.unions[*w].name),
                    );
                }
            }
            for i in self.t.members(t) {
                if !all.iter().any(|(j, _)| *j == i) {
                    all.push((i, *span));
                }
            }
        }
        let tag = self.tag_of(&all, u.span)?;
        for &(i, _) in &all {
            if self.variants.remove(&i) {
                let p = self.t.field_named(i, &tag).expect("each case has the tag");
                let kind = self.t.only_value(&self.t.fields(i)[p].1);
                let kind = kind.expect("a tag is one literal").shown();
                let name = format!("{} ({tag} {kind})", self.t.unions[union].name);
                Rc::make_mut(&mut self.t.structs[i]).name = name;
            }
        }
        Rc::make_mut(&mut self.t.unions[union]).tag = tag;
        let all = all.into_iter().map(|(i, _)| i).collect();
        self.t.union_holds(union, all);
        Ok(())
    }

    fn tag_of(&self, all: &[(usize, Span)], span: Span) -> C<String> {
        let (first, rest) = all.split_first().expect("a union has members");
        let value = |i: usize, n: &str| {
            let p = self.t.field_named(i, n)?;
            self.t.only_value(&self.t.fields(i)[p].1)
        };
        let mut twice = None;
        for (n, _) in self.t.fields(first.0) {
            let Some(one) = value(first.0, n) else {
                continue;
            };
            let mut seen = vec![one];
            let mut whole = true;
            for (i, at) in rest {
                match value(*i, n) {
                    Some(k) if seen.contains(&k) => {
                        twice = twice.or(Some((*at, n, k)));
                        whole = false;
                    }
                    Some(k) => seen.push(k),
                    None => whole = false,
                }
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
            "the members of a union share one field that tells them apart, each with a literal of its own: `{ kind: \"a\"; ... } | { kind: \"b\"; ... }` or `{ ok: true; ... } | { ok: false; ... }`",
        )
    }
}
