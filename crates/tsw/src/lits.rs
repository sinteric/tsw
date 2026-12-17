use oxc_ast::ast::{Expression, TSLiteral, TSLiteralType, TSType, TSUnionType};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{Instruction as I, ValType};

use crate::cx::Cx;
use crate::types::{LitSet, Ty};
use crate::{CompileError, Fix, R, err, err_rule};

const LONE: &str = "this string has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character";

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

impl<'s> Cx<'s> {
    pub(crate) fn lit_set(&mut self, members: Vec<String>) -> usize {
        if let Some(i) = self.lits.iter().position(|s| s.members == members) {
            return i;
        }
        self.lits.push(LitSet {
            name: None,
            members,
        });
        self.lits.len() - 1
    }

    pub(crate) fn name_lits(&mut self, t: &Ty, name: &str) {
        if let Ty::Lits(i) = t
            && self.lits[*i].name.is_none()
        {
            self.lits[*i].name = Some(name.to_owned());
        }
    }

    pub(crate) fn lits_name(&self, i: usize) -> String {
        match &self.lits[i].name {
            Some(n) => n.clone(),
            None => self.lits[i]
                .members
                .iter()
                .map(|m| format!("\"{m}\""))
                .collect::<Vec<_>>()
                .join(" | "),
        }
    }

    pub(crate) fn lits_list(&self, i: usize) -> String {
        self.lits[i]
            .members
            .iter()
            .map(|m| format!("\"{m}\""))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(crate) fn resolve_lits(&mut self, u: &TSUnionType<'_>) -> R<Option<Ty>> {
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
                        return err(s.span, LONE);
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
            return err_rule(
                u.span,
                "literals-only-union",
                "a union of string literals takes only string literals; other unions are `T | null` or tagged by `kind`",
            );
        }
        let t = Ty::Lits(self.lit_set(members));
        Ok(Some(if has_null { Ty::Null(Box::new(t)) } else { t }))
    }

    pub(crate) fn single_lit(&mut self, l: &TSLiteralType<'_>) -> R<Ty> {
        let TSLiteral::StringLiteral(s) = &l.literal else {
            return err(l.span, "this type form is not supported");
        };
        let Some(v) = s.value.as_str() else {
            return err(s.span, LONE);
        };
        Ok(Ty::Lits(self.lit_set(vec![v.to_owned()])))
    }

    pub(crate) fn lit_use(
        &mut self,
        lit: Option<&str>,
        exp: Option<&Ty>,
        span: Span,
    ) -> Option<R<Ty>> {
        let set = exp?.plain_lits()?;
        let text = lit?;
        self.lit_index(set, text)?;
        Some(self.lit_const(set, text, span))
    }

    pub(crate) fn lit_index(&self, set: usize, text: &str) -> Option<usize> {
        self.lits[set].members.iter().position(|m| m == text)
    }

    pub(crate) fn unknown_lit<T>(&self, set: usize, text: &str, span: Span) -> R<T> {
        let best = self.lits[set]
            .members
            .iter()
            .min_by_key(|m| distance(text, m))
            .cloned()
            .unwrap_or_default();
        Err(CompileError {
            msg: format!(
                "\"{text}\" is not one of {}: {}",
                self.lits_name(set),
                self.lits_list(set)
            ),
            col: span.start as usize + 1,
            fix: Some(Box::new(Fix {
                start: span.start as usize,
                end: span.end as usize,
                line: 0,
                col: 0,
                text: format!("\"{best}\""),
            })),
            rule: Some("known-literal"),
            ..CompileError::default()
        })
    }

    pub(crate) fn lit_const(&mut self, set: usize, text: &str, span: Span) -> R<Ty> {
        let Some(k) = self.lit_index(set, text) else {
            return self.unknown_lit(set, text, span);
        };
        self.e(I::I32Const(k as i32));
        Ok(Ty::Lits(set))
    }

    pub(crate) fn lits_fit(&self, from: usize, to: usize) -> bool {
        from == to
            || self.lits[from]
                .members
                .iter()
                .all(|m| self.lits[to].members.contains(m))
    }

    pub(crate) fn lits_extra(&self, from: usize, to: usize) -> Option<String> {
        self.lits[from]
            .members
            .iter()
            .find(|m| !self.lits[to].members.contains(m))
            .cloned()
    }

    fn pick(&mut self, values: &[i32]) {
        if values.iter().enumerate().all(|(k, v)| *v == k as i32) {
            return;
        }
        let x = self.tmp(ValType::I32);
        self.e(I::LocalSet(x));
        self.e(I::I32Const(values[0]));
        for (k, v) in values.iter().enumerate().skip(1) {
            self.e(I::I32Const(*v));
            self.e(I::LocalGet(x));
            self.e(I::I32Const(k as i32));
            self.e(I::I32Ne);
            self.e(I::Select);
        }
    }

