use oxc_ast::ast::TSType;
use oxc_span::{GetSpan, Span};

use crate::fits::part;
use crate::known::Value;
use crate::types::{Fields, Nil, Num, Ro, Ty};

use super::objects::bare;
use super::operators::{FORM_RULE, KEYS_RULE};
use super::{C, Check, fail};

const UNION_RULE: &str = "no-unions-across";

fn left_after(t: Option<Nil>, gone: Option<Nil>) -> Option<Nil> {
    match (t?, gone) {
        (n, None) => Some(n),
        (n, Some(gone)) if n.fits(gone) => None,
        (Nil::Either, Some(Nil::Null)) => Some(Nil::Missing),
        (Nil::Either, Some(Nil::Missing)) => Some(Nil::Null),
        (n, _) => Some(n),
    }
}

fn is_object(t: &Ty) -> bool {
    matches!(t, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..))
}

fn one_set(all: &[(Ty, Span)]) -> Ty {
    let mut base = Num::I64;
    let mut vals = vec![];
    for (t, _) in all {
        if let Ty::Nums(n, own) = t {
            base = if n.is_float() { *n } else { base };
            vals.extend(own.iter().cloned());
        }
    }
    Ty::nums(base, &vals)
}

impl<'s> Check<'s> {
    pub(crate) fn reshaped_ref(
        &mut self,
        n: &str,
        args: &'s [TSType<'s>],
        span: Span,
    ) -> C<Option<Ty>> {
        if !self.free_name(n) {
            return Ok(None);
        }
        let made = match (n, args) {
            ("Partial", [t]) => self.all_optional(t, span)?,
            ("Required", [t]) => self.all_there(t, span)?,
            ("Pick", [t, k]) => self.only_keys(t, k, span)?,
            ("Omit", [t, k]) => self.without_keys(t, k, span)?,
            ("Exclude", [t, u]) => self.parted(t, u, false, span)?,
            ("Extract", [t, u]) => self.parted(t, u, true, span)?,
            ("NonNullable", [t]) => {
                let inner = self.resolve(t)?;
                inner.there().clone()
            }
            ("Partial" | "Required" | "NonNullable", _) => return counted(n, "<T>", span),
            ("Pick" | "Omit", _) => return counted(n, "<T, \"a\" | \"b\">", span),
            ("Exclude" | "Extract", _) => return counted(n, "<T, U>", span),
            _ => return Ok(None),
        };
        Ok(Some(made))
    }

    fn object_fields(&mut self, t: &Ty, what: &str, span: Span) -> C<(Fields, Ro)> {
        self.keys_of(t, what, span)?;
        let Ty::Struct(i, ro) = *t else {
            return fail(
                span,
                FORM_RULE,
                format!(
                    "`{what}` of a union, {}, would keep only the fields that every member has: write it for each member, `{what}<A> | {what}<B>`",
                    self.name(t)
                ),
            );
        };
        self.whole(t, span)?;
        let def = &self.t.structs[i];
        let marks = |all: &[bool]| -> Vec<bool> {
            let at = |k: usize| all.get(k) == Some(&true);
            (0..def.fields.len()).map(at).collect()
        };
        let known = (0..def.fields.len()).map(|k| def.known.get(k).cloned().flatten());
        let fields = Fields {
            shape: def.shape,
            all: def.fields.clone(),
            ro: marks(&def.ro),
            opt: marks(&def.opt),
            known: known.collect(),
        };
        Ok((fields, ro))
    }

    fn remade(&mut self, f: Fields, ro: Ro) -> Ty {
        Ty::Struct(self.inline_struct(f), ro)
    }

    fn all_optional(&mut self, t: &'s TSType<'s>, span: Span) -> C<Ty> {
        let whole = self.resolve(t)?;
        if self.t.record(whole.there()).is_some() {
            return self.partial_record(&whole, span);
        }
        let (mut f, ro) = self.object_fields(whole.there(), "Partial", span)?;
        for (i, (name, t)) in f.all.iter_mut().enumerate() {
            let own = match &*t {
                Ty::Method(k) => Ty::Fn(*k),
                t if f.opt[i] => t.there().clone(),
                t => t.clone(),
            };
            *t = self.left_out(own, name, span)?;
            f.opt[i] = true;
        }
        Ok(self.remade(f, ro).or(whole.nil()))
    }

    fn all_there(&mut self, t: &'s TSType<'s>, span: Span) -> C<Ty> {
        let whole = self.resolve(t)?;
        if let Some(own) = self.t.record(whole.there()) {
            let made = self.record_type(own.args[0].clone(), own.args[1].clone(), span)?;
            return Ok(part(
                &made,
                if whole.readonly() { Ro::Deep } else { Ro::Mut },
            ));
        }
        let (mut f, ro) = self.object_fields(whole.there(), "Required", span)?;
        for (i, (_, t)) in f.all.iter_mut().enumerate() {
            if std::mem::take(&mut f.opt[i]) {
                *t = t.there().clone();
            }
        }
        Ok(self.remade(f, ro).or(whole.nil()))
    }

    fn names_in(&mut self, k: &'s TSType<'s>, what: &str) -> C<Vec<String>> {
        match self.resolve(k)? {
            Ty::Lits(set) => Ok(self.t.lits[set].members.clone()),
            t => fail(
                k.span(),
                KEYS_RULE,
                format!(
                    "`{what}` takes the names of fields, `{what}<T, \"a\" | \"b\">`, not {}",
                    self.name(&t)
                ),
            ),
        }
    }

    fn only_keys(&mut self, t: &'s TSType<'s>, k: &'s TSType<'s>, span: Span) -> C<Ty> {
        self.kept_keys(t, k, "Pick", span)
    }

    fn without_keys(&mut self, t: &'s TSType<'s>, k: &'s TSType<'s>, span: Span) -> C<Ty> {
        self.kept_keys(t, k, "Omit", span)
    }

    fn kept_keys(&mut self, t: &'s TSType<'s>, k: &'s TSType<'s>, what: &str, span: Span) -> C<Ty> {
        let whole = self.resolve(t)?;
        let names = self.names_in(k, what)?;
        let stays = |n: &String| names.contains(n) == (what == "Pick");
        if let Some(own) = self.t.record(&whole) {
            let Ty::Lits(set) = own.args[0] else {
                return fail(
                    span,
                    FORM_RULE,
                    format!(
                        "the keys of {} are any strings, so there are no fields for `{what}`",
                        self.name(&whole)
                    ),
                );
            };
            let all = self.t.lits[set].members.clone();
            self.names_there(&names, &all, &whole, k.span())?;
            let kept: Vec<String> = all.into_iter().filter(stays).collect();
            if kept.is_empty() {
                return self.nothing_left(what, span);
            }
            let keys = Ty::Lits(self.t.lit_set(kept));
            let args = vec![keys, own.args[1].clone()];
            let kind = if own.kind == "Partial" {
                "Partial"
            } else {
                "Keyed"
            };
            let made = self.record_kind(kind, args, span)?;
            return Ok(part(
                &made,
                if whole.readonly() { Ro::Deep } else { Ro::Mut },
            ));
        }
        let (f, ro) = self.object_fields(&whole, what, span)?;
        let all: Vec<String> = f.all.iter().map(|(n, _)| n.clone()).collect();
        self.names_there(&names, &all, &whole, k.span())?;
        let mut out = Fields::default();
        for (i, (name, t)) in f.all.into_iter().enumerate() {
            if stays(&name) {
                out.push(name, t, f.ro[i], f.opt[i]);
                out.known.push(f.known[i].clone());
            }
        }
        Ok(self.remade(out, ro))
    }

    fn names_there(&self, names: &[String], all: &[String], on: &Ty, span: Span) -> C<()> {
        match names.iter().find(|n| !all.contains(n)) {
            None => Ok(()),
            Some(n) => fail(
                span,
                KEYS_RULE,
                format!("{} has no field `{n}`", self.name(on)),
            ),
        }
    }

    fn nothing_left<T>(&self, what: &str, span: Span) -> C<T> {
        fail(
            span,
            FORM_RULE,
            format!("`{what}` leaves nothing here, and a type holds some value"),
        )
    }

    fn atoms(&mut self, t: &Ty, span: Span) -> C<Vec<Ty>> {
        Ok(match t.there() {
            Ty::NullLit => vec![],
            Ty::Bool => vec![Ty::Is(true), Ty::Is(false)],
            Ty::Lits(set) => {
                let all = self.t.lits[*set].members.clone();
                let one = |m: String| Ty::Lits(self.t.lit_set(vec![m]));
                all.into_iter().map(one).collect()
            }
            Ty::Nums(n, vals) => {
                let one = |v: &Value| Ty::nums(*n, std::slice::from_ref(v));
                vals.iter().map(one).collect()
            }
            Ty::Union(_, ro) | Ty::Cases(_, _, ro) => {
                self.whole(t.there(), span)?;
                let all = self.t.members(t.there());
                all.into_iter().map(|i| Ty::Struct(i, *ro)).collect()
            }
            t @ Ty::Struct(..) => {
                self.whole(t, span)?;
                vec![t.clone()]
            }
            t => vec![t.clone()],
        })
    }

    fn parted(&mut self, t: &'s TSType<'s>, u: &'s TSType<'s>, keep: bool, span: Span) -> C<Ty> {
        let from = self.resolve(t)?;
        let by = match bare(u) {
            TSType::TSNullKeyword(_) => Ty::NullLit,
            _ => self.resolve(u)?,
        };
        let with = self.atoms(&by, u.span())?;
        let mut left = vec![];
        for a in self.atoms(&from, t.span())? {
            if with.iter().any(|w| self.t.assignable(&a, w)) == keep {
                left.push((a, span));
            }
        }
        let gone = left_after(from.nil(), by.nil());
        let nil = match (keep, from.nil()) {
            (false, _) => gone,
            (true, all) if gone.is_none() => all,
            (true, _) => None,
        };
        if left.is_empty() {
            return self.nothing_left(if keep { "Extract" } else { "Exclude" }, span);
        }
        Ok(self.one_type_of(left, span)?.or(nil))
    }

    pub(crate) fn one_type_of(&mut self, parts: Vec<(Ty, Span)>, span: Span) -> C<Ty> {
        let nil = parts.iter().filter_map(|(t, _)| t.nil()).reduce(Nil::or);
        let mut all: Vec<(Ty, Span)> = vec![];
        for (t, at) in parts {
            let t = t.there();
            if *t != Ty::NullLit && !all.iter().any(|(a, _)| a == t) {
                all.push((t.clone(), at));
            }
        }
        let ty = match &all[..] {
            [(one, _)] => one.clone(),
            all if all.iter().all(|(t, _)| matches!(t, Ty::Lits(_))) => {
                let mut members: Vec<String> = vec![];
                for (t, _) in all {
                    let set = t.plain_lits().expect("each part is a string union");
                    let new = self.t.lits[set].members.iter();
                    let new: Vec<String> = new.filter(|m| !members.contains(m)).cloned().collect();
                    members.extend(new);
                }
                Ty::Lits(self.t.lit_set(members))
            }
            all if all.iter().all(|(t, _)| matches!(t, Ty::Nums(..))) => one_set(all),
            all if all.iter().all(|(t, _)| matches!(t, Ty::Bool | Ty::Is(_))) => Ty::Bool,
            all if all.iter().all(|(t, _)| is_object(t)) => self.objects_united(all, span)?,
            all if all.iter().any(|(t, _)| matches!(t, Ty::Lits(_))) => {
                return fail(
                    span,
                    "literals-only-union",
                    "a union of string literals takes only string literals; other unions are `T | null` or object types with a field that tells them apart",
                );
            }
            _ => {
                return fail(
                    span,
                    UNION_RULE,
                    "a union of types is made of object types with a field that tells them apart: `{ kind: \"a\"; a: A } | { kind: \"b\"; b: B }`; other unions are only `T | null`",
                );
            }
        };
        Ok(ty.or(nil))
    }

    fn objects_united(&mut self, all: &[(Ty, Span)], span: Span) -> C<Ty> {
        let kept = all.iter().filter(|(t, _)| t.readonly()).count();
        if kept > 0 && kept < all.len() {
            return fail(
                span,
                "readonly-types",
                "the members of a union are all readonly or none is: write `Readonly<...>` around the whole union",
            );
        }
        let parts = all.iter().map(|(t, at)| (t.plain(), *at)).collect();
        let made = self.union_of(parts, span)?;
        Ok(if kept > 0 { made.deep() } else { made })
    }
}

fn counted<T>(n: &str, form: &str, span: Span) -> C<T> {
    fail(span, "type-argument-count", format!("write `{n}{form}`"))
}
