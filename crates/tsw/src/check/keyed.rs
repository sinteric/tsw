use oxc_ast::ast::{ComputedMemberExpression, Expression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Keyed, Kind, Place, Stmt, StmtKind};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::accessors::GET;
use super::assign::{Spot, To, after};
use super::flow::{Fact, Path};
use super::widen::Origin;
use super::{C, Check, fail};

const RULE: &str = "key-of-object";
const FEW: usize = 6;

struct Keys {
    key: Expr,
    names: Vec<(usize, String)>,
}

pub(crate) fn written_key<'s>(e: &'s Expression<'s>) -> Option<&'s str> {
    match unparen(e) {
        Expression::StringLiteral(s) => s.value.as_str().filter(|s| !s.starts_with('#')),
        _ => None,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn has_keys(&self, on: &Ty) -> bool {
        matches!(on, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..)) && self.t.own(on).is_none()
    }

    fn shared_names(&self, on: &Ty) -> Vec<String> {
        let all = self.t.members(on);
        let shared = |n: &&String| {
            !n.starts_with('#') && all.iter().all(|i| self.t.field_named(*i, n).is_some())
        };
        let names = self.t.fields(all[0]).iter().map(|(n, _)| n);
        let mut names: Vec<String> = names.filter(shared).cloned().collect();
        let class = self.t.class_of(on);
        for c in class.into_iter().flat_map(|c| self.t.bases(c)) {
            let methods = self.t.classes[c].methods.iter().filter(|m| !m.private);
            let got = methods.filter_map(|m| m.name.strip_prefix(GET));
            names.extend(got.filter(|n| !n.starts_with('#')).map(str::to_owned));
        }
        names
    }

    fn keys(&mut self, on: &Ty, e: &'s Expression<'s>) -> C<Keys> {
        let names = self.shared_names(on);
        let hint = (!names.is_empty()).then(|| Ty::Lits(self.t.lit_set(names)));
        let key = self.expr(e, hint.as_ref())?;
        let key = self.as_lits(key, hint.as_ref());
        let known = self.values(&Fact::of(&key));
        let known: Option<Vec<String>> = known.and_then(|k| {
            let text = |v: &Value| match v {
                Value::Str(s) if !s.starts_with('#') => Some(s.to_string()),
                _ => None,
            };
            k.vals.iter().map(text).collect()
        });
        match (&key.ty, known) {
            (Ty::Null(..), _) => self.maybe_null(&key.ty, e.span()),
            (Ty::Lits(set), Some(known)) => {
                let place = |n: String| {
                    let at = self.t.lit_index(*set, &n);
                    (at.expect("a member of the key's type"), n)
                };
                let names = known.into_iter().map(place).collect();
                Ok(Keys { key, names })
            }
            (Ty::Str, Some(known)) if !known.is_empty() => {
                let own = self.shared_names(on);
                let other = known.iter().find(|n| !own.contains(n));
                let other = other.unwrap_or(&known[0]);
                self.readable(on, other, e.span())?;
                self.no_field(on, other, e.span())
            }
            _ => self.any_key(on, &key.ty, hint.as_ref(), e.span()),
        }
    }

    fn any_key<T>(&self, on: &Ty, key: &Ty, hint: Option<&Ty>, span: Span) -> C<T> {
        let (whole, key) = (self.name(on), self.name(key));
        let few = |set: &usize| self.t.lits[*set].members.len() <= FEW;
        let give = match hint {
            Some(Ty::Lits(set)) if whole.contains('{') && few(set) => self.name(&Ty::Lits(*set)),
            _ => format!("keyof {whole}"),
        };
        fail(
            span,
            RULE,
            format!(
                "a key of type {key} may name no field of {whole}: give it the type `{give}`, or keep the values in a `Record` or a `Map`"
            ),
        )
    }

    pub(crate) fn keyed_get(&mut self, on: Expr, c: &'s ComputedMemberExpression<'s>) -> C<Expr> {
        if let Some(name) = written_key(&c.expression) {
            return self.member(on, name, c.span);
        }
        let Keys { key, names } = self.keys(&on.ty, &c.expression)?;
        if let ([(_, name)], Kind::Lit(_) | Kind::Local(_)) = (&names[..], &key.kind) {
            return self.member(on, name, c.span);
        }
        let at = self.new_local(on.ty.clone());
        let mut arms = vec![];
        for (k, name) in names {
            let on = Expr::new(Kind::Local(at), on.ty.clone(), on.span);
            arms.push((k, self.member(on, &name, c.span)?));
        }
        self.keyed_value((on, at), key, arms, c.span)
    }

    pub(super) fn keyed_value(
        &mut self,
        (on, at): (Expr, usize),
        key: Expr,
        arms: Vec<(usize, Expr)>,
        span: Span,
    ) -> C<Expr> {
        let mut ty: Option<Ty> = None;
        for (_, x) in &arms {
            let own = x.ty.clone().value();
            let met = match &ty {
                None => Some(own),
                Some(t) => self.both_types(t, &own),
            };
            let Some(met) = met else {
                let all = arms.iter().map(|(_, x)| (x.ty.clone(), span)).collect();
                self.one_type_of(all, span)?;
                return fail(
                    span,
                    RULE,
                    format!(
                        "this may be {} or {}, which are not told apart: read each field by its name",
                        self.name(ty.as_ref().unwrap_or(&x.ty)),
                        self.name(&x.ty)
                    ),
                );
            };
            ty = Some(met);
        }
        let ty = ty.unwrap_or(Ty::Never);
        let known = arms.iter().map(|(_, x)| self.values(&self.own(x)));
        let known = known.reduce(|a, b| Some(a?.or(&b?))).flatten();
        let known = known.filter(|k: &Known| !self.every_value(&ty, k));
        let arms = arms.into_iter().map(|(k, x)| (k, self.convert(x, &ty)));
        let arms = arms.collect();
        let kind = Kind::Keyed(Box::new(Keyed { on, at, key, arms }));
        Ok(Expr::new(kind, ty, span).with(known))
    }

    pub(crate) fn keyed_now(
        &mut self,
        (on, key): (Expr, Expr),
        fields: &[(usize, usize)],
        to: &Fact,
        span: Span,
    ) -> Expr {
        let at = self.new_local(on.ty.clone());
        let field = |(k, i): &(usize, usize)| {
            let on = Expr::new(Kind::Local(at), on.ty.clone(), span);
            (
                *k,
                Expr::new(Kind::Field(Box::new(on), *i), to.ty.clone(), span),
            )
        };
        let arms = fields.iter().map(field).collect();
        let kind = Kind::Keyed(Box::new(Keyed { on, at, key, arms }));
        Expr::new(kind, to.ty.clone(), span).with(to.known.clone())
    }

    pub(crate) fn keyed_literal(
        &mut self,
        made: Expr,
        given: &'s [ObjectPropertyKind<'s>],
        span: Span,
    ) -> C<Expr> {
        let ty = made.ty.clone();
        let at = self.new_local(ty.clone());
        let whole = Expr::new(Kind::Local(at), ty.clone(), span);
        let kind = StmtKind::Let(at, made);
        let mut first = vec![Stmt { kind, span }];
        for p in given {
            let ObjectPropertyKind::ObjectProperty(p) = p else {
                unreachable!("a key in brackets has a value")
            };
            let name = p.key.as_expression().expect("a key in brackets");
            let Keys { key, names } = self.keys(&ty, name)?;
            let mut to: Option<Fact> = None;
            let mut fields = vec![];
            for (k, name) in &names {
                let (i, own) = self.field(&ty, name, p.span)?;
                let known = self.known_field(&ty, name);
                let own = Fact { ty: own, known };
                self.alike(name, &own, to.as_ref(), p.span)?;
                to = Some(own);
                fields.push((*k, i));
            }
            let x = self.elem_as(&p.value, &to.unwrap_or(Fact::bare(Ty::Never)))?;
            let on = Expr {
                ty: changing(ty.clone()),
                ..Expr::new(Kind::Local(at), ty.clone(), span)
            };
            let kind = StmtKind::Set(Place::Keyed(on, key, fields), x);
            first.push(Stmt { kind, span: p.span });
        }
        Ok(after(first, Some(whole), span))
    }

    fn alike(&self, name: &str, own: &Fact, other: Option<&Fact>, span: Span) -> C<()> {
        match other {
            Some(to) if to != own => fail(
                span,
                RULE,
                format!(
                    "`{name}` holds {}, and another field that this may set holds {}: set each field by its name",
                    self.name(&own.ty),
                    self.name(&to.ty)
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn keyed_spot(
        &mut self,
        on: Expr,
        c: &'s ComputedMemberExpression<'s>,
    ) -> C<Spot<'s>> {
        let Keys { key, names } = self.keys(&on.ty, &c.expression)?;
        let on = Expr {
            ty: changing(on.ty),
            ..on
        };
        let mut to: Option<Fact> = None;
        let mut fields = vec![];
        for (k, name) in &names {
            if self.has_accessor(&on.ty, name) {
                return fail(
                    c.span,
                    RULE,
                    format!(
                        "`{name}` is a getter or a setter: set it by its name, `.{name} = ...`"
                    ),
                );
            }
            let (i, own) = self.field_to_set(&c.object, &on.ty, name, c.span, false)?;
            self.alike(name, &own, to.as_ref(), c.span)?;
            to = Some(own);
            fields.push((*k, i));
        }
        let whole = self.path_of(&c.object)?;
        let touches = names.iter().filter_map(|(_, name)| {
            let mut p = whole.clone()?;
            p.names.push(self.alloc.alloc_str(name));
            Some(p)
        });
        let touches: Vec<Path<'s>> = touches.collect();
        Ok(Spot {
            place: To::Place(Place::Keyed(on, key, fields)),
            to: to.unwrap_or(Fact::bare(Ty::Never)),
            from: Some(Origin::of(&c.object).element()),
            path: self.path_of_index(c)?,
            of_this: None,
            element: false,
            touches,
        })
    }
}

pub(crate) fn changing(t: Ty) -> Ty {
    match t {
        Ty::Struct(i, _) => Ty::Struct(i, Ro::Mut),
        Ty::Union(u, _) => Ty::Union(u, Ro::Mut),
        Ty::Cases(u, vs, _) => Ty::Cases(u, vs, Ro::Mut),
        t => t,
    }
}
