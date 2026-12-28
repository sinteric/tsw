use oxc_ast::ast::{Expression, NumericLiteral, StringLiteral};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::known::{Known, Value};
use crate::syntax::{float_text, int_text, unparen};
use crate::types::{Num, Ty};

use super::flow::Fact;
use super::resolve::LONE;
use super::widen::mixed;
use super::{C, Check, fail, fail_fix};

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

fn wants_dec(exp: Option<&Ty>) -> bool {
    match exp {
        Some(Ty::Null(t, _)) => **t == Ty::Dec,
        t => t == Some(&Ty::Dec),
    }
}

fn place(exp: Option<&Ty>) -> Option<Num> {
    match exp {
        Some(Ty::Null(t, _)) => t.num(),
        t => t.and_then(Ty::num),
    }
}

fn plain_read(x: &Expr) -> bool {
    match &x.kind {
        Kind::Local(_) | Kind::Str(_) | Kind::Lit(_) => !matches!(x.ty, Ty::Null(..)),
        Kind::Narrow(from, false) => matches!(from.kind, Kind::Local(_)),
        _ => false,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn number(
        &self,
        n: &'s NumericLiteral<'s>,
        exp: Option<&Ty>,
        neg: bool,
        span: Span,
    ) -> C<Expr> {
        if wants_dec(exp) {
            return self.dec_number(span);
        }
        let raw = n.raw.as_ref().map_or("", oxc_ast::ast::Str::as_str);
        let float = float_text(raw);
        let k = match place(exp) {
            Some(k) if k.is_float() || !float => k,
            _ if float => Num::F64,
            _ => Num::I64,
        };
        let shown = if neg {
            format!("-{raw}")
        } else {
            raw.to_owned()
        };
        if k.is_float() {
            let v = if neg { -n.value } else { n.value };
            if k == Num::F32 && (v as f32).is_infinite() {
                return fail(
                    span,
                    "number-in-range",
                    format!("{shown} does not fit in an f32, whose largest value is 3.4028235e38"),
                );
            }
            let known = Some(Known::one(Value::num(v)));
            return Ok(Expr::new(Kind::Float(v), Ty::Num(k), span).with(known));
        }
        let name = k.name();
        let a = if name.starts_with('u') { "a" } else { "an" };
        let v = int_text(raw)
            .map(i128::from)
            .map(|m| if neg { -m } else { m });
        let edge = match v {
            Some(v) if (k.min()..=k.max()).contains(&v) => {
                let known = Some(Known::one(Value::num(v as f64)));
                let x = Expr::new(Kind::Int(v), Ty::Num(k), span).with(known);
                return Ok(Expr {
                    loose: place(exp).is_none(),
                    ..x
                });
            }
            Some(v) if v < k.min() => format!("smallest value is {}", k.min()),
            _ => format!("largest value is {}", k.max()),
        };
        fail(
            span,
            "number-in-range",
            format!("{shown} does not fit in {a} {name}, whose {edge}"),
        )
    }

    pub(crate) fn text_lit(&self, s: &'s StringLiteral<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(set) = exp.and_then(Ty::plain_lits) {
            return self.lit_const(set, s.value.as_str().unwrap_or(""), s.span);
        }
        self.string(s.value.as_str(), s.span)
    }

    pub(crate) fn string(&self, text: Option<&str>, span: Span) -> C<Expr> {
        match text {
            Some(t) => {
                Ok(Expr::new(Kind::Str(t.to_owned()), Ty::Str, span).with(Some(Known::text(t))))
            }
            None => fail(span, "whole-characters", LONE),
        }
    }

    pub(crate) fn fits_lits(&self, f: &Fact, want: &Ty) -> Option<usize> {
        let set = want.plain_lits()?;
        let from = match &f.ty {
            Ty::Null(t, n) if want.nil().is_some_and(|m| n.fits(m)) => t,
            t => t,
        };
        if !matches!(from, Ty::Str | Ty::Lits(_)) {
            return None;
        }
        let all = self.values(f)?.vals.iter().all(|v| match v {
            Value::Str(s) => self.t.lit_index(set, s).is_some(),
            _ => false,
        });
        all.then_some(set)
    }

    pub(crate) fn fits_nums(&self, f: &Fact, want: &Ty) -> bool {
        let Ty::Nums(m, vals) = want.there() else {
            return false;
        };
        let nil =
            f.ty.nil()
                .is_none_or(|n| want.nil().is_some_and(|m| n.fits(m)));
        let base = f.ty.there().num().is_some_and(|n| mixed(n, *m) == Some(*m));
        let all = |k: &Known| !k.is_empty() && k.vals.iter().all(|v| vals.contains(v));
        nil && base && f.known.as_ref().is_some_and(all)
    }

    fn form_mismatch(&self, got: &Ty, known: Option<&Known>, want: &Ty, span: Span) -> String {
        let all = self.values(&Fact::bare(want.there().clone()));
        let never = known.zip(all).is_some_and(|(k, all)| !k.meets(&all));
        let example = match never {
            true => String::new(),
            false => format!(
                ": where the text has that form, say so with `{} as {}`, which stops the program at that line when it does not",
                self.text(span),
                self.name(want.there())
            ),
        };
        format!(
            "expected {}, got {}{example}",
            self.name(want),
            self.held_name(got, known)
        )
    }

    pub(crate) fn as_lits(&self, x: Expr, want: Option<&Ty>) -> Expr {
        let Some(set) = want.and_then(|t| self.fits_lits(&Fact::of(&x), t)) else {
            return x;
        };
        let known = self.values(&Fact::of(&x));
        let ty = match x.ty {
            Ty::Null(_, n) => Ty::Lits(set).or(Some(n)),
            _ => Ty::Lits(set),
        };
        let single = match known.as_ref().map(|k| &k.vals[..]) {
            Some([Value::Str(s)])
                if x.ty != ty && plain_read(&x) && !matches!(x.ty, Ty::Null(..)) =>
            {
                self.t.lit_index(set, s)
            }
            _ => None,
        };
        let span = x.span;
        let kind = match single {
            Some(k) => Kind::Lit(k),
            None if x.ty == ty => return x,
            None => Kind::Fit(Box::new(x)),
        };
        Expr::new(kind, ty, span).with(known)
    }

    pub(crate) fn lit_const(&self, set: usize, text: &str, span: Span) -> C<Expr> {
        match self.t.lit_index(set, text) {
            Some(k) => {
                let known = Known::of(vec![Value::Str(text.into())], false);
                Ok(Expr::new(Kind::Lit(k), Ty::Lits(set), span).with(Some(known)))
            }
            None => self.unknown_lit(set, text, span),
        }
    }

    fn unknown_lit<T>(&self, set: usize, text: &str, span: Span) -> C<T> {
        let best = self.t.lits[set]
            .members
            .iter()
            .min_by_key(|m| distance(text, m))
            .map_or("", String::as_str);
        fail_fix(
            span,
            "known-literal",
            format!(
                "\"{text}\" is not one of {}: {}",
                self.t.lits_name(set),
                self.t.lits_list(set)
            ),
            Some((span, format!("\"{best}\""))),
        )
    }

    fn held_name(&self, t: &Ty, known: Option<&Known>) -> String {
        match known.filter(|k| !k.is_empty()) {
            Some(k) if t.nil().is_none() => k.shown(" | "),
            _ => self.name(&t.clone().held_to(known)),
        }
    }

    pub(crate) fn lits_mismatch(
        &self,
        got: &Ty,
        known: Option<&Known>,
        want: &Ty,
        span: Span,
    ) -> C<()> {
        let msg = match (got, want.plain_lits()) {
            (Ty::Lits(a), Some(b)) => {
                let Some(extra) = self.t.lits_extra(*a, b) else {
                    return Ok(());
                };
                format!(
                    "expected {}, got {} ({} has \"{extra}\", which {} does not)",
                    self.name(want),
                    self.name(got),
                    self.t.lits_name(*a),
                    self.t.lits_name(b)
                )
            }
            (Ty::Str, Some(b)) => {
                let text = Some(self.text(span))
                    .filter(|t| t.len() <= 24 && !t.contains(char::is_whitespace))
                    .unwrap_or("s");
                format!(
                    "expected {}, got string (a string is not a {}: compare it with each literal, `{text} === \"{}\"`, and return the literal)",
                    self.name(want),
                    self.t.lits_name(b),
                    self.t.lits[b].members[0]
                )
            }
            (t, _) if t.there().num().is_some() && matches!(want.there(), Ty::Nums(..)) => format!(
                "expected {}, got {}: compare it with each of them first, or write one of them",
                self.name(want),
                self.held_name(t, known)
            ),
            (t, _) if matches!((t, want.there()), (Ty::Str | Ty::Lits(_), Ty::Forms(_))) => {
                self.form_mismatch(got, known, want, span)
            }
            _ => return Ok(()),
        };
        fail(span, "known-literal", msg)
    }

    pub(crate) fn both_lits(&mut self, a: usize, b: usize) -> Ty {
        if self.t.lits_fit(b, a) {
            return Ty::Lits(a);
        }
        let mut all = self.t.lits[a].members.clone();
        for m in &self.t.lits[b].members {
            if !all.contains(m) {
                all.push(m.clone());
            }
        }
        Ty::Lits(self.t.lit_set(all))
    }

    pub(crate) fn is_member(&self, (set, members): (usize, &[usize]), t: &Expression<'_>) -> bool {
        let Expression::StringLiteral(s) = unparen(t) else {
            return true;
        };
        let at = self.t.lit_index(set, s.value.as_str().unwrap_or(""));
        at.is_some_and(|k| members.contains(&k))
    }

    pub(crate) fn lit_case(
        &self,
        (set, members): (usize, &[usize]),
        t: &'s Expression<'s>,
        seen: &[usize],
    ) -> C<usize> {
        let Expression::StringLiteral(s) = unparen(t) else {
            return fail(
                t.span(),
                "case-forms",
                "a case of a string union is one of its literals",
            );
        };
        let text = s.value.as_str().unwrap_or("");
        match self.t.lit_index(set, text) {
            Some(k) if seen.contains(&k) => {
                fail(t.span(), "one-definition", "this case appears twice")
            }
            Some(k) if !members.contains(&k) => fail(
                t.span(),
                "known-literal",
                format!("this is never \"{text}\" here, so this case never runs"),
            ),
            Some(k) => Ok(k),
            None => self.unknown_lit(set, text, s.span),
        }
    }
}
