use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, TSAsExpression, TSType, TSTypeName,
    UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Piece};
use crate::known::Known;
use crate::syntax::unparen;
use crate::types::{Elems, Fields, Nil, Ro, Seal, Spot, Ty};

use super::flow::Fact;
use super::json::json_parsed;
use super::objlit::lasting;
use super::widen::{Origin, number_of};
use super::{C, Check, fail};

const RULE: &str = "as-const-literals";
const LENGTH_RULE: &str = "as-const-length";

fn is_const(t: &TSType<'_>) -> bool {
    let TSType::TSTypeReference(r) = t else {
        return false;
    };
    let TSTypeName::IdentifierReference(id) = &r.type_name else {
        return false;
    };
    id.name == "const" && r.type_arguments.is_none()
}

pub(crate) fn const_inner<'b, 's>(a: &'b TSAsExpression<'s>) -> Option<&'b Expression<'s>> {
    is_const(&a.type_annotation).then_some(&a.expression)
}

fn is_literal(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::TemplateLiteral(_)
        | Expression::ArrayExpression(_)
        | Expression::ObjectExpression(_) => true,
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation
                && matches!(unparen(&u.argument), Expression::NumericLiteral(_))
        }
        _ => false,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn assertion(&mut self, a: &'s TSAsExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(c) = json_parsed(&a.expression) {
            return self.untyped_parse(c, Some((a.type_annotation.span(), a.span)));
        }
        let Some(e) = const_inner(a) else {
            return self.cast(a);
        };
        if !is_literal(e) {
            return fail(
                e.span(),
                RULE,
                "`as const` goes on a literal: a string, a number, a boolean, or a list or an object written in place",
            );
        }
        let mut x = self.frozen(e, exp)?;
        x.span = a.span;
        Ok(x)
    }

    pub(crate) fn frozen(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        match unparen(e) {
            Expression::ArrayExpression(a) => self.frozen_list(a, exp),
            Expression::ObjectExpression(o) => self.frozen_object(o, exp),
            Expression::TemplateLiteral(t) => {
                let x = self.template(t, true)?;
                let known = x.known.clone().map(|k| Known { fresh: false, ..k });
                Ok(x.with(known))
            }
            _ => {
                let number = |t: &Ty| match t {
                    Ty::Null(t, _) => t.num().is_some(),
                    t => t.num().is_some(),
                };
                let x = self.expr(e, exp.filter(|t| number(t)))?;
                let known = x.known.clone().map(|k| Known { fresh: false, ..k });
                Ok(x.with(known))
            }
        }
    }

    pub(crate) fn frozen_part(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.literal_part(e, exp)?;
        self.own_type(x)
    }

    fn literal_part(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.frozen(e, exp)?;
        match exp {
            Some(Ty::Str) if x.ty == Ty::Str => Ok(Expr { known: None, ..x }),
            Some(Ty::Null(t, _)) if **t == Ty::Str && x.ty == Ty::Str => {
                Ok(Expr { known: None, ..x })
            }
            Some(t) if self.t.assignable(&x.ty, t) && !self.t.stored_alike(&x.ty, t) => {
                Ok(self.convert(x, t))
            }
            _ => Ok(x),
        }
    }

    fn frozen_list(&mut self, a: &'s ArrayExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let named = exp.and_then(|t| self.t.tuple(t.there()));
        let hint = match exp {
            Some(Ty::Array(el, ..)) => Some(&**el),
            _ => None,
        };
        let mut spots: Vec<Spot> = vec![];
        let mut pieces = vec![];
        for el in &a.elements {
            let x = match el {
                ArrayExpressionElement::SpreadElement(s) => {
                    let x = self.expr(&s.argument, None)?;
                    let Some(all) = x.ty.spots() else {
                        return fail(
                            s.span,
                            RULE,
                            format!(
                                "inside `as const` a spread takes another `as const` list, whose elements are known, not {}",
                                self.name(&x.ty)
                            ),
                        );
                    };
                    spots.extend(all.iter().cloned());
                    pieces.push(Piece::Spread(x));
                    continue;
                }
                ArrayExpressionElement::Elision(x) => return super::expr::hole(x.span),
                el => {
                    let near = match named {
                        Some((st, _)) => self.t.fields(st).get(spots.len()).map(|f| f.1.clone()),
                        None => spots.last().map(|s| s.ty.clone()),
                    };
                    self.literal_part(el.to_expression(), hint.or(near.as_ref()))?
                }
            };
            let x = if x.ty == Ty::NullLit {
                x
            } else {
                self.own_type(x)?
            };
            spots.push(Spot {
                ty: x.ty.clone(),
                known: lasting(&x),
            });
            pieces.push(Piece::One(x));
        }
        let spread = a.elements.iter().any(ArrayExpressionElement::is_spread);
        let all = match named {
            Some(_) if !spread => None,
            _ => self.one_type(a, &spots)?,
        };
        let Some(all) = all else {
            return self.frozen_tuple(a, spots, pieces);
        };
        let mut out = vec![];
        for p in pieces {
            out.push(match p {
                Piece::One(x) => Piece::One(self.convert(x, &all.ty)),
                Piece::Spread(x) => Piece::Spread(self.elements_as(x, &all.ty)),
            });
        }
        for s in &mut spots {
            if s.ty == Ty::NullLit {
                s.ty = all.ty.clone();
            }
            if let Some(number) = number_of(&s.ty)
                && *all.ty.there() == Ty::F64
            {
                s.ty = number;
            }
        }
        let ty = Ty::fixed_list(&all.ty, all.known, spots);
        Ok(Expr::new(Kind::Array(out), ty, a.span))
    }

    fn frozen_tuple(
        &mut self,
        a: &'s ArrayExpression<'s>,
        spots: Vec<Spot>,
        pieces: Vec<Piece>,
    ) -> C<Expr> {
        let mut values = vec![];
        for p in pieces {
            let Piece::One(x) = p else {
                return self.other_types(a, &spots);
            };
            values.push(self.own_type(x)?);
        }
        let mut x = self.made_tuple(values, a.span);
        x.ty = self.as_const_type(&x.ty);
        Ok(x)
    }

    pub(crate) fn as_const_type(&mut self, t: &Ty) -> Ty {
        let Ty::Struct(st, Ro::Mut) = *t else {
            return t.deep();
        };
        if self.t.flat(self.t.fields(st)) {
            return t.deep();
        }
        self.readonly_fields(st, Ro::Mut)
    }

    fn one_type(&mut self, a: &'s ArrayExpression<'s>, spots: &[Spot]) -> C<Option<Spot>> {
        if spots.is_empty() {
            return fail(
                a.span,
                "typed-empty-array",
                "empty array needs a type: `const a: f64[] = []`",
            );
        }
        let Some(all) = self.shared_type(spots) else {
            return Ok(None);
        };
        if all.ty == Ty::NullLit {
            return fail(
                a.span,
                "null-with-a-type",
                "`null` needs a type: `const xs: (T | null)[] = [null]`",
            );
        }
        let mut widened = false;
        let mut fits = true;
        let one = |el: &'s ArrayExpressionElement<'s>| el.as_expression().map(Origin::of);
        let spread = a.elements.iter().any(ArrayExpressionElement::is_spread);
        for (i, s) in spots.iter().enumerate() {
            if self.t.assignable(&s.ty, &all.ty) {
                continue;
            }
            fits = false;
            let from = a.elements.get(i).filter(|_| !spread).and_then(one);
            widened |= from.is_some_and(|from| self.widen(&from, &s.ty, &all.ty));
        }
        Ok((fits || widened).then_some(all))
    }

    fn other_types<T>(&self, a: &'s ArrayExpression<'s>, spots: &[Spot]) -> C<T> {
        let first = &spots[0].ty;
        let other = spots.iter().find(|s| s.ty != *first);
        fail(
            a.span,
            RULE,
            format!(
                "the elements of a list share one type, and this one holds {} and {}: write the type of the list instead, `const xs: readonly T[] = [...]`",
                self.name(first),
                self.name(other.map_or(first, |s| &s.ty))
            ),
        )
    }

    pub(crate) fn one_type_of_parts(&mut self, all: &[Fact]) -> Option<Ty> {
        let spots = all.iter().cloned().map(|f| Spot {
            ty: f.ty,
            known: f.known,
        });
        let one = self.shared_type(&spots.collect::<Vec<Spot>>())?.ty;
        let fits = all.iter().all(|f| self.t.assignable(&f.ty, &one));
        fits.then_some(one)
    }

    fn shared_type(&mut self, spots: &[Spot]) -> Option<Spot> {
        let nil = spots.iter().filter_map(|s| s.ty.nil()).reduce(Nil::or);
        let there = spots.iter().filter(|s| s.ty != Ty::NullLit);
        let all: Vec<Spot> = there
            .map(|s| Spot {
                ty: s.ty.there().clone(),
                known: s.known.clone(),
            })
            .collect();
        let ty = match all.first() {
            None => Ty::NullLit,
            Some(first) if all.iter().all(|s| s.ty == first.ty) => first.ty.clone(),
            Some(_) => self.shared(&all)?,
        };
        let mut vals = BTreeSet::new();
        for s in &all {
            vals.extend(s.known.iter().flat_map(|k| k.vals.iter().cloned()));
        }
        let held = !all.is_empty() && all.iter().all(|s| s.known.is_some());
        let known = held.then(|| Known::of(vals.into_iter().collect(), false));
        Some(Spot {
            ty: ty.or(nil),
            known,
        })
    }

    fn shared(&mut self, all: &[Spot]) -> Option<Ty> {
        let every = |f: fn(&Ty) -> bool| all.iter().all(|s| f(&s.ty));
        if every(|t| matches!(t, Ty::Lits(_))) {
            let sets: Option<Vec<usize>> = all.iter().map(|s| s.ty.plain_lits()).collect();
            let mut seen = HashSet::new();
            let members = sets?.into_iter().flat_map(|set| &self.t.lits[set].members);
            let members = members.filter(|m| seen.insert(*m)).cloned().collect();
            return Some(Ty::Lits(self.t.lit_set(members)));
        }
        if every(|t| matches!(t, Ty::Lits(_) | Ty::Str)) {
            return Some(Ty::Str);
        }
        if every(|t| matches!(t, Ty::Bool | Ty::Is(_))) {
            return Some(Ty::Bool);
        }
        if every(|t| matches!(t, Ty::Array(..))) {
            let els = all.iter().map(|s| Fact::element(&s.ty));
            let els: Vec<Spot> = els
                .map(|f| Spot {
                    ty: f.ty,
                    known: f.known,
                })
                .collect();
            let el = self.shared_type(&els)?;
            let elems = Elems {
                known: el.known,
                spots: self.shared_spots(all),
            };
            let bare = elems.known.is_none() && elems.spots.is_none();
            let elems = (!bare).then(|| Rc::new(elems));
            return Some(Ty::Array(Box::new(el.ty), Seal::Read, elems));
        }
        if let Some(st) = self.shared_object(all) {
            return Some(Ty::Struct(st, Ro::Deep));
        }
        let wide = |t: &&Spot| all.iter().all(|s| self.t.assignable(&s.ty, &t.ty));
        all.iter().find(wide).map(|s| s.ty.clone())
    }

    fn shared_spots(&mut self, all: &[Spot]) -> Option<Rc<[Spot]>> {
        let rows: Option<Vec<_>> = all.iter().map(|s| s.ty.spots().cloned()).collect();
        let rows = rows?;
        if rows.iter().any(|r| r.len() != rows[0].len()) {
            return None;
        }
        let mut out = vec![];
        for i in 0..rows[0].len() {
            let column: Vec<Spot> = rows.iter().map(|r| r[i].clone()).collect();
            out.push(self.shared_type(&column)?);
        }
        Some(out.into())
    }

    fn shared_object(&mut self, all: &[Spot]) -> Option<usize> {
        let mut ids = vec![];
        for s in all {
            match s.ty {
                Ty::Struct(st, _) if self.no_class_or_own(st) => ids.push(st),
                _ => return None,
            }
        }
        if self.shared_now.contains(&ids) {
            return None;
        }
        self.shared_now.push(ids.clone());
        let one = self.shared_fields(&ids);
        self.shared_now.pop();
        one
    }

    fn no_class_or_own(&self, st: usize) -> bool {
        let def = &self.t.structs[st];
        def.cls.is_none() && def.own.is_none()
    }

    fn shared_fields(&mut self, ids: &[usize]) -> Option<usize> {
        let names: Vec<String> = self.t.fields(ids[0]).iter().map(|f| f.0.clone()).collect();
        if ids.iter().any(|st| self.t.fields(*st).len() != names.len()) {
            return None;
        }
        let shape = self.t.structs[ids[0]].shape;
        if ids.iter().any(|st| self.t.structs[*st].shape != shape) {
            return None;
        }
        let mut out = Fields {
            shape,
            ..Fields::default()
        };
        for n in names {
            let mut column = vec![];
            let mut opt = false;
            for st in ids {
                let p = self.t.field_named(*st, &n)?;
                opt |= self.t.left_out(*st, p);
                column.push(Spot {
                    ty: self.t.field(*st, p).1.deep(),
                    known: self.t.field_known(*st, p).cloned(),
                });
            }
            let one = self.shared_type(&column)?;
            out.push(n, one.ty, false, opt);
            out.known.push(one.known);
        }
        Some(self.inline_struct(out))
    }

    pub(crate) fn spot_at(&self, list: Expr, spots: &[Spot], i: f64, span: Span) -> C<Expr> {
        let there = (0.0..spots.len() as f64).contains(&i) && i.fract() == 0.0;
        if !there {
            return fail(
                span,
                LENGTH_RULE,
                format!(
                    "this list is written with {} element(s), so there is never one at {i}",
                    spots.len()
                ),
            );
        }
        let spot = &spots[i as usize];
        let el = Fact::element(&list.ty).ty;
        let at = Expr::new(Kind::Int(i as i128), Ty::I64, span);
        let kind = Kind::Index(Box::new(list), Box::new(at));
        let mut x = Expr::new(kind, el.clone().or_null(), span);
        if !matches!(spot.ty, Ty::Null(..)) {
            x = Expr::new(Kind::NotNull(Box::new(x)), el.there().clone(), span);
        }
        Ok(self.convert(x, &spot.ty).with(spot.known.clone()))
    }
}
