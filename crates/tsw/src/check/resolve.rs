use oxc_ast::ast::{
    PropertyKey, TSFunctionType, TSLiteral, TSLiteralType, TSSignature, TSType, TSTypeName,
    TSTypeOperatorOperator, TSTypeReference, TSUnionType,
};
use oxc_span::{GetSpan, Span};

use crate::types::{FnSig, MAX_TYPE_DEPTH, Num, Ro, Ty};

use super::{C, Check, fail};

pub(crate) const LONE: &str = "this string has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character";

const FN_FORM: &str = "a function type is `(a: T, b: U) => R`";

#[derive(Clone, Copy)]
pub(crate) enum Alias<'s> {
    Struct(usize),
    Union(usize),
    Res(usize),
    Plain(&'s TSType<'s>),
}

pub(crate) type Fields = (Vec<(String, Ty)>, Vec<bool>);

fn str_lit<'b, 'a>(t: &'b TSType<'a>) -> Option<&'b TSLiteralType<'a>> {
    match t {
        TSType::TSLiteralType(l) if matches!(l.literal, TSLiteral::StringLiteral(_)) => Some(l),
        _ => None,
    }
}

pub(crate) fn is_lit_union(t: &TSType<'_>) -> bool {
    match t {
        TSType::TSUnionType(u) => u.types.iter().all(|m| str_lit(m).is_some()),
        t => str_lit(t).is_some(),
    }
}

pub(crate) fn is_object_union(u: &TSUnionType<'_>) -> bool {
    u.types
        .iter()
        .all(|m| matches!(m, TSType::TSTypeLiteral(_)))
}

pub(crate) fn too_deep_msg() -> String {
    format!(
        "arrays nest more than {MAX_TYPE_DEPTH} levels deep here: keep the inner levels in a class with a field"
    )
}

fn no_undefined<T>(span: Span) -> C<T> {
    fail(
        span,
        "no-undefined",
        "`undefined` does not exist here: use `T | null`",
    )
}

impl<'s> Check<'s> {
    fn resolve_lits(&mut self, u: &TSUnionType<'_>) -> C<Option<Ty>> {
        let mut has_null = false;
        let mut other = false;
        let mut members: Vec<String> = vec![];
        for m in &u.types {
            match (m, str_lit(m)) {
                (TSType::TSNullKeyword(_), _) => has_null = true,
                (_, Some(l)) => {
                    let TSLiteral::StringLiteral(s) = &l.literal else {
                        unreachable!("str_lit holds string literals");
                    };
                    let Some(v) = s.value.as_str() else {
                        return fail(s.span, "whole-characters", LONE);
                    };
                    if !members.iter().any(|x| x == v) {
                        members.push(v.to_owned());
                    }
                }
                _ => other = true,
            }
        }
        if members.is_empty() {
            return Ok(None);
        }
        if other {
            return fail(
                u.span,
                "literals-only-union",
                "a union of string literals takes only string literals; other unions are `T | null` or tagged by `kind`",
            );
        }
        let t = Ty::Lits(self.t.lit_set(members));
        Ok(Some(if has_null { t.or_null() } else { t }))
    }

    fn single_lit(&mut self, l: &TSLiteralType<'_>) -> C<Ty> {
        let TSLiteral::StringLiteral(s) = &l.literal else {
            return fail(l.span, "known-type-form", "this type form is not supported");
        };
        let Some(v) = s.value.as_str() else {
            return fail(s.span, "whole-characters", LONE);
        };
        Ok(Ty::Lits(self.t.lit_set(vec![v.to_owned()])))
    }

    fn resolve_union(&mut self, u: &'s TSUnionType<'s>) -> C<Ty> {
        if let Some(t) = self.resolve_lits(u)? {
            return Ok(t);
        }
        let mut has_null = false;
        let mut rest = vec![];
        for m in &u.types {
            match m {
                TSType::TSNullKeyword(_) => has_null = true,
                TSType::TSUndefinedKeyword(k) => return no_undefined(k.span),
                _ => rest.push(m),
            }
        }
        if has_null && rest.len() == 1 {
            let inner = self.resolve(rest[0])?;
            if matches!(inner, Ty::Null(_)) && self.is_param(rest[0]) {
                return Ok(inner);
            }
            if matches!(inner, Ty::Null(_)) {
                return fail(u.span, "null-with-a-type", "`T | null | null`");
            }
            if matches!(inner, Ty::Void) {
                return fail(
                    u.span,
                    "null-with-a-type",
                    "`void` holds no value, so `void | null` is not a type",
                );
            }
            Ok(Ty::Null(Box::new(inner)))
        } else if rest.iter().all(|m| matches!(m, TSType::TSTypeLiteral(_))) {
            fail(
                u.span,
                "named-object-types",
                "a union of object types must be named with `type X = ...`",
            )
        } else {
            fail(
                u.span,
                "no-unions-across",
                "a union of types is tagged by `kind`: `{ kind: \"a\"; a: A } | { kind: \"b\"; b: B }`; other unions are only `T | null`",
            )
        }
    }

