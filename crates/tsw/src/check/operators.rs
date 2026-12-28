use std::collections::HashSet;

use oxc_ast::ast::{
    ClassElement, IdentifierReference, ObjectPropertyKind, PropertyKey, TSIndexedAccessType,
    TSInterfaceDeclaration, TSLiteral, TSSignature, TSType, TSTypeAnnotation, TSTypeName,
    TSTypeOperator, TSTypeQuery, TSTypeQueryExprName,
};
use oxc_span::{GetSpan, Span};

use crate::fits::part;
use crate::known::{Known, Value};
use crate::types::{MAX_TYPE_DEPTH, Rigid, Ro, Ty};

use super::flow::{Fact, Path, Root};
use super::generic::GenCx;
use super::objects::{Body, bare, parts_of};
use super::objlit::key_name;
use super::{C, Check, Fail, Name, fail};

pub(crate) const KEYS_RULE: &str = "keys-of-a-type";
pub(crate) const FORM_RULE: &str = "known-type-form";
const DEPTH_RULE: &str = "type-depth";

#[derive(Clone, Copy)]
struct Written<'s> {
    name: &'s str,
    ty: Option<&'s TSTypeAnnotation<'s>>,
    optional: bool,
}

fn written<'s>(m: &'s TSSignature<'s>) -> Option<Written<'s>> {
    let (key, ty, optional) = match m {
        TSSignature::TSPropertySignature(p) => (&p.key, p.type_annotation.as_deref(), p.optional),
        TSSignature::TSMethodSignature(m) => (&m.key, None, false),
        _ => return None,
    };
    let PropertyKey::StaticIdentifier(key) = key else {
        return None;
    };
    let name = key.name.as_str();
    Some(Written { name, ty, optional })
}

fn member_written<'s>(m: &'s ClassElement<'s>) -> Option<Written<'s>> {
    let ClassElement::PropertyDefinition(p) = m else {
        return None;
    };
    let PropertyKey::StaticIdentifier(key) = &p.key else {
        return None;
    };
    Some(Written {
        name: key.name.as_str(),
        ty: p.type_annotation.as_deref(),
        optional: p.optional,
    })
}

fn members_written<'s>(body: Body<'s>) -> Vec<Written<'s>> {
    match body {
        Body::Literal(all) => all.iter().filter_map(written).collect(),
        Body::Iface(d) => d.body.body.iter().filter_map(written).collect(),
        Body::Class(c) => c.body.body.iter().filter_map(member_written).collect(),
    }
}

fn iface<'s>(body: Body<'s>) -> Option<&'s TSInterfaceDeclaration<'s>> {
    match body {
        Body::Iface(d) => Some(d),
        _ => None,
    }
}

