use oxc_span::Span;

use crate::ir::{Expr, Kind, Lib, Target};
use crate::library::{LIST_SURE as SURE, LIST_TOLD as TOLD};
use crate::mixes::unfolded;
use crate::types::{Nil, Seal, Ty};
use crate::typetab::Types;

use super::flow::Fact;
use super::{C, Check, fail};

fn any_list() -> Ty {
    Ty::Array(Box::new(Ty::Unknown), Seal::Read, None)
}

impl Types {
    pub(crate) fn told_list(&self, from: &Ty, to: &Ty) -> Option<Ty> {
        let Ty::Array(el, ..) = to.there() else {
            return None;
        };
        let from = unfolded(from);
        let listed = |t: &Ty| matches!(t, Ty::Array(own, ..) if **own == Ty::Unknown);
        let nil = |n: Nil| from.nil().is_some_and(|m| n.fits(m));
        let told = **el != Ty::Unknown
            && to.nil().is_none_or(nil)
            && self.parts(from.there()).iter().any(listed)
            && (self.castable(&Ty::Unknown, el) || self.told_list(&Ty::Unknown, el).is_some());
        told.then(|| el.deep())
    }
}

impl<'s> Check<'s> {
    pub(crate) fn makes_told_list(&mut self, from: &Ty, to: &Ty, span: Span) -> C<()> {
        if let Some(el) = self.t.told_list(from, to) {
            for name in [TOLD, SURE] {
                self.inst_fn(name, vec![el.clone()], span)?;
            }
        }
        Ok(())
    }

    pub(crate) fn is_told(&self, from: &Ty, to: &Ty) -> bool {
        self.t.told_list(from, to).is_some()
    }

    pub(crate) fn kept_lists(&mut self, x: Expr, el: Ty) -> C<Expr> {
        let to = match &x.ty {
            Ty::Array(..) => Ty::arr(el),
            _ => el.or_null(),
        };
        self.makes_told_list(&x.ty, &to, x.span)?;
        let span = x.span;
        Ok(self.cast_to(x, &to, span))
    }

    fn told_call(&self, name: &'static str, x: Expr, el: &Ty) -> Expr {
        let made = self.fn_insts.get(&(name, vec![el.clone()]));
        let Some(Target::Func(f)) = made else {
            unreachable!("a list is told only by a type that was asked for")
        };
        let gives = match name {
            TOLD => Ty::Array(Box::new(el.clone()), Seal::Read, None).or_null(),
            _ => Ty::Void,
        };
        let span = x.span;
        let list = match &x.ty {
            Ty::Array(..) => Kind::Fit(Box::new(x)),
            _ => Kind::Narrow(Box::new(x), true),
        };
        let list = Expr::new(list, any_list().or_null(), span);
        Expr::new(Kind::Call(*f, vec![list]), gives, span)
    }

    pub(crate) fn as_told(&self, x: Expr, el: &Ty, to: &Ty) -> Expr {
        let span = x.span;
        let made = self.told_call(TOLD, x, el);
        match to.nil() {
            Some(_) => Expr {
                ty: to.clone(),
                ..made
            },
            None => Expr::new(Kind::NotNull(Box::new(made)), to.clone(), span),
        }
    }

    pub(crate) fn surely_told(&self, x: Expr, el: &Ty) -> Expr {
        self.told_call(SURE, x, el)
    }

    pub(crate) fn told_from<'x>(&self, x: &'x Expr) -> Option<&'x Expr> {
        let call = match &x.kind {
            Kind::NotNull(call) => call,
            _ => x,
        };
        match &call.kind {
            Kind::Call(f, args) => {
                let Ty::Array(el, ..) = x.ty.there() else {
                    return None;
                };
                let made = self.fn_insts.get(&(TOLD, vec![el.deep()]));
                args.first().filter(|_| made == Some(&Target::Func(*f)))
            }
            _ => None,
        }
    }

    pub(crate) fn as_it_was(&self, x: Expr) -> Expr {
        if self.told_from(&x).is_none() {
            return x;
        }
        let (kind, there) = match x.kind {
            Kind::NotNull(call) => (call.kind, true),
            kind => (kind, false),
        };
        let Kind::Call(_, mut args) = kind else {
            unreachable!("a told list is made by a call")
        };
        let from = args.remove(0);
        match there {
            true => Expr::new(Kind::NotNull(Box::new(from)), any_list(), x.span),
            false => from,
        }
    }

    pub(crate) fn not_told(&self, x: &Expr) -> C<()> {
        if self.told_from(x).is_none() {
            return Ok(());
        }
        let text = self.text(x.span);
        fail(
            x.span,
            "new-is-never-the-same",
            format!(
                "`{text}` comes from an `unknown`, so reading it as `{}` makes a new list, which is never the same as another one: compare what is in it",
                self.name(&x.ty)
            ),
        )
    }

    pub(crate) fn told_length(&self, on: Expr) -> Expr {
        let span = on.span;
        Expr::new(
            Kind::Lib(Lib::Length, vec![self.as_it_was(on)]),
            Ty::I64,
            span,
        )
    }

    pub(crate) fn told_at(&self, on: Expr, at: Expr, span: Span) -> Expr {
        let Ty::Array(el, ..) = on.ty.clone() else {
            unreachable!("a told list is a list")
        };
        let list = Box::new(self.as_it_was(on));
        let any = Fact::element(&any_list()).or_null().ty;
        let any = Expr::new(Kind::Index(list, Box::new(at)), any, span);
        self.cast_to(any, &el.or_null(), span)
    }

    pub(crate) fn cast_to(&self, x: Expr, want: &Ty, span: Span) -> Expr {
        let (own, known) = want.clone().opened();
        if let Some(el) = self.t.told_list(&x.ty, want) {
            return self.as_told(x, &el, want);
        }
        Expr::new(Kind::Cast(Box::new(x), want.clone()), own, span).with(known)
    }
}
