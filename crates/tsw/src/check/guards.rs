use std::rc::Rc;

use oxc_ast::ast::{Expression, TSType, TSTypeAnnotation, TSTypePredicate, TSTypePredicateName};
use oxc_span::GetSpan;

use crate::ir::{Back, Expr, Kind, Lam, LamBody, LocalId};
use crate::known::Known;
use crate::mixes::unfolded;
use crate::syntax::unparen;
use crate::types::Ty;
use crate::typetab::Types;

use super::arrows::Handed;
use super::cond::Test;
use super::flow::{Fact, Flow, Owner, Path, Root, owner};
use super::infer::Code;
use super::objects::bare;
use super::unknown::is_unknown;
use super::{C, Check, Name, fail};

const BOOLEAN: &str = "Boolean";
const RULE: &str = "type-guards";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Where,
    Anew,
}

#[derive(Clone)]
pub(crate) struct Guard {
    at: usize,
    ty: Ty,
}

#[derive(Clone)]
pub(crate) struct Told<'s> {
    on: LocalId,
    name: &'s str,
    ty: Ty,
}

struct Learned<'s> {
    path: Path<'s>,
    owner: Option<Owner>,
    whole: Ty,
    yes: Fact,
    no: Fact,
}

fn written<'s>(rt: &'s TSTypeAnnotation<'s>) -> Option<&'s TSTypePredicate<'s>> {
    match &rt.type_annotation {
        TSType::TSTypePredicate(p) => Some(p),
        _ => None,
    }
}

impl Types {
    fn split(&self, part: Option<&Ty>, to: &Ty, held: Held) -> (Option<Ty>, Option<Ty>) {
        let Some(t) = part else {
            let none = Some(Ty::NullLit);
            return if to.nil().is_some() {
                (none, None)
            } else {
                (None, none)
            };
        };
        if self.assignable(t, to) {
            return (Some(t.clone()), None);
        }
        if let Some(kept) = self.cast_members(t, to.there()) {
            return (Some(kept.clone()), self.other_members(t, &kept));
        }
        if self.told_list(t, to.there()).is_some() {
            let told = if t.readonly() { to.there() } else { t };
            return (Some(told.clone()), Some(t.clone()));
        }
        if !self.castable(t, to) {
            return (None, Some(t.clone()));
        }
        let kept = match to.there() {
            Ty::Mix(all) if *t == Ty::Made => {
                let mut objects = all.iter().filter(|p| self.castable(t, p));
                objects.next().cloned().unwrap_or_else(|| t.clone())
            }
            Ty::Mix(..) => t.clone(),
            Ty::Lits(_) | Ty::Nums(..) | Ty::Forms(_) | Ty::Is(_) if held == Held::Where => {
                t.clone()
            }
            to => to.clone(),
        };
        (Some(kept), Some(t.clone()))
    }

    fn other_members(&self, t: &Ty, kept: &Ty) -> Option<Ty> {
        let (Ty::Union(u, ro) | Ty::Cases(u, _, ro)) = t else {
            return None;
        };
        let (own, gone) = (self.members(t), self.members(kept));
        let left = self.cases_of(*u, |st| own.contains(&st) && !gone.contains(&st));
        (!left.is_empty()).then(|| self.of_cases(*u, &left, *ro))
    }

    fn guarded(&self, t: &Ty, to: &Ty, held: Held) -> (Ty, Ty) {
        let t = &unfolded(t);
        (
            self.only(t, &|part| self.split(part, to, held).0),
            self.only(t, &|part| self.split(part, to, held).1),
        )
    }

    pub(crate) fn apart(&self, a: &Ty, b: &Ty) -> bool {
        self.guarded(b, a, Held::Where).0 == Ty::Never
    }
}

impl<'s> Check<'s> {
    pub(crate) fn told_type(&mut self, rt: &'s TSTypeAnnotation<'s>) -> C<Ty> {
        match written(rt) {
            Some(_) => Ok(Ty::Bool),
            None => self.result_type(&rt.type_annotation),
        }
    }

