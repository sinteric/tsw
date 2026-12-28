use oxc_ast::ast::{BinaryExpression, CallExpression, Expression, UnaryExpression, UnaryOperator};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::mixes::{Sort, unfolded};
use crate::syntax::unparen;
use crate::types::{Nil, Ty};
use crate::typetab::Types;

use super::calls::takes;
use super::chain::is_equal;
use super::cond::Test;
use super::flow::{Fact, Flow};
use super::{C, Check, fail};

pub(crate) const WORDS: [&str; 8] = [
    "string",
    "number",
    "bigint",
    "boolean",
    "symbol",
    "undefined",
    "object",
    "function",
];

pub(crate) fn typeof_on<'s>(e: &'s Expression<'s>) -> Option<&'s Expression<'s>> {
    match unparen(e) {
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::Typeof => Some(&u.argument),
        _ => None,
    }
}

impl Types {
    fn word(&self, t: &Ty) -> &'static str {
        self.sort(t).map_or("object", Sort::typeof_text)
    }

    pub(crate) fn words(&self, t: &Ty) -> Vec<&'static str> {
        let t = &unfolded(t);
        let mut all: Vec<&str> = self.parts(t.there()).iter().map(|t| self.word(t)).collect();
        if matches!(t, Ty::Never | Ty::NullLit) {
            all.clear();
        }
        all.extend(t.nil().map(none_word));
        let mut seen = vec![];
        for w in all {
            if !seen.contains(&w) {
                seen.push(w);
            }
        }
        seen
    }

    pub(crate) fn with_words(&self, t: &Ty, words: &[&str], kept: bool) -> Ty {
        let t = &unfolded(t);
        let none = t.nil().map(none_word);
        self.only(t, &|part| match part {
            Some(t @ Ty::Param(p)) if self.made_object(*p) => {
                (words.contains(&"object") == kept).then(|| t.clone())
            }
            Some(t @ Ty::Param(_)) => Some(match words {
                [word] if kept => typeof_part(word).unwrap_or_else(|| t.clone()),
                _ => t.clone(),
            }),
            Some(t) => (words.contains(&self.word(t)) == kept).then(|| t.clone()),
            None => none
                .is_some_and(|w| words.contains(&w) == kept)
                .then_some(Ty::NullLit),
        })
    }

    fn lists(&self, t: &Ty, kept: bool) -> Ty {
        let listed = self
            .parts(t.there())
            .iter()
            .any(|t| self.sort(t) == Some(Sort::List));
        self.only(t, &|part| {
            if let Some(t @ Ty::Param(p)) = part {
                let may = !listed && !self.made_object(*p);
                return (!kept || may).then(|| t.clone());
            }
            let list = part.is_some_and(|t| self.sort(t) == Some(Sort::List));
            (list == kept).then(|| part.cloned().unwrap_or(Ty::NullLit))
        })
    }
}

fn typeof_part(word: &str) -> Option<Ty> {
    match word {
        "string" => Some(Ty::Str),
        "number" => Some(Ty::F64),
        "boolean" => Some(Ty::Bool),
        _ => None,
    }
}

pub(crate) fn none_word(n: Nil) -> &'static str {
    match n {
        Nil::Missing => "undefined",
        _ => "object",
    }
}

impl<'s> Check<'s> {
    pub(crate) fn typeof_value(&mut self, u: &'s UnaryExpression<'s>) -> C<Expr> {
        let (x, ty) = self.typeof_arg(&u.argument)?;
        if x.ty.nil() == Some(Nil::Either) {
            return self.either_nothing(&x.ty, u.span);
        }
        let x = Expr { ty, ..x };
        let set = self.t.lit_set(WORDS.map(str::to_owned).to_vec());
        Ok(Expr::new(Kind::TypeOf(Box::new(x)), Ty::Lits(set), u.span))
    }

    pub(crate) fn typeof_arg(&mut self, e: &'s Expression<'s>) -> C<(Expr, Ty)> {
        let x = self.expr(e, None)?;
        let own = x.ty.clone();
        let x = self.apparent(x);
        match x.ty {
            _ if self.holds_nothing(&x.ty) => fail(e.span(), "void-is-not-a-value", "void value"),
            _ => Ok((x, own)),
        }
    }

    pub(crate) fn same_part(&self, mine: &Fact, theirs: &Fact) -> Fact {
        if theirs.ty.nil().is_some() || matches!(theirs.ty, Ty::Mix(..)) {
            return mine.clone();
        }
        match self.part_taking_fact(theirs, mine.ty.there()) {
            Some(part) => {
                let known = self.values(theirs).filter(|_| part.compared());
                let known = known.filter(|k| !self.every_value(&part, k));
                Fact::new(part, known)
            }
            None => mine.clone(),
        }
    }

    pub(crate) fn other_part(&self, mine: &Fact, theirs: &Fact) -> Option<Fact> {
        let gone = self.values(theirs)?;
        if gone.single().is_none() || theirs.ty.nil().is_some() {
            return None;
        }
        let whole = |t: &Ty| {
            let all = self.values(&Fact::bare(t.clone()));
            all.is_some_and(|k| k.vals == gone.vals)
        };
        let left = self.t.only(&mine.ty, &|part| match part {
            Some(t) => (!whole(t)).then(|| t.clone()),
            None => Some(Ty::NullLit),
        });
        (left != mine.ty).then(|| Fact::bare(left))
    }