    pub(crate) fn remap(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let values: Vec<i32> = self.lits[from]
            .members
            .clone()
            .iter()
            .map(|m| self.lit_index(to, m).map_or(-1, |k| k as i32))
            .collect();
        self.pick(&values);
    }

    pub(crate) fn leaves_set(&mut self, e: &'s Expression<'s>, set: usize) -> R<bool> {
        Ok(match crate::syntax::unparen(e) {
            Expression::StringLiteral(s) => self
                .lit_index(set, s.value.as_str().unwrap_or(""))
                .is_none(),
            Expression::NullLiteral(_) => false,
            e => match self.expr_type_of_code(e)?.value() {
                Ty::Lits(b) => !self.lits_fit(b, set),
                Ty::Null(t) => match *t {
                    Ty::Lits(b) => !self.lits_fit(b, set),
                    t => t == Ty::Str,
                },
                t => t == Ty::Str,
            },
        })
    }

    pub(crate) fn widen(&mut self, set: usize) {
        let members = self.lits[set].members.clone();
        let ptrs: Vec<i32> = members.iter().map(|m| self.intern(m)).collect();
        if ptrs.len() == 1 {
            self.e(I::Drop);
            self.e(I::I32Const(ptrs[0]));
            return;
        }
        let x = self.tmp(ValType::I32);
        self.e(I::LocalSet(x));
        self.e(I::I32Const(ptrs[0]));
        for (k, p) in ptrs.iter().enumerate().skip(1) {
            self.e(I::I32Const(*p));
            self.e(I::LocalGet(x));
            self.e(I::I32Const(k as i32));
            self.e(I::I32Ne);
            self.e(I::Select);
        }
    }

    pub(crate) fn both_lits(&mut self, a: usize, b: usize, span: Span) -> R<usize> {
        if self.lits_fit(b, a) {
            self.remap(b, a);
            return Ok(a);
        }
        let shared = self.lits[a]
            .members
            .iter()
            .any(|m| self.lits[b].members.contains(m));
        if !shared {
            return err_rule(
                span,
                "known-literal",
                format!(
                    "{} and {} share no literal, so this test is always the same",
                    self.lits_name(a),
                    self.lits_name(b)
                ),
            );
        }
        let mut all = self.lits[a].members.clone();
        for m in &self.lits[b].members {
            if !all.contains(m) {
                all.push(m.clone());
            }
        }
        let u = self.lit_set(all);
        self.remap(b, u);
        let r = self.tmp(ValType::I32);
        self.e(I::LocalSet(r));
        self.remap(a, u);
        self.e(I::LocalGet(r));
        Ok(u)
    }

    pub(crate) fn lit_case(
        &self,
        set: usize,
        t: &oxc_ast::ast::Expression<'_>,
        seen: &[usize],
    ) -> R<usize> {
        let oxc_ast::ast::Expression::StringLiteral(s) = crate::syntax::unparen(t) else {
            return err(t.span(), "a case of a string union is one of its literals");
        };
        let text = s.value.as_str().unwrap_or("");
        match self.lit_index(set, text) {
            Some(k) if seen.contains(&k) => err(t.span(), "this case appears twice"),
            Some(k) => Ok(k),
            None => self.unknown_lit(set, text, s.span),
        }
    }

    pub(crate) fn lits_crossing(&self, set: usize, span: Span) -> R<()> {
        if self.lits[set].name.is_some() {
            return Ok(());
        }
        let ms: Vec<String> = self.lits[set]
            .members
            .iter()
            .map(|m| format!("\"{m}\""))
            .collect();
        err_rule(
            span,
            "name-unions-across",
            format!(
                "a string union crosses to the host as an enum, and an enum needs a name: `type Name = {}`",
                ms.join(" | ")
            ),
        )
    }
}

impl Cx<'_> {
    pub(crate) fn lits_mismatch(&self, got: &Ty, want: &Ty, span: Span) -> Option<CompileError> {
        let msg = match (got, want.plain_lits()) {
            (Ty::Lits(a), Some(b)) => {
                let extra = self.lits_extra(*a, b)?;
                format!(
                    "expected {}, got {} ({} has \"{extra}\", which {} does not)",
                    self.ty_name(want),
                    self.ty_name(got),
                    self.lits_name(*a),
                    self.lits_name(b)
                )
            }
            (Ty::Str, Some(b)) => {
                let text = self
                    .src
                    .get(span.start as usize..span.end as usize)
                    .filter(|t| t.len() <= 24 && !t.contains(char::is_whitespace))
                    .unwrap_or("s");
                format!(
                    "expected {}, got string (a string is not a {}: compare it with each literal, `{text} === \"{}\"`, and return the literal)",
                    self.ty_name(want),
                    self.lits_name(b),
                    self.lits[b].members[0]
                )
            }
            _ => return None,
        };
        Some(CompileError {
            msg,
            col: span.start as usize + 1,
            rule: Some("known-literal"),
            ..CompileError::default()
        })
    }
}
