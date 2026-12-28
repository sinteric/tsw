use oxc_ast::ast::TSType;
use oxc_span::{GetSpan, Span};

use crate::fits::part;
use crate::known::{Known, Value};
use crate::mixes::Sort;
use crate::textform::{TextForm, TextForms};
use crate::types::{Fields, Nil, Num, Ro, Ty};

use super::objects::bare;
use super::operators::{FORM_RULE, KEYS_RULE};
use super::{C, Check, fail};

const UNION_RULE: &str = "parts-told-apart";

fn left_after(t: Option<Nil>, gone: Option<Nil>) -> Option<Nil> {
    match (t?, gone) {
        (n, None) => Some(n),
        (n, Some(gone)) if n.fits(gone) => None,
        (Nil::Either, Some(Nil::Null)) => Some(Nil::Missing),
        (Nil::Either, Some(Nil::Missing)) => Some(Nil::Null),
        (n, _) => Some(n),
    }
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

type Placed = Vec<(Ty, Span)>;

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
        let shape = match n {
            "Partial" | "Required" | "NonNullable" => (1, "<T>"),
            "Pick" | "Omit" => (2, "<T, \"a\" | \"b\">"),
            "Exclude" | "Extract" => (2, "<T, U>"),
            _ => return Ok(None),
        };
        if args.len() != shape.0 {
            return counted(n, shape.1, span);
        }
        if n == "Partial"
            && let Some(some) = self.part_of_record(&args[0])?
        {
            return Ok(Some(some));
        }
        let mut given = vec![];
        for a in args {
            let null = matches!(bare(a), TSType::TSNullKeyword(_));
            let t = if null { Ty::NullLit } else { self.resolve(a)? };
            given.push((t, a.span()));
        }
        if !given.iter().any(|(t, _)| matches!(t.there(), Ty::Param(_))) {
            return self.reshaped(n, &given, span).map(Some);
        }
        let known = given.iter().map(|(t, at)| (self.t.bound(t), *at));
        let known: Vec<(Ty, Span)> = known.collect();
        let any = known.iter().any(|(t, _)| self.t.any_type(t));
        let bound = if any {
            None
        } else {
            self.tried(|s| s.reshaped(n, &known, span))
        };
        let given = given.into_iter().map(|(t, _)| t).collect();
        Ok(Some(self.rigid_made(n, given, bound)))
    }

    fn reshaped(&mut self, n: &str, args: &[(Ty, Span)], span: Span) -> C<Ty> {
        match (n, args) {
            ("Partial", [(t, _)]) => self.all_optional(t, span),
            ("Required", [(t, _)]) => self.all_there(t, span),
            ("Pick" | "Omit", [t, k]) => self.kept_keys(&t.0, k, n, span),
            (_, [t, u]) => self.parted(t, u, n == "Extract", span),
            (_, all) => Ok(all[0].0.there().clone()),
        }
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

    fn all_optional(&mut self, whole: &Ty, span: Span) -> C<Ty> {
        if self.t.record(whole.there()).is_some() {
            return self.partial_record(whole, span);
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

    fn all_there(&mut self, whole: &Ty, span: Span) -> C<Ty> {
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

    fn names_in(&self, (k, at): &(Ty, Span), what: &str) -> C<Vec<String>> {
        match k {
            Ty::Lits(set) => Ok(self.t.lits[*set].members.clone()),
            t => fail(
                *at,
                KEYS_RULE,
                format!(
                    "`{what}` takes the names of fields, `{what}<T, \"a\" | \"b\">`, not {}",
                    self.name(t)
                ),
            ),
        }
    }

    fn kept_keys(&mut self, whole: &Ty, k: &(Ty, Span), what: &str, span: Span) -> C<Ty> {
        let own = self.t.record(whole);
        let numbered = own.as_ref().and_then(|own| match &own.args[0] {
            Ty::Nums(n, _) => Some(*n),
            _ => None,
        });
        let names = match (&k.0, numbered) {
            (Ty::Nums(..), Some(_)) => self.t.key_names(&k.0).expect("a union"),
            _ => self.names_in(k, what)?,
        };
        let stays = |n: &String| names.contains(n) == (what == "Pick");
        if let Some(own) = own {
            let Some(all) = self.t.key_names(&own.args[0]) else {
                return fail(
                    span,
                    FORM_RULE,
                    format!(
                        "the keys of {} are any strings, so there are no fields for `{what}`",
                        self.name(whole)
                    ),
                );
            };
            self.names_there(&names, &all, whole, k.1)?;
            let kept: Vec<String> = all.into_iter().filter(stays).collect();
            if kept.is_empty() {
                return self.nothing_left(what, span);
            }
            let keys = match numbered {
                Some(n) => {
                    let number = |k: &String| Value::num(k.parse().expect("a number's text"));
                    Ty::nums(n, &kept.iter().map(number).collect::<Vec<_>>())
                }
                None => Ty::Lits(self.t.lit_set(kept)),
            };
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
        let (f, ro) = self.object_fields(whole, what, span)?;
        let all: Vec<String> = f.all.iter().map(|(n, _)| n.clone()).collect();
        self.names_there(&names, &all, whole, k.1)?;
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
            Ty::Forms(all) => {
                let one = |f: &TextForm| Ty::formed(&Known::one(Value::of_form(f)));
                all.forms().iter().map(one).collect()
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
            t @ Ty::Mix(..) => {
                let mut all = vec![];
                for part in self.t.parts(t) {
                    all.extend(self.atoms(&part, span)?);
                }
                all
            }
            t => vec![t.clone()],
        })
    }

    fn parted(
        &mut self,
        (from, at): &(Ty, Span),
        (by, by_at): &(Ty, Span),
        keep: bool,
        span: Span,
    ) -> C<Ty> {
        let with = self.atoms(by, *by_at)?;
        let mut left = vec![];
        for a in self.atoms(from, *at)? {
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
            for t in self.t.parts(t.there()) {
                if t != Ty::NullLit && !all.iter().any(|(a, _)| *a == t) {
                    all.push((t, at));
                }
            }
        }
        let groups = self.by_sort(all);
        let alone = groups.len() == 1;
        let mut made = vec![];
        for (sort, own) in groups {
            made.push(match (sort, &own[..]) {
                (None, [(t, at)]) if !alone => return self.not_in_union(t, *at),
                (_, [(one, _)]) => one.clone(),
                (Some(Sort::Text), all) => self.one_text(all),
                (Some(Sort::Number(_)), all) => self.one_number(all)?,
                (Some(Sort::Flag), _) => Ty::Bool,
                (Some(Sort::Object), all) => self.objects_united(all, span)?,
                (_, all) => return self.told_apart(all),
            });
        }
        let ty = match made.pop() {
            Some(one) if alone => one,
            last => {
                made.extend(last);
                if !self.t.unlike_objects(&made) {
                    return self.beside_decimal(span);
                }
                self.t.mixed(made)
            }
        };
        Ok(ty.or(nil))
    }

    fn by_sort(&self, all: Vec<(Ty, Span)>) -> Vec<(Option<Sort>, Placed)> {
        let mut groups: Vec<(Option<Sort>, Placed)> = vec![];
        for (t, at) in all {
            let sort = self.t.sort(&t).map(Sort::class);
            match groups.iter_mut().find(|(s, _)| *s == sort) {
                Some((_, own)) => own.push((t, at)),
                None => groups.push((sort, vec![(t, at)])),
            }
        }
        groups
    }

    fn one_text(&mut self, all: &[(Ty, Span)]) -> Ty {
        let mut members: Vec<String> = vec![];
        let mut open: Vec<TextForm> = vec![];
        for (t, _) in all {
            let set = match t {
                Ty::Lits(set) => set,
                Ty::Forms(own) => {
                    open.extend(own.forms().iter().cloned());
                    continue;
                }
                _ => return Ty::Str,
            };
            let new = self.t.lits[*set].members.iter();
            let new: Vec<String> = new.filter(|m| !members.contains(m)).cloned().collect();
            members.extend(new);
        }
        if !open.is_empty() {
            open.extend(members.iter().map(|m| m.as_str().into()));
            return Ty::Forms(TextForms::listed(open));
        }
        Ty::Lits(self.t.lit_set(members))
    }

    fn one_number(&self, all: &[(Ty, Span)]) -> C<Ty> {
        let mut whole = all.iter().filter(|(t, _)| matches!(t, Ty::Num(_)));
        let Some((first, _)) = whole.next() else {
            return Ok(one_set(all));
        };
        let held =
            |t: &Ty| *t == *first || matches!(t, Ty::Nums(..)) && self.t.assignable(t, first);
        if whole.next().is_some() || !all.iter().all(|(t, _)| held(t)) {
            return self.told_apart(all);
        }
        Ok(first.clone())
    }

    fn told_apart<T>(&self, all: &[(Ty, Span)]) -> C<T> {
        let [(a, _), (b, at), ..] = all else {
            unreachable!("one type is not a union")
        };
        let (what, instead) = match self.t.sort(b) {
            Some(Sort::Number(_)) => ("numbers", "write one number type".to_owned()),
            Some(Sort::List) => (
                "lists",
                "write one list whose elements are a union, `(A | B)[]`".to_owned(),
            ),
            Some(Sort::Function) => ("functions", "write one function type".to_owned()),
            _ => ("objects of the host", "write one of them".to_owned()),
        };
        fail(
            *at,
            UNION_RULE,
            format!(
                "{} and {} are both {what}, and nothing in the program tells one from the other: {instead}, or put each in an object with a field that tells them apart, `{{ kind: \"a\"; a: A }} | {{ kind: \"b\"; b: B }}`",
                self.name(a),
                self.name(b)
            ),
        )
    }

    fn beside_decimal<T>(&self, span: Span) -> C<T> {
        fail(
            span,
            UNION_RULE,
            "a decimal and an object type are both objects, and nothing in the program tells one from the other: put the decimal in an object too, with a field that tells them apart, `{ kind: \"a\"; a: A } | { kind: \"b\"; b: decimal }`",
        )
    }

    fn not_in_union<T>(&self, t: &Ty, span: Span) -> C<T> {
        fail(
            span,
            UNION_RULE,
            format!("{} is not a part of a union", self.name(t)),
        )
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