    pub(crate) fn guard_of(&mut self, code: Code<'s>, params: &[Ty]) -> C<Option<Guard>> {
        let Some(p) = code.ret().and_then(written) else {
            return Ok(None);
        };
        let (Some(ta), false) = (&p.type_annotation, p.asserts) else {
            return fail(
                p.span,
                RULE,
                "`asserts` is not part of the language: return `x is T` and test it with `if`, or return the value itself as a `T`",
            );
        };
        let TSTypePredicateName::Identifier(id) = &p.parameter_name else {
            return fail(
                p.span,
                RULE,
                "`x is T` says what a parameter is: take the object as a parameter, not as `this`",
            );
        };
        let name = id.name.as_str();
        let named = code.params().items.iter().position(|prm| {
            let own = prm.pattern.get_binding_identifier();
            own.is_some_and(|b| b.name == name)
        });
        let Some((at, own)) = named.and_then(|at| Some((at, params.get(at)?))) else {
            return fail(
                id.span,
                RULE,
                format!("`{name}` is no parameter of this function: write the name of one"),
            );
        };
        let ty = match bare(&ta.type_annotation) {
            TSType::TSNullKeyword(_) => Ty::NullLit,
            ty => self.resolve(ty)?,
        };
        if self.t.told_list(own, &ty).is_some() {
            self.only_read(&ty, ta.type_annotation.span())?;
            self.makes_told_list(own, &ty, p.span)?;
            return Ok(Some(Guard { at, ty }));
        }
        let none = ty == Ty::NullLit && own.nil().is_some();
        if !none && !self.t.castable(own, &ty) || !self.t.assignable(&ty, own) {
            if is_unknown(own) {
                self.guard_unknown(name, &ty, (p.span, ta.type_annotation.span()))?;
            }
            return fail(
                p.span,
                RULE,
                format!(
                    "`{name}` is {}, and no test of it alone tells that it is {}: write a type that `{name}` may be, such as one side of its `|`",
                    self.name(own),
                    self.name(&ty)
                ),
            );
        }
        Ok(Some(Guard { at, ty }))
    }

    pub(crate) fn told_in(&mut self, code: Code<'s>) -> C<Option<Told<'s>>> {
        if code.ret().and_then(written).is_none() {
            return Ok(None);
        }
        let mut own = vec![];
        for prm in &code.params().items {
            let var = prm.pattern.get_binding_identifier();
            let sym = var.and_then(|b| b.symbol_id.get());
            own.push(match sym.and_then(|sym| self.fr().names.get(&sym)) {
                Some(Name::Var(v)) => (v.id, self.fr().locals[v.id].ty.clone()),
                _ => (LocalId::MAX, Ty::Never),
            });
        }
        let types: Vec<Ty> = own.iter().map(|(_, t)| t.clone()).collect();
        let Some(Guard { at, ty }) = self.guard_of(code, &types)? else {
            return Ok(None);
        };
        let prm = &code.params().items[at];
        let b = prm.pattern.get_binding_identifier();
        let b = b.expect("a guard names a parameter");
        if self.is_set(b) {
            return fail(
                b.span,
                RULE,
                format!(
                    "`{0}` changes in this function, so its answer would be about another value: keep `{0}` as it is, and change a copy",
                    b.name
                ),
            );
        }
        Ok(Some(Told {
            on: own[at].0,
            name: b.name.as_str(),
            ty,
        }))
    }

    pub(crate) fn told_answer(&mut self, e: &'s Expression<'s>, told: &Told<'s>) -> C<Expr> {
        let Test { x, yes, no } = self.value_test(e)?;
        if x.ty != Ty::Bool {
            return fail(
                e.span(),
                "type-mismatch",
                format!("expected boolean, got {}", self.name(&x.ty)),
            );
        }
        let path = Path {
            root: Root::Local(told.on),
            names: vec![],
        };
        let span = e.span();
        let ty = self.local_ty(told.on).clone();
        let whole = || Expr::new(Kind::Local(told.on), ty.clone(), span);
        let live = yes.live;
        self.f().flow = yes.clone();
        let now = self.narrowed(&path, whole(), false);
        self.f().flow = self.join(yes, no);
        if !live || self.goes_in(&now, &told.ty, span, false).is_ok() {
            return Ok(x);
        }
        if self.t.guarded(&now.ty, &told.ty, Held::Where).0 == Ty::Never {
            return fail(
                span,
                RULE,
                format!(
                    "`{}` is {} when this is true, never {}",
                    told.name,
                    self.name(&now.ty),
                    self.name(&told.ty)
                ),
            );
        }
        let cast = match self.t.told_list(&ty, &told.ty) {
            Some(el) => self.surely_told(whole(), &el),
            None => self.cast_to(whole(), &told.ty, span),
        };
        let sure = Expr::new(Kind::Sure(Box::new(cast)), Ty::Bool, span);
        Ok(Expr::new(Kind::All(vec![x, sure]), Ty::Bool, span))
    }

    fn guard_called(&self, x: &Expr) -> Option<(Guard, usize)> {
        let (guard, params, args) = match &x.kind {
            Kind::Call(f, args) => (self.guards.get(f)?, self.sigs[*f].params.len(), args),
            Kind::Inline(lam, args) => {
                let def = self.fr().fns.iter().find(|def| def.lam == *lam)?;
                (def.guard.as_ref()?, def.params.len(), args)
            }
            _ => return None,
        };
        Some((guard.clone(), args.len().checked_sub(params)? + guard.at))
    }

    fn learned(&mut self, e: &'s Expression<'s>, x: &Expr) -> C<Option<Learned<'s>>> {
        let Expression::CallExpression(c) = unparen(e) else {
            return Ok(None);
        };
        let Some((guard, at)) = self.guard_called(x) else {
            return Ok(None);
        };
        let (Kind::Call(_, args) | Kind::Inline(_, args)) = &x.kind else {
            return Ok(None);
        };
        let given = c.arguments.iter().take(guard.at + 1);
        let given: Option<Vec<_>> = given.map(|a| a.as_expression()).collect();
        let Some(on) = given.and_then(|all| all.get(guard.at).copied()) else {
            return Ok(None);
        };
        let Some(path) = self.path_of(on)? else {
            return Ok(None);
        };
        let own = match &args[at].kind {
            Kind::Fit(from) => from,
            _ => &args[at],
        };
        let whole = Fact::there(own);
        let owner = owner(own);
        self.makes_told_list(&whole.ty, &guard.ty, x.span)?;
        let (yes, no) = self.t.guarded(&whole.ty, &guard.ty, Held::Where);
        let yes = self.told_fact(&whole, yes, &guard.ty);
        let no = if self.unknown_whole(&whole) {
            whole.ty.clone()
        } else {
            self.t.part_of(&whole.ty, no)
        };
        let no = Fact {
            ty: no,
            known: whole.known.clone(),
        };
        Ok(Some(Learned {
            path,
            owner,
            whole: whole.ty,
            yes,
            no,
        }))
    }

