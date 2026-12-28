use oxc_span::Span;

use crate::ir::{Expr, FuncId, Kind, Stmt, StmtKind, Target};
use crate::types::{Ro, Ty};

use super::assign::after;
use super::{C, Check, fail};

const OWN: &str = "toString";
const RULE: &str = "template-scalars";

impl Check<'_> {
    pub(crate) fn object_text(&mut self, x: Expr, at: Span) -> C<Expr> {
        if self.t.error_class(&x.ty).is_some() {
            return self.error_text(x, at);
        }
        let class = self.t.class_of(&x.ty);
        if let Some(func) = class.and_then(|c| Some(self.t.class_method(c, OWN)?.func)) {
            self.private_ok(&x.ty, OWN, at)?;
            self.gives_text(func, at)?;
            self.read_method((func, "`toString`"), &x.ty, at)?;
            return Ok(own_call(func, x));
        }
        if let Some(k) = self.asked_method(&x.ty, OWN, at) {
            let sig = &self.t.fns[k];
            if !sig.params.is_empty() || sig.asy || sig.ret != Ty::Str {
                return self.no_words(at);
            }
            let func = self.through(&x.ty, OWN, at)?;
            if x.ty.readonly() {
                self.read_through((func, &x.ty), at)?;
            }
            return Ok(own_call(func, x));
        }
        fail(
            at,
            RULE,
            format!(
                "a string, a number, a decimal, a boolean, an error or an object with a method `toString(): string` can be written as text, not {}: write a field of it",
                self.name(&x.ty)
            ),
        )
    }

    pub(crate) fn mixed_text(&mut self, x: Expr, at: Span) -> C<Expr> {
        let parts = self.t.parts(&x.ty);
        let (rest, own): (Vec<Ty>, Vec<Ty>) = parts.into_iter().partition(|t| self.t.written(t));
        let shown = |t: &Ty| {
            let error = self.t.error_class(t).is_some();
            error || self.has_own_text(t) || self.dated(t).is_some()
        };
        let [object] = &own[..] else {
            return self.one_part_first(&x.ty, at);
        };
        if !shown(object) {
            return self.one_part_first(&x.ty, at);
        }
        let (ty, span) = (x.ty.clone(), x.span);
        let id = self.new_local(ty.clone());
        let first = Stmt {
            kind: StmtKind::Let(id, x),
            span,
        };
        let whole = || Box::new(Expr::new(Kind::Local(id), ty.clone(), span));
        let is = Expr::new(Kind::Is(whole(), object.clone()), Ty::Bool, span);
        let object = Expr::new(Kind::Narrow(whole(), false), object.clone(), span);
        let object = self.as_text(object, at)?;
        let rest = Expr::new(Kind::Narrow(whole(), false), self.t.mixed(rest), span);
        let rest = self.string_of(rest)?;
        let text = Expr::new(Kind::Pick(Box::new([is, object, rest])), Ty::Str, span);
        Ok(after(vec![first], Some(text), span))
    }

    pub(crate) fn has_text(&mut self, t: &Ty, at: Span) -> bool {
        self.t.written(t)
            || self.t.error_class(t).is_some()
            || self.dated(t).is_some()
            || self.has_own_text(t)
            || self.asked_method(t, OWN, at).is_some()
    }

    pub(crate) fn has_own_text(&self, t: &Ty) -> bool {
        let class = self.t.class_of(t);
        self.t.error_class(t).is_none()
            && class.is_some_and(|c| self.t.class_method(c, OWN).is_some())
    }

    fn error_text(&mut self, x: Expr, at: Span) -> C<Expr> {
        let own = self.own_texts(&x.ty);
        for (_, func) in &own {
            self.gives_text(*func, at)?;
            self.read_method((*func, "`toString`"), &x.ty, at)?;
        }
        if own.is_empty() {
            return Ok(plain_text(x));
        }
        let (ty, span) = (x.ty.clone(), x.span);
        let id = self.new_local(ty.clone());
        let first = Stmt {
            kind: StmtKind::Let(id, x),
            span,
        };
        let again = || Expr::new(Kind::Local(id), ty.clone(), span);
        let text = self.text_by_class(&own, &again);
        Ok(after(vec![first], Some(text), span))
    }

    pub(crate) fn own_texts(&self, error: &Ty) -> Vec<(usize, FuncId)> {
        let Some(class) = self.t.error_class(error) else {
            return vec![];
        };
        if let Some(m) = self.t.class_method(class, OWN) {
            return vec![(class, m.func)];
        }
        let own = |c: usize| {
            let mut all = self.t.classes[c].methods.iter();
            all.find(|m| m.name == OWN).map(|m| (c, m.func))
        };
        let all = 0..self.t.classes.len();
        all.filter(|c| self.t.derives(*c, class))
            .filter_map(own)
            .collect()
    }

    pub(crate) fn text_by_class(&self, own: &[(usize, FuncId)], again: &dyn Fn() -> Expr) -> Expr {
        own.iter()
            .fold(plain_text(again()), |other, (class, func)| {
                let (one, span) = (again(), other.span);
                if self.t.class_of(&one.ty) == Some(*class) {
                    return own_call(*func, one);
                }
                let is = Expr::new(Kind::IsA(Box::new(again()), *class), Ty::Bool, span);
                let me = Ty::Struct(self.t.classes[*class].st, Ro::Mut);
                let me = Expr::new(Kind::Narrow(Box::new(one), false), me, span);
                let parts = [is, own_call(*func, me), other];
                Expr::new(Kind::Pick(Box::new(parts)), Ty::Str, span)
            })
    }

    fn gives_text(&mut self, func: FuncId, at: Span) -> C<()> {
        let gives = self.result_of(Target::Func(func))?;
        let sig = self.target_sig(Target::Func(func));
        if sig.params.is_empty() && !sig.asy && gives.ty == Ty::Str {
            return Ok(());
        }
        self.no_words(at)
    }

    fn no_words<T>(&self, at: Span) -> C<T> {
        fail(
            at,
            RULE,
            "the text of an object is what its `toString(): string` gives, and this one takes values or gives another type: call the method that gives the text here",
        )
    }
}

fn plain_text(x: Expr) -> Expr {
    let span = x.span;
    Expr::new(Kind::ErrorText(Box::new(x)), Ty::Str, span)
}

fn own_call(func: FuncId, x: Expr) -> Expr {
    let span = x.span;
    Expr::new(Kind::Call(func, vec![x]), Ty::Str, span)
}