    fn either_nothing<T>(&self, t: &Ty, span: Span) -> C<T> {
        fail(
            span,
            super::equal::MISSING,
            format!(
                "`typeof` gives \"object\" for `null` and \"undefined\" for what is missing, and {} may be either: test it with `== null` first",
                self.name(t)
            ),
        )
    }

    pub(crate) fn typeof_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Option<Test>> {
        let (on, word) = match (typeof_on(&b.left), typeof_on(&b.right)) {
            (Some(on), None) => (on, &b.right),
            (None, Some(on)) => (on, &b.left),
            _ => return Ok(None),
        };
        let Expression::StringLiteral(word) = unparen(word) else {
            return Ok(None);
        };
        let (x, own) = self.typeof_arg(on)?;
        let word = word.value.as_str().unwrap_or("");
        if x.ty.nil() == Some(Nil::Either) && matches!(word, "object" | "undefined") {
            return self.either_nothing(&x.ty, b.span);
        }
        let is = self.t.with_words(&x.ty, &[word], true);
        let not = self.t.with_words(&x.ty, &[word], false);
        if is == Ty::Never || not == Ty::Never {
            self.same_word(&x, word, b.span)?;
        }
        let not = self.t.left_of(&own, not);
        self.kind_test(on, x, (is, not), is_equal(b.operator), b.span)
            .map(Some)
    }

    fn same_word(&self, x: &Expr, word: &str, span: Span) -> C<()> {
        if self.in_instance() {
            return Ok(());
        }
        let words = self.t.words(&x.ty).into_iter();
        let words: Vec<String> = words.map(|w| format!("\"{w}\"")).collect();
        fail(
            span,
            "known-literal",
            format!(
                "`typeof` gives {} for {}, so this test for \"{word}\" is always the same",
                words.join(" or "),
                self.name(&x.ty)
            ),
        )
    }

    pub(crate) fn learn_kind(
        &mut self,
        flow: &mut Flow,
        on: &'s Expression<'s>,
        whole: &Fact,
        ty: &Ty,
    ) -> C<()> {
        if ty.nil().is_none() {
            self.learn_chain(flow, on);
        }
        let cut = self.cut_chain(on).is_some() && ty.nil().is_some();
        if let Some(p) = &self.path_of(on)?
            && *ty != whole.ty
            && !cut
        {
            let known = whole.known.clone().filter(|_| *ty == *whole.ty.there());
            self.end_at_never(flow, ty);
            flow.learn(p, Fact::new(ty.clone(), known));
        }
        Ok(())
    }

    pub(crate) fn kind_test(
        &mut self,
        on: &'s Expression<'s>,
        x: Expr,
        (is, not): (Ty, Ty),
        equal: bool,
        span: Span,
    ) -> C<Test> {
        let whole = Fact::of(&x);
        let vague = self.unknown_whole(&whole);
        let (mut yes, mut no) = (self.fr().flow.clone(), self.fr().flow.clone());
        self.learn_kind(&mut yes, on, &whole, &is)?;
        if !vague {
            self.learn_kind(&mut no, on, &whole, &not)?;
        }
        let only_nothing = is == x.ty && not != Ty::Never;
        let is = if only_nothing { Ty::NullLit } else { is };
        let kind = Kind::Is(Box::new(x), is);
        let mut x = Expr::new(kind, Ty::Bool, span);
        if !equal {
            x = Expr::new(Kind::Not(Box::new(x)), Ty::Bool, span);
            std::mem::swap(&mut yes, &mut no);
        }
        Ok(Test { x, yes, no })
    }

    pub(crate) fn is_list_test(&mut self, c: &'s CallExpression<'s>) -> C<bool> {
        let Expression::StaticMemberExpression(m) = &c.callee else {
            return Ok(false);
        };
        let Expression::Identifier(id) = &m.object else {
            return Ok(false);
        };
        Ok(m.property.name == "isArray" && self.is_array(id)?)
    }

    pub(crate) fn list_test(&mut self, c: &'s CallExpression<'s>) -> C<Test> {
        let on = match &c.arguments[..] {
            [on] => on.as_expression(),
            _ => None,
        };
        let Some(on) = on else {
            return takes(c.span, "`Array.isArray`", 1);
        };
        let (x, own) = self.typeof_arg(on)?;
        let (is, not) = (self.t.lists(&x.ty, true), self.t.lists(&x.ty, false));
        if (is == Ty::Never || not == Ty::Never) && !self.in_instance() {
            return fail(
                c.span,
                "known-literal",
                format!(
                    "this is {}, so `Array.isArray` always gives the same answer",
                    self.name(&x.ty)
                ),
            );
        }
        let not = self.t.left_of(&own, not);
        self.kind_test(on, x, (is, not), true, c.span)
    }
}
