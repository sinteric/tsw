use oxc_ast::ast::{
    Expression, FormalParameters, NumericLiteral, PropertyKey, TSFunctionType, TSLiteral,
    TSLiteralType, TSMappedType, TSMappedTypeModifierOperator, TSMethodSignature,
    TSMethodSignatureKind, TSSignature, TSType, TSTypeAnnotation, TSTypeName,
    TSTypeOperatorOperator, TSTypeParameterInstantiation, TSTypeReference, TSUnionType,
    UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::known::Value;
use crate::syntax::float_text;
use crate::types::{Fields, FnSig, MAX_TYPE_DEPTH, Num, Seal, Ty};

use super::elsewhere::unknown_type;
use super::objects::{bare, parts_of};
use super::records::sole_index;
use super::{C, Check, fail, fail_fix};

pub(crate) const LONE: &str = "this string has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character";

const EXACT: f64 = 9_007_199_254_740_991.0;

const FN_FORM: &str = "a function type is `(a: T, b: U) => R`";

#[derive(Clone)]
pub(crate) enum Alias<'s> {
    Made(Ty),
    Plain(&'s TSType<'s>),
}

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

pub(crate) fn too_deep_msg() -> String {
    format!(
        "arrays nest more than {MAX_TYPE_DEPTH} levels deep here: keep the inner levels in a class with a field"
    )
}

const NO_UNDEFINED: (&str, &str) = (
    "no-undefined",
    "`undefined` does not exist here: use `T | null`",
);