fn root_of<'s>(t: &'s TSTypeName<'s>, names: &mut Vec<&'s str>) -> C<&'s IdentifierReference<'s>> {
    match t {
        TSTypeName::IdentifierReference(id) => Ok(id),
        TSTypeName::QualifiedName(q) => {
            let root = root_of(&q.left, names)?;
            names.push(q.right.name.as_str());
            Ok(root)
        }
        TSTypeName::ThisExpression(x) => fail(
            x.span,
            FORM_RULE,
            "`typeof` in a type is for a constant or a variable, and `this` is neither: write the name of the class",
        ),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn whole(&mut self, t: &Ty, span: Span) -> C<()> {
        self.fill_once(t)?;
        match t.there() {
            Ty::Struct(i, _) if self.filling.iter().any(|f| f.st == *i) => {
                still_read(&self.t.structs[*i].name, span)
            }
            Ty::Union(u, _) => {
                if let Some(parts) = self.unsettled.remove(u) {
                    for (t, at) in &parts.parts {
                        self.whole(t, *at)?;
                    }
                    self.settle_one(*u, parts)?;
                }
                match &self.t.unions[*u] {
                    def if def.variants.is_empty() => still_read(&def.name, span),
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn fill_once(&mut self, t: &Ty) -> C<()> {
        match t.there() {
            Ty::Struct(i, _) => match self.bodies.get(i).copied() {
                Some(body) => self.in_gen(GenCx::default(), |s| s.fill_struct(*i, body)),
                None => Ok(()),
            },
            Ty::Union(u, _) => match self.cases.remove(u) {
                Some((name, t)) => {
                    let all = parts_of(t).0;
                    self.in_gen(GenCx::default(), |s| s.fill_union(*u, name, &all, t.span()))
                }
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    pub(crate) fn whole_within(&mut self, t: &Ty, span: Span) -> C<()> {
        let mut seen = HashSet::new();
        let mut left = vec![t.clone()];
        while let Some(t) = left.pop() {
            match &t {
                Ty::Array(t, ..) | Ty::Null(t, _) => left.push((**t).clone()),
                Ty::Struct(..) | Ty::Union(..) if seen.insert(t.plain()) => {
                    self.whole(&t, span)?;
                    for i in self.t.members(&t) {
                        left.extend(self.t.fields(i).iter().map(|(_, t)| t.clone()));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn keyof(&mut self, o: &'s TSTypeOperator<'s>) -> C<Ty> {
        if let Some(names) = self.keys_shown(&o.type_annotation) {
            return Ok(Ty::Lits(self.t.lit_set(names)));
        }
        let t = self.resolve(&o.type_annotation)?;
        if let Ty::Param(_) = t {
            return Ok(self.t.rigid(Rigid::Keys(t), None));
        }
        if let Some(own) = self.t.record(&t) {
            return Ok(own.args[0].clone());
        }
        let names = self.keys_of(&t, "keyof", o.span)?;
        if names.is_empty() {
            return fail(
                o.span,
                KEYS_RULE,
                format!("{} has no fields, so `keyof` names nothing", self.name(&t)),
            );
        }
        Ok(Ty::Lits(self.t.lit_set(names)))
    }

    fn keys_shown(&self, t: &'s TSType<'s>) -> Option<Vec<String>> {
        let TSType::TSTypeQuery(q) = bare(t) else {
            return None;
        };
        let TSTypeQueryExprName::IdentifierReference(id) = &q.expr_name else {
            return None;
        };
        let n = id.name.as_str();
        if self.local_fact(id).is_some() || self.const_names.contains_key(n) {
            return None;
        }
        let d = self.const_decls.get(n)?;
        let init = d.init.as_ref().filter(|_| d.type_annotation.is_none())?;
        self.literal_with_functions(init)?
            .properties
            .iter()
            .map(|p| match p {
                ObjectPropertyKind::ObjectProperty(p) => key_name(&p.key).map(str::to_owned),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn keys_of(&mut self, t: &Ty, what: &str, span: Span) -> C<Vec<String>> {
        if let Ty::Struct(i, _) = t
            && let Some(at) = self.filling.iter().rposition(|f| f.st == *i)
        {
            return self.keys_written(at);
        }
        if !matches!(t, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..)) {
            return self.no_keys(t, what, span);
        }
        self.whole(t, span)?;
        let all = self.t.members(t);
        if !all.iter().all(|i| self.t.plain_struct(*i)) {
            return self.no_keys(t, what, span);
        }
        let names = self.t.fields(all[0]).iter().map(|(n, _)| n);
        let shared = |n: &&String| all.iter().all(|i| self.t.field_named(*i, n).is_some());
        Ok(names.filter(shared).cloned().collect())
    }

    fn no_keys<T>(&self, t: &Ty, what: &str, span: Span) -> C<T> {
        let name = self.name(t);
        let why = match t {
            Ty::Null(..) => format!("{name} may be `null`: write `NonNullable<...>` around it"),
            _ if self.t.class_of(t).is_some() => {
                format!("{name} is a class: write its fields as an object type")
            }
            _ => format!("{name} is not one"),
        };
        fail(
            span,
            FORM_RULE,
            format!("`{what}` is for object types, and {why}"),
        )
    }

    fn keys_written(&mut self, at: usize) -> C<Vec<String>> {
        let (body, gcx) = (self.filling[at].body, self.filling[at].gcx.clone());
        let mut names: Vec<String> = vec![];
        for i in self.parents_of(body, gcx)? {
            let from = self.t.fields(i).iter().map(|(n, _)| n);
            let new: Vec<String> = from.filter(|n| !names.contains(n)).cloned().collect();
            names.extend(new);
        }
        for m in members_written(body) {
            if !names.iter().any(|n| n == m.name) {
                names.push(m.name.to_owned());
            }
        }
        Ok(names)
    }

    fn parents_of(&mut self, body: Body<'s>, gcx: GenCx<'s>) -> C<Vec<usize>> {
        let Some(d) = iface(body) else {
            return Ok(vec![]);
        };
        self.in_gen(gcx, |s| d.extends.iter().map(|h| s.parent(h)).collect())
    }

    pub(crate) fn index_named(&mut self, x: &'s TSIndexedAccessType<'s>) -> C<Ty> {
        let on = self.resolve(&x.object_type)?;
        let index = bare(&x.index_type);
        if let TSType::TSLiteralType(l) = index
            && let TSLiteral::NumericLiteral(n) = &l.literal
            && self.t.record(&on).is_none()
        {
            return self.place_type(&on, n.value, x.span);
        }
        let key = self.resolve(index)?;
        let at = (index.span(), x.span);
        if matches!(on, Ty::Param(_)) || matches!(key, Ty::Param(_)) {
            return self.rigid_index(&on, &key, at);
        }
        self.type_at(&on, &key, at)
    }

    pub(crate) fn type_at(&mut self, on: &Ty, key: &Ty, (at, span): (Span, Span)) -> C<Ty> {
        match (key, self.t.record(on)) {
            (Ty::Num(_), _) => self.held_type(on, span),
            (key, Some(own)) if self.t.assignable(key, &own.args[0]) => Ok(own.args[1].clone()),
            (Ty::Lits(set), None) => {
                let mut all = vec![];
                for name in self.t.lits[*set].members.clone() {
                    all.push((self.member_type(on, &name, span)?, span));
                }
                self.one_type_of(all, span)
            }
            (key, _) => self.no_key(on, key, at),
        }
    }

    pub(crate) fn no_key<T>(&self, on: &Ty, key: &Ty, at: Span) -> C<T> {
        fail(
            at,
            KEYS_RULE,
            format!(
                "{} is not a key of {}: write a field, `T[\"name\"]`, or `T[number]` for what a list holds",
                self.name(key),
                self.name(on)
            ),
        )
    }

    fn place_type(&mut self, on: &Ty, i: f64, span: Span) -> C<Ty> {
        if self.t.tuple(on).is_some() {
            return self.member_type(on, &i.to_string(), span);
        }
        let spot = on.spots().and_then(|all| all.get(i as usize)).cloned();
        match spot {
            Some(spot) if i >= 0.0 && i.fract() == 0.0 => {
                Ok(self.known_type(&spot.ty, spot.known.as_ref()))
            }
            _ => self.no_place(on, span),
        }
    }

    fn no_place<T>(&self, on: &Ty, span: Span) -> C<T> {
        fail(
            span,
            KEYS_RULE,
            format!(
                "{} has no such place: `T[number]` is what a list holds, and `T[0]` is a place of a tuple",
                self.name(on)
            ),
        )
    }

    fn held_type(&mut self, on: &Ty, span: Span) -> C<Ty> {
        if let Ty::Array(..) = on {
            let el = Fact::element(on);
            return Ok(self.known_type(&el.ty, el.known.as_ref()));
        }
        let Some((st, _)) = self.t.tuple(on) else {
            return self.no_place(on, span);
        };
        let mut all = vec![];
        for i in 0..self.t.fields(st).len() {
            all.push((self.member_type(on, &i.to_string(), span)?, span));
        }
        self.one_type_of(all, span)
    }

    fn member_type(&mut self, on: &Ty, name: &str, span: Span) -> C<Ty> {
        if let Ty::Struct(i, ro) = on
            && let Some(at) = self.filling.iter().rposition(|f| f.st == *i)
            && let Some(t) = self.type_written(at, name, span)?
        {
            return Ok(part(&t, *ro));
        }
        let (Ty::Struct(_, ro) | Ty::Union(_, ro) | Ty::Cases(_, _, ro)) = *on else {
            return self.no_member(on, name, span);
        };
        self.whole(on, span)?;
        let mut all = vec![];
        for st in self.t.members(on) {
            let def = &self.t.structs[st];
            let hidden = def.own.is_some() || def.unread.contains(&name);
            let Some(i) = self.t.public_field(st, name).filter(|_| !hidden) else {
                return self.no_member(on, name, span);
            };
            let ty = part(&self.t.field(st, i).1, ro);
            if let Ty::Method(_) = ty {
                return method_type(name, span);
            }
            let known = self.t.field_known(st, i).cloned();
            all.push((self.known_type(&ty, known.as_ref()), span));
        }
        self.one_type_of(all, span)
    }

    fn no_member<T>(&self, on: &Ty, name: &str, span: Span) -> C<T> {
        let on = match on {
            Ty::Null(..) => format!("{}, which may be `null`,", self.name(on)),
            _ => self.name(on),
        };
        fail(span, KEYS_RULE, format!("{on} has no field `{name}`"))
    }

    fn type_written(&mut self, at: usize, name: &str, span: Span) -> C<Option<Ty>> {
        let (st, body) = (self.filling[at].st, self.filling[at].body);
        let gcx = self.filling[at].gcx.clone();
        let Some(m) = members_written(body).into_iter().find(|m| m.name == name) else {
            for i in self.parents_of(body, gcx)? {
                if self.t.field_named(i, name).is_some() {
                    let from = Ty::Struct(i, Ro::Mut);
                    return self.member_type(&from, name, span).map(Some);
                }
            }
            return self.no_member(&Ty::Struct(st, Ro::Mut), name, span);
        };
        let Some(ta) = m.ty else {
            return method_type(name, span);
        };
        let t = self.deeper(span, |s| s.in_gen(gcx, |s| s.resolve(&ta.type_annotation)))?;
        let t = if m.optional {
            self.left_out(t, name, span)?
        } else {
            t
        };
        Ok(Some(t))
    }

    fn deeper<T>(&mut self, span: Span, f: impl FnOnce(&mut Self) -> C<T>) -> C<T> {
        if self.alias_depth >= MAX_TYPE_DEPTH {
            return fail(
                span,
                DEPTH_RULE,
                "this type needs itself here: write out the type it stands for",
            );
        }
        self.alias_depth += 1;
        let r = f(self);
        self.alias_depth -= 1;
        r
    }

    pub(crate) fn type_query(&mut self, q: &'s TSTypeQuery<'s>) -> C<Ty> {
        if let Some(ta) = &q.type_arguments {
            return fail(ta.span, FORM_RULE, "`typeof` in a type takes a name alone");
        }
        let mut names = vec![];
        let id = match &q.expr_name {
            TSTypeQueryExprName::TSImportType(i) => {
                return fail(
                    i.span,
                    FORM_RULE,
                    "import the value at the top of the file, and write its name here",
                );
            }
            name => root_of(name.to_ts_type_name(), &mut names)?,
        };
        let f = self.named_fact(id)?;
        if matches!(f.ty, Ty::NullLit | Ty::Never | Ty::Void) {
            return fail(
                q.span,
                FORM_RULE,
                format!("`{}` holds no value here", id.name),
            );
        }
        let mut t = self.known_type(&f.ty, f.known.as_ref());
        for name in names {
            t = self.member_type(&t, name, q.span)?;
        }
        Ok(t)
    }

    fn named_fact(&mut self, id: &'s IdentifierReference<'s>) -> C<Fact> {
        let n = id.name.as_str();
        if let Some(f) = self.local_fact(id) {
            return f;
        }
        if let Some(d) = self.const_decls.get(n).copied()
            && !self.const_names.contains_key(n)
            && let Some(ta) = &d.type_annotation
        {
            let t = self.deeper(id.span, |s| {
                s.in_gen(GenCx::default(), |s| s.resolve(&ta.type_annotation))
            })?;
            return Ok(Fact::bare(t));
        }
        let Some(k) = self.const_named(n, id.span)? else {
            return self.no_type_of(n, id.span);
        };
        match &self.consts[k] {
            Some(def) => Ok(Fact {
                ty: def.ty.clone(),
                known: def.known.clone(),
            }),
            None => Err(Fail::Told),
        }
    }

    fn local_fact(&self, id: &'s IdentifierReference<'s>) -> Option<C<Fact>> {
        let sym = self.symbol(id)?;
        let mut frames = self.frames.iter().rev();
        let (fr, name) = frames.find_map(|fr| Some((fr, fr.names.get(&sym)?)))?;
        Some(match name {
            Name::Var(v) => {
                let root = Path {
                    root: Root::Local(v.id),
                    names: vec![],
                };
                Ok(fr.flow.get(&root).cloned().unwrap_or_else(|| Fact {
                    ty: v.told.clone().unwrap_or_else(|| fr.locals[v.id].ty.clone()),
                    known: v.known.clone(),
                }))
            }
            Name::Lam(_) | Name::Gen(_) => self.no_type_of(id.name.as_str(), id.span),
            Name::Bad => Err(Fail::Told),
        })
    }

    fn no_type_of<T>(&self, n: &str, span: Span) -> C<T> {
        let known = self.taken(n) || self.gtypes.contains_key(n);
        let (rule, why) = if known {
            (
                FORM_RULE,
                format!(
                    "`typeof` in a type is for a constant or a variable, and `{n}` is neither: write its type out"
                ),
            )
        } else {
            ("known-name", format!("unknown name `{n}`"))
        };
        fail(span, rule, why)
    }

    pub(crate) fn known_type(&mut self, ty: &Ty, known: Option<&Known>) -> Ty {
        let vals = known.map_or(&[][..], |k| &k.vals[..]);
        let made = match vals {
            [Value::Bool(b)] if *ty.there() == Ty::Bool => Ty::Is(*b),
            [Value::Str(_), ..] if *ty.there() == Ty::Str => {
                let text = |v: &Value| match v {
                    Value::Str(s) => Some(s.to_string()),
                    _ => None,
                };
                Ty::Lits(self.t.lit_set(vals.iter().filter_map(text).collect()))
            }
            _ if known.is_some_and(Known::has_form) => ty.clone().held_to(known),
            [Value::Num(_), ..] => match ty.there().num() {
                Some(n) => Ty::nums(n, vals),
                None => return ty.clone(),
            },
            _ => return ty.clone(),
        };
        made.or(ty.nil())
    }
}

fn still_read<T>(name: &str, span: Span) -> C<T> {
    fail(
        span,
        DEPTH_RULE,
        format!(
            "the fields of `{name}` are needed here before they are all known: write out the type this stands for"
        ),
    )
}

fn method_type<T>(name: &str, span: Span) -> C<T> {
    fail(
        span,
        FORM_RULE,
        format!(
            "`{name}` is a method, which is called and is no value: write its function type out"
        ),
    )
}