    fn resolve_ref(&mut self, r: &'s TSTypeReference<'s>) -> C<Ty> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return fail(
                r.span,
                "known-type-form",
                "qualified type names are not supported",
            );
        };
        let n = id.name.as_str();
        if r.type_arguments.is_some() && n == "Promise" {
            return fail(
                r.span,
                "no-promise-parameter",
                "`Promise<T>` is only allowed as the return type of an async function: await the call where you need the value",
            );
        }
        if let Some(ta) = &r.type_arguments
            && matches!(n, "Readonly" | "ReadonlyArray")
        {
            return self.readonly_ref(n, &ta.params, r.span);
        }
        if let Some(t) = self.generic_ref(n, r.type_arguments.as_deref(), r.span)? {
            return Ok(t);
        }
        let Some(a) = self.aliases.get(n).copied() else {
            return match n {
                "decimal" => Ok(Ty::Dec),
                "Places" => Ok(Ty::Places),
                _ => match Num::of(n) {
                    Some(k) => Ok(Ty::Num(k)),
                    None => fail(r.span, "known-name", format!("unknown type `{n}`")),
                },
            };
        };
        match a {
            Alias::Struct(i) => Ok(Ty::Struct(i, Ro::Mut)),
            Alias::Union(i) => Ok(Ty::Union(i, Ro::Mut)),
            Alias::Res(i) => Ok(Ty::Res(i)),
            Alias::Plain(t) => {
                if self.alias_depth >= MAX_TYPE_DEPTH {
                    return fail(
                        r.span,
                        "type-depth",
                        format!(
                            "type `{n}` names itself, or names other types more than {MAX_TYPE_DEPTH} levels deep: write out the type it stands for"
                        ),
                    );
                }
                self.alias_depth += 1;
                let got = self.resolve(t);
                self.alias_depth -= 1;
                let got = got?;
                if is_lit_union(t) {
                    self.t.name_lits(&got, n);
                }
                Ok(got)
            }
        }
    }

    pub(crate) fn resolve(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        Ok(match t {
            TSType::TSBooleanKeyword(_) => Ty::Bool,
            TSType::TSStringKeyword(_) => Ty::Str,
            TSType::TSVoidKeyword(_) => Ty::Void,
            TSType::TSNumberKeyword(_) => Ty::F64,
            TSType::TSAnyKeyword(k) => return fail(k.span, "no-any", "`any` is not allowed"),
            TSType::TSUnknownKeyword(k) => {
                return fail(k.span, "no-any", "`unknown` is not allowed");
            }
            TSType::TSUndefinedKeyword(k) => return no_undefined(k.span),
            TSType::TSNullKeyword(k) => {
                return fail(
                    k.span,
                    "null-with-a-type",
                    "write `T | null`, not bare `null`",
                );
            }
            TSType::TSParenthesizedType(p) => self.resolve(&p.type_annotation)?,
            TSType::TSArrayType(a) => {
                let el = self.resolve(&a.element_type)?;
                array_of(el, a.span)?
            }
            TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Readonly => {
                match self.resolve(&o.type_annotation)? {
                    Ty::Array(el, _, k) => Ty::Array(el, true, k),
                    _ => {
                        return fail(
                            o.span,
                            "readonly-types",
                            "`readonly` here is for arrays, `readonly T[]`; for an object type write `Readonly<T>`",
                        );
                    }
                }
            }
            TSType::TSUnionType(u) => self.resolve_union(u)?,
            TSType::TSLiteralType(l) => self.single_lit(l)?,
            TSType::TSTypeReference(r) => self.resolve_ref(r)?,
            TSType::TSFunctionType(f) => self.fn_type(f)?,
            other => return bad_form(other),
        })
    }

    fn fn_type(&mut self, f: &'s TSFunctionType<'s>) -> C<Ty> {
        if f.type_parameters.is_some() || f.params.rest.is_some() || f.this_param.is_some() {
            return fail(f.span, "known-type-form", FN_FORM);
        }
        let mut params = vec![];
        for p in &f.params.items {
            if p.optional || p.initializer.is_some() {
                return fail(p.span, "known-type-form", FN_FORM);
            }
            let Some(ta) = &p.type_annotation else {
                return fail(p.span, "write-types", "parameter needs a type");
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        let (ret, asy) = match self.promise_of(&f.return_type.type_annotation)? {
            Some(t) => (t, true),
            None => (self.resolve(&f.return_type.type_annotation)?, false),
        };
        Ok(Ty::Fn(self.t.fn_index(FnSig { params, ret, asy })))
    }

    pub(crate) fn promise_of(&mut self, t: &'s TSType<'s>) -> C<Option<Ty>> {
        let TSType::TSTypeReference(r) = t else {
            return Ok(None);
        };
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return Ok(None);
        };
        if id.name.as_str() != "Promise" {
            return Ok(None);
        }
        match r.type_arguments.as_ref().map(|ta| ta.params.as_slice()) {
            Some([one]) => Ok(Some(self.resolve(one)?)),
            _ => fail(r.span, "type-argument-count", "write `Promise<T>`"),
        }
    }

    fn is_param(&self, t: &TSType<'_>) -> bool {
        match t {
            TSType::TSTypeReference(r) if r.type_arguments.is_none() => match &r.type_name {
                TSTypeName::IdentifierReference(id) => self.gcx.get(id.name.as_str()).is_some(),
                _ => false,
            },
            _ => false,
        }
    }

    fn readonly_ref(&mut self, name: &str, args: &'s [TSType<'s>], span: Span) -> C<Ty> {
        match (name, args) {
            ("Readonly", [t]) => self.readonly_of(t, span),
            ("ReadonlyArray", [t]) => {
                let el = self.resolve(t)?;
                match array_of(el, span)? {
                    Ty::Array(el, _, k) => Ok(Ty::Array(el, true, k)),
                    _ => unreachable!("array_of gives an array"),
                }
            }
            _ => fail(
                span,
                "type-argument-count",
                format!("`{name}` takes one type argument"),
            ),
        }
    }

    fn readonly_of(&mut self, t: &'s TSType<'s>, span: Span) -> C<Ty> {
        let inner = self.resolve(t)?;
        let base = match &inner {
            Ty::Null(x) => &**x,
            x => x,
        };
        match base {
            Ty::Struct(i, _) if self.t.structs[*i].cls.is_some() => {
                let n = &self.t.structs[*i].name;
                fail(
                    span,
                    "readonly-types",
                    format!(
                        "{n} is a class, which changes through its methods, so `Readonly<{n}>` is not supported: use an object type, `type T = {{ ... }}`"
                    ),
                )
            }
            Ty::Struct(..) | Ty::Union(..) | Ty::Array(..) => Ok(inner.deep()),
            _ => fail(
                span,
                "readonly-types",
                format!(
                    "`Readonly<T>` is for object and array types; {} never changes, so write it without `Readonly`",
                    self.name(&inner)
                ),
            ),
        }
    }

    pub(crate) fn fields(
        &mut self,
        members: &'s [TSSignature<'s>],
        kind_out: Option<&mut Option<String>>,
    ) -> C<Fields> {
        let mut out = vec![];
        let mut ro = vec![];
        let mut kind = None;
        for m in members {
            let TSSignature::TSPropertySignature(p) = m else {
                return fail(
                    m.span(),
                    "plain-fields",
                    "only `name: Type` members are allowed",
                );
            };
            let PropertyKey::StaticIdentifier(key) = &p.key else {
                return fail(
                    p.span,
                    "plain-fields",
                    "field names must be plain identifiers",
                );
            };
            if p.optional {
                return no_optional_field(p.span);
            }
            let Some(ta) = &p.type_annotation else {
                return fail(p.span, "write-types", "field needs a type");
            };
            let name = key.name.as_str();
            if name == "kind"
                && let TSType::TSLiteralType(lt) = &ta.type_annotation
                && let TSLiteral::StringLiteral(s) = &lt.literal
            {
                kind = Some(s.value.as_str().unwrap_or("").to_owned());
                continue;
            }
            let t = self.resolve(&ta.type_annotation)?;
            if t == Ty::Void {
                return fail(
                    p.span,
                    "void-is-not-a-value",
                    "a field holds a value, and `void` has none",
                );
            }
            if out.iter().any(|(n, _)| n == name) {
                return fail(
                    p.span,
                    "one-definition",
                    format!("duplicate field `{name}`"),
                );
            }
            out.push((name.to_owned(), t));
            ro.push(p.readonly);
        }
        match kind_out {
            Some(k) => *k = kind,
            None if kind.is_some() => {
                return fail(
                    members[0].span(),
                    "kind-in-unions",
                    "`kind` literal fields only belong in a union variant",
                );
            }
            None => {}
        }
        Ok((out, ro))
    }
}