fn undefined_part<T>(all: &[TSType<'_>], at: usize) -> C<T> {
    let span = all[at].span();
    let null = all.iter().any(|m| matches!(m, TSType::TSNullKeyword(_)));
    let fix = match (null, at) {
        (false, _) => (span, "null".to_owned()),
        (true, 0) => (Span::new(span.start, all[1].span().start), String::new()),
        (true, _) => (Span::new(all[at - 1].span().end, span.end), String::new()),
    };
    fail_fix(span, NO_UNDEFINED.0, NO_UNDEFINED.1, Some(fix))
}

impl<'s> Check<'s> {
    fn single_lit(&mut self, l: &TSLiteralType<'_>) -> C<Ty> {
        let text = match &l.literal {
            TSLiteral::StringLiteral(s) => match s.value.as_str() {
                Some(text) => text,
                None => return fail(s.span, "whole-characters", LONE),
            },
            TSLiteral::TemplateLiteral(t) => super::text_types::quasi(&t.quasis[0])?,
            TSLiteral::BooleanLiteral(b) => return Ok(Ty::Is(b.value)),
            TSLiteral::NumericLiteral(n) => return self.single_num(n, false, l.span),
            TSLiteral::UnaryExpression(u)
                if u.operator == UnaryOperator::UnaryNegation
                    && let Expression::NumericLiteral(n) = &u.argument =>
            {
                return self.single_num(n, true, l.span);
            }
            _ => {
                return fail(
                    l.span,
                    "known-type-form",
                    "a type names a text, a number, `true` or `false`: write `i64` for a whole number, or `string`",
                );
            }
        };
        Ok(Ty::Lits(self.t.lit_set(vec![text.to_owned()])))
    }

    fn single_num(&self, n: &NumericLiteral<'_>, neg: bool, span: Span) -> C<Ty> {
        let raw = n.raw.as_ref().map_or("", oxc_ast::ast::Str::as_str);
        let v = if neg { -n.value } else { n.value };
        let float = float_text(raw);
        if !float && v.abs() > EXACT {
            return fail(
                span,
                "number-in-range",
                "a number written as a type is at most 2^53 - 1, where every whole number has its own `number`",
            );
        }
        if !v.is_finite() {
            return fail(
                span,
                "number-in-range",
                "this number is past the largest `number`",
            );
        }
        let base = if float { Num::F64 } else { Num::I64 };
        Ok(Ty::nums(base, &[Value::num(v)]))
    }

    fn resolve_union(&mut self, u: &'s TSUnionType<'s>, whole: &'s TSType<'s>) -> C<Ty> {
        let undefined = |m: &TSType<'_>| matches!(m, TSType::TSUndefinedKeyword(_));
        if let Some(at) = u.types.iter().position(undefined) {
            return undefined_part(&u.types, at);
        }
        let (all, null) = parts_of(whole);
        if let Some(k) = all.iter().find(|m| undefined(m)) {
            return fail(k.span(), NO_UNDEFINED.0, NO_UNDEFINED.1);
        }
        let ty = match &all[..] {
            [] => return fail(u.span, "null-with-a-type", "`null` alone is not a type"),
            [one] => return self.nullable(one, u.span),
            _ if self.all_objects(&all) => self.inline_union(&all, u.span)?,
            _ => self.one_of(&all, u.span)?,
        };
        Ok(if null { ty.or_null() } else { ty })
    }

    fn nullable(&mut self, t: &'s TSType<'s>, span: Span) -> C<Ty> {
        let inner = self.resolve(t)?;
        match inner {
            Ty::Void => fail(
                span,
                "null-with-a-type",
                "`void` holds no value, so `void | null` is not a type",
            ),
            t => Ok(t.or_null()),
        }
    }

    fn one_of(&mut self, all: &[&'s TSType<'s>], span: Span) -> C<Ty> {
        let mut parts = vec![];
        for m in all {
            parts.push((self.resolve(m)?, m.span()));
        }
        self.one_type_of(parts, span)
    }

    fn resolve_ref(&mut self, r: &'s TSTypeReference<'s>) -> C<Ty> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return self.dated_name(&r.type_name, r.span);
        };
        self.named_type(id.name.as_str(), r.type_arguments.as_deref(), r.span)
    }

    pub(crate) fn named_type(
        &mut self,
        n: &'s str,
        args: Option<&'s TSTypeParameterInstantiation<'s>>,
        span: Span,
    ) -> C<Ty> {
        let t = self.type_named(n, args, span)?;
        if !self.filled && !self.defining.is_empty() {
            self.whole_within(&t, span)?;
        }
        Ok(t)
    }

    fn type_named(
        &mut self,
        n: &'s str,
        args: Option<&'s TSTypeParameterInstantiation<'s>>,
        span: Span,
    ) -> C<Ty> {
        if args.is_some() && n == "Promise" {
            return fail(
                span,
                "no-promise-parameter",
                "`Promise<T>` is only allowed as the return type of an async function: await the call where you need the value",
            );
        }
        if let Some(ta) = args
            && matches!(n, "Readonly" | "ReadonlyArray")
        {
            return self.readonly_ref(n, &ta.params, span);
        }
        if let Some(ta) = args
            && let Some(t) = self.record_ref(n, &ta.params, span)?
        {
            return Ok(t);
        }
        if let Some(ta) = args
            && let Some(t) = self.reshaped_ref(n, &ta.params, span)?
        {
            return Ok(t);
        }
        if args.is_none()
            && let Some(t) = self.pattern_named(n, span)?
        {
            return Ok(t);
        }
        let n = self.library_type(n).unwrap_or(n);
        if let Some(t) = self.generic_ref(n, args, span)? {
            return Ok(t);
        }
        let t = match self.aliases.get(n) {
            Some(Alias::Made(t)) => return Ok(t.clone()),
            Some(Alias::Plain(t)) => *t,
            None => {
                return match n {
                    "decimal" => Ok(Ty::Dec),
                    "Places" => Ok(Ty::Places),
                    _ => match Num::of(n) {
                        Some(k) => Ok(Ty::Num(k)),
                        None if n == "Date" => self.old_date("Date", span),
                        None => self
                            .js_bytes_type(n, span)
                            .unwrap_or_else(|| unknown_type(n, span)),
                    },
                };
            }
        };
        if self.alias_depth >= MAX_TYPE_DEPTH {
            return fail(
                span,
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

    pub(crate) fn resolve_written(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        Ok(match t {
            TSType::TSBooleanKeyword(_) => Ty::Bool,
            TSType::TSStringKeyword(_) => Ty::Str,
            TSType::TSVoidKeyword(_) => Ty::Void,
            TSType::TSNumberKeyword(_) => Ty::F64,
            TSType::TSAnyKeyword(k) => {
                return fail(
                    k.span,
                    "no-any",
                    "`any` switches the checks off: write the type that the value has, a union, `string | f64`, or a type parameter, `<T>(x: T)`",
                );
            }
            TSType::TSUnknownKeyword(_) => Ty::Unknown,
            TSType::TSNeverKeyword(k) => {
                return fail(
                    k.span,
                    "never-in-functions",
                    "`never` is only the type of a parameter or of what a function returns",
                );
            }
            TSType::TSUndefinedKeyword(k) => {
                return fail(k.span, NO_UNDEFINED.0, NO_UNDEFINED.1);
            }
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
                    Ty::Array(el, _, k) => Ty::Array(el, Seal::Read, k),
                    t if self.t.tuple(&t).is_some() => self.kept_tuple(&t),
                    _ => {
                        return fail(
                            o.span,
                            "readonly-types",
                            "`readonly` here is for arrays, `readonly T[]`; for an object type write `Readonly<T>`",
                        );
                    }
                }
            }
            TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Keyof => {
                self.keyof(o)?
            }
            TSType::TSIndexedAccessType(x) => self.index_named(x)?,
            TSType::TSTypeQuery(q) => self.type_query(q)?,
            TSType::TSThisType(_) => match self.class_here() {
                Some(class) => class,
                None => return self.bad_form(t),
            },
            TSType::TSTupleType(l) => self.tuple_type(l)?,
            TSType::TSUnionType(u) => self.resolve_union(u, t)?,
            TSType::TSTypeLiteral(l) => match sole_index(&l.members) {
                Some(ix) => self.index_type(ix)?,
                None => self.literal_type(&l.members)?,
            },
            TSType::TSLiteralType(l) => self.single_lit(l)?,
            TSType::TSTypeReference(r) => self.resolve_ref(r)?,
            TSType::TSFunctionType(f) => self.fn_type(f)?,
            TSType::TSTemplateLiteralType(t) => self.text_type(t)?,
            other => return self.bad_form(other),
        })
    }

    pub(crate) fn result_type(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        match is_never(t) {
            true => Ok(Ty::Never),
            false => self.resolve(t),
        }
    }

    fn fn_type(&mut self, f: &'s TSFunctionType<'s>) -> C<Ty> {
        if f.type_parameters.is_some() || f.this_param.is_some() {
            return fail(f.span, "known-type-form", FN_FORM);
        }
        let k = self.signature(&f.params, &f.return_type)?;
        Ok(Ty::Fn(k))
    }

    fn optional_method<T>(&self, m: &'s TSMethodSignature<'s>, name: &str) -> C<T> {
        let ret = m.return_type.as_ref();
        let field = ret.filter(|_| m.type_parameters.is_none()).map(|ret| {
            let takes = self.text(m.params.span);
            let gives = self.text(ret.type_annotation.span());
            let at = Span::new(m.span.start, ret.span.end);
            (at, format!("{name}?: {takes} => {gives}"))
        });
        let write = match &field {
            Some((_, field)) => field.clone(),
            None => format!("{name}?: () => T"),
        };
        fail_fix(
            m.span,
            "plain-fields",
            format!(
                "a method is always there: for a function that may be left out write a field, `{write}`"
            ),
            field,
        )
    }

    fn method_type(&mut self, m: &'s TSMethodSignature<'s>) -> C<(&'s str, usize)> {
        let PropertyKey::StaticIdentifier(key) = &m.key else {
            return fail(
                m.span,
                "plain-fields",
                "method names must be plain identifiers",
            );
        };
        let name = key.name.as_str();
        if m.kind != TSMethodSignatureKind::Method {
            return fail(
                m.span,
                "plain-fields",
                format!("an object type has no getters or setters: write a method, `{name}(): T`"),
            );
        }
        if m.optional {
            return self.optional_method(m, name);
        }
        if m.type_parameters.is_some() {
            return fail(
                m.span,
                "no-generic-methods",
                "a method of an object type is not generic, because which method runs is known only when the program runs, and a generic is made for each type when it compiles: give the type the type parameter, `interface Store<T>`, or use the class itself",
            );
        }
        let Some(ret) = &m.return_type else {
            return fail(
                m.span,
                "write-types",
                format!("a method of a type needs its result: `{name}(): T`"),
            );
        };
        if m.this_param.is_some() {
            return fail(m.span, "known-type-form", FN_FORM);
        }
        Ok((name, self.signature(&m.params, ret)?))
    }

    fn signature(
        &mut self,
        ps: &'s FormalParameters<'s>,
        ret: &'s TSTypeAnnotation<'s>,
    ) -> C<usize> {
        let mut params = vec![];
        for p in &ps.items {
            if p.optional || p.initializer.is_some() {
                return fail(p.span, "known-type-form", FN_FORM);
            }
            let Some(ta) = &p.type_annotation else {
                return fail(p.span, "write-types", "parameter needs a type");
            };
            params.push(self.result_type(&ta.type_annotation)?);
        }
        if let Some(r) = &ps.rest {
            params.push(self.rest_type(r)?);
        }
        let (ret, asy) = match self.promise_of(&ret.type_annotation)? {
            Some(t) => (t, true),
            None => (self.result_type(&ret.type_annotation)?, false),
        };
        Ok(self.t.fn_index(FnSig {
            params,
            rest: ps.rest.is_some(),
            ret,
            asy,
        }))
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
            Some([one]) => Ok(Some(self.result_type(one)?)),
            _ => fail(r.span, "type-argument-count", "write `Promise<T>`"),
        }
    }

    fn readonly_ref(&mut self, name: &str, args: &'s [TSType<'s>], span: Span) -> C<Ty> {
        match (name, args) {
            ("Readonly", [t]) => self.readonly_of(t, span),
            ("ReadonlyArray", [t]) => {
                let el = self.resolve(t)?;
                match array_of(el, span)? {
                    Ty::Array(el, _, k) => Ok(Ty::Array(el, Seal::Read, k)),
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
            Ty::Null(x, _) => &**x,
            x => x,
        };
        match base {
            Ty::Array(..) => Ok(inner.to_read()),
            _ if self.in_library(span) => Ok(inner.deep()),
            Ty::Param(_) => {
                let bound = self.t.bound(base);
                let bound = (!self.t.any_type(base)).then(|| bound.deep());
                let made = self.rigid_made("Readonly", vec![base.clone()], bound);
                Ok(made.or(inner.nil()))
            }
            Ty::Num(_)
            | Ty::Nums(..)
            | Ty::Str
            | Ty::Lits(_)
            | Ty::Forms(_)
            | Ty::Bool
            | Ty::Is(_)
                if self.in_instance() =>
            {
                Ok(inner)
            }
            date if self.dated(date).is_some() => Ok(inner),
            own if self.t.own(own).is_some() => {
                let text = self.text(t.span());
                let plain = text.trim_start_matches("Readonly");
                fail_fix(
                    span,
                    "readonly-types",
                    format!(
                        "{} changes through its methods, which `Readonly` leaves as they are: write `Readonly{plain}`, its type without them",
                        self.name(own),
                    ),
                    Some((span, format!("Readonly{plain}"))),
                )
            }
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
            Ty::Struct(..) | Ty::Union(..) => Ok(inner.deep()),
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

    pub(crate) fn fields(&mut self, members: &'s [TSSignature<'s>]) -> C<Fields> {
        let mut out = Fields::default();
        for m in members {
            if let TSSignature::TSIndexSignature(p) = m {
                let value = self.text(p.type_annotation.type_annotation.span());
                return fail(
                    p.span,
                    "plain-fields",
                    format!(
                        "keys that come while the program runs make a type of their own: `type T = Record<string, {value}>`, and other fields stand beside it, not in it"
                    ),
                );
            }
            if let TSSignature::TSMethodSignature(m) = m {
                let (name, k) = self.method_type(m)?;
                if out.find(name).is_some() {
                    return fail(
                        m.span,
                        "one-definition",
                        format!("`{name}` is written twice: a method has one signature"),
                    );
                }
                out.push(name.to_owned(), Ty::Method(k), true, false);
                continue;
            }
            let TSSignature::TSPropertySignature(p) = m else {
                return fail(
                    m.span(),
                    "plain-fields",
                    "an object type holds fields, `name: Type`, and methods, `name(): Type`",
                );
            };
            let PropertyKey::StaticIdentifier(key) = &p.key else {
                return fail(
                    p.span,
                    "plain-fields",
                    "field names must be plain identifiers",
                );
            };
            let Some(ta) = &p.type_annotation else {
                return fail(p.span, "write-types", "field needs a type");
            };
            let name = key.name.as_str();
            let t = self.resolve(&ta.type_annotation)?;
            if self.holds_nothing(&t) {
                return fail(
                    p.span,
                    "void-is-not-a-value",
                    "a field holds a value, and `void` has none",
                );
            }
            if out.find(name).is_some() {
                return fail(
                    p.span,
                    "one-definition",
                    format!("duplicate field `{name}`"),
                );
            }
            if p.optional && self.in_library(p.span) && matches!(t, Ty::Null(..)) {
                continue;
            }
            let t = if p.optional {
                self.left_out(t, name, p.span)?
            } else {
                t
            };
            out.push(name.to_owned(), t, p.readonly, p.optional);
        }
        Ok(out)
    }
}

pub(crate) fn is_never(t: &TSType<'_>) -> bool {
    matches!(bare(t), TSType::TSNeverKeyword(_))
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

impl Check<'_> {
    fn bad_form(&self, t: &TSType<'_>) -> C<Ty> {
        match t {
            TSType::TSConditionalType(c) => fail(
                c.span,
                "no-conditional-types",
                "conditional types (`A extends B ? X : Y`) are not supported: name each type you need",
            ),
            TSType::TSMappedType(m) => self.no_mapped(m),
            other => fail(other.span(), "known-type-form", instead_of(other)),
        }
    }

    fn no_mapped(&self, m: &TSMappedType<'_>) -> C<Ty> {
        const RULE: &str = "no-mapped-types";
        let added = |by: Option<TSMappedTypeModifierOperator>| {
            by.map(|by| by != TSMappedTypeModifierOperator::Minus)
        };
        let value = m.type_annotation.as_ref().map(|t| self.text(t.span()));
        let key = m.key.name.as_str();
        let mut words = value
            .into_iter()
            .flat_map(|v| v.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$'))));
        let (optional, readonly) = (added(m.optional), added(m.readonly));
        let plain = m.name_type.is_none() && optional != Some(false) && readonly != Some(false);
        let Some(value) = value.filter(|_| plain && !words.any(|w| w == key)) else {
            return fail(
                m.span,
                RULE,
                "mapped types (`{ [K in ...]: ... }`) are not supported: write the object type out",
            );
        };
        let mut record = format!("Record<{}, {value}>", self.text(m.constraint.span()));
        for (name, asked) in [("Partial", optional), ("Readonly", readonly)] {
            if asked.is_some() {
                record = format!("{name}<{record}>");
            }
        }
        fail_fix(
            m.span,
            RULE,
            format!("every key has the same type here: `{record}`"),
            Some((m.span, record)),
        )
    }
}

fn instead_of(t: &TSType<'_>) -> &'static str {
    match t {
        TSType::TSIntersectionType(_) => {
            "`A & B` is not part of the language: write one type with the fields of both, or `interface C extends A { ... }`"
        }
        TSType::TSTypePredicate(_) => {
            "`x is T` is the result of a function that is called by its name: a function type says `boolean`"
        }
        TSType::TSObjectKeyword(_) => {
            "`object` does not say what the value holds: write its fields, `{ name: string }`, or `Record<string, T>` for keys that come while the program runs"
        }
        TSType::TSBigIntKeyword(_) => {
            "there is no `bigint`: write `i64`, a whole number of 64 bits"
        }
        TSType::TSSymbolKeyword(_) => {
            "there are no symbols: write a `string`, or the names it may be, `\"a\" | \"b\"`"
        }
        TSType::TSImportType(_) => {
            "import the type by name at the top of the file, `import type { T } from \"./file.ts\"`"
        }
        TSType::TSThisType(_) => {
            "`this` is a type only in a method of a class: write the name of the type"
        }
        TSType::TSConstructorType(_) => {
            "a class is not a value here: take a function that makes the object, `() => T`"
        }
        _ => {
            "write a name, `T[]`, `[A, B]`, `(x: A) => B`, `{ name: T }`, or a union of them: this form of a type is not part of the language"
        }
    }
}