    fn told_fact(&self, whole: &Fact, ty: Ty, to: &Ty) -> Fact {
        let all: Option<Known> = match ty.there() {
            Ty::Str | Ty::Num(_) | Ty::Bool => self.values(&Fact::bare(to.there().clone())),
            _ => None,
        };
        Fact::new(self.t.part_of(&whole.ty, ty), whole.known.clone().or(all))
    }

    pub(crate) fn learn_guard(
        &mut self,
        e: &'s Expression<'s>,
        x: &Expr,
        (yes, no): (&mut Flow, &mut Flow),
    ) -> C<()> {
        let Some(l) = self.learned(e, x)? else {
            return Ok(());
        };
        if l.yes.ty != l.whole || l.yes.known.is_some() {
            self.learn_part(yes, &l.path, l.owner.as_ref(), l.yes);
        }
        if l.no.ty != l.whole && !(l.no.ty == Ty::Never && self.in_instance()) {
            no.told(l.path.root);
            self.learn_part(no, &l.path, l.owner.as_ref(), l.no);
        }
        Ok(())
    }

    pub(crate) fn guard_keeps(&self, guard: Option<&Guard>, first: &Fact) -> Option<Fact> {
        let guard = guard.filter(|g| g.at == 0)?;
        let (yes, _) = self.t.guarded(&first.ty, &guard.ty, Held::Anew);
        Some(self.told_fact(first, yes, &guard.ty))
    }

    pub(crate) fn by_boolean(&mut self, e: &'s Expression<'s>, given: &Fact) -> C<Option<Handed>> {
        let Some((at, x)) = self.given_to(e, BOOLEAN, given)? else {
            return Ok(None);
        };
        let span = x.span;
        self.can_test(&x.ty, span)?;
        self.clear_boolean(&x, span)?;
        let ty = self.when(given, true).ty;
        let x = match x.ty {
            Ty::Bool => x,
            _ => Expr::new(Kind::Truthy(Box::new(x)), Ty::Bool, span),
        };
        let lam = Lam {
            params: vec![at],
            ret: Ty::Bool,
            body: LamBody::Value(x),
        };
        Ok(Some(Handed {
            back: Back::Inline(Rc::new(lam)),
            gives: Fact::bare(Ty::Bool),
            keeps: Some(Fact {
                ty: self.t.part_of(&given.ty, ty),
                known: given.known.clone(),
            }),
        }))
    }

    pub(crate) fn by_string(&mut self, e: &'s Expression<'s>, given: &Fact) -> C<Option<Handed>> {
        let Some((at, x)) = self.given_to(e, "String", given)? else {
            return Ok(None);
        };
        let x = self.string_of(x)?;
        let lam = Lam {
            params: vec![at],
            ret: Ty::Str,
            body: LamBody::Value(x),
        };
        Ok(Some(Handed {
            back: Back::Inline(Rc::new(lam)),
            gives: Fact::bare(Ty::Str),
            keeps: None,
        }))
    }

    fn given_to(
        &mut self,
        e: &'s Expression<'s>,
        name: &str,
        given: &Fact,
    ) -> C<Option<(LocalId, Expr)>> {
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(None);
        };
        if id.name != name || !self.free_name(name) || self.lookup(id)?.is_some() {
            return Ok(None);
        }
        let at = self.new_local(given.ty.clone());
        let x = Expr::new(Kind::Local(at), given.ty.clone(), id.span).with(given.known.clone());
        Ok(Some((at, x)))
    }

    pub(crate) fn keeps_by_test(&self, on: Option<LocalId>, yes: &Flow, no: &Flow) -> Option<Fact> {
        let on = on?;
        let whole = self.local_ty(on);
        let path = Path {
            root: Root::Local(on),
            names: vec![],
        };
        let is = yes.get(&path).filter(|f| f.ty != *whole)?;
        let left = no.get(&path).map_or(whole, |f| &f.ty);
        (is.ty != Ty::Never && self.t.apart(&is.ty, left)).then(|| is.clone())
    }
}