pub(crate) fn no_optional_field<T>(span: Span) -> C<T> {
    fail(
        span,
        "no-optional-fields",
        "optional fields (`?:`) are not allowed: write `name: T | null`",
    )
}

pub(crate) fn array_of(el: Ty, span: Span) -> C<Ty> {
    if matches!(el, Ty::NullLit | Ty::Void) {
        return fail(
            span,
            "void-is-not-a-value",
            "an array needs an element type that holds a value",
        );
    }
    let t = Ty::arr(el);
    if t.too_deep() {
        return fail(span, "type-depth", too_deep_msg());
    }
    Ok(t)
}

fn bad_form(t: &TSType<'_>) -> C<Ty> {
    match t {
        TSType::TSTypeLiteral(l) => fail(
            l.span,
            "named-object-types",
            "object types must be named with `type X = { ... }`",
        ),
        TSType::TSConditionalType(c) => fail(
            c.span,
            "no-conditional-types",
            "conditional types (`A extends B ? X : Y`) are not supported: name each type you need",
        ),
        TSType::TSMappedType(m) => fail(
            m.span,
            "no-mapped-types",
            "mapped types (`{ [K in ...]: ... }`) are not supported: write the object type out",
        ),
        other => fail(
            other.span(),
            "known-type-form",
            "this type form is not supported",
        ),
    }
}
