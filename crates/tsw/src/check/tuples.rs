use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ComputedMemberExpression, Expression, TSTupleElement,
    TSTupleType, TSType, TSTypeName, TSTypeOperatorOperator,
};
use oxc_span::{GetSpan, Span};

use crate::fits::part;
use crate::ir::{Expr, Kind, Part, Piece, Place};
use crate::known::Value;
use crate::syntax::unparen;
use crate::types::{Fields, FnSig, Ro, Shape, Ty};

use super::assign::{Spot, To};
use super::expr::hole;
use super::flow::Fact;
use super::objlit::{Item, Prop, lasting};
use super::targs::{bare, mentions, promised};
use super::widen::{Origin, mixed};
use super::{C, Check, Fail, fail};

const RULE: &str = "tuple-values";
const MAX_DEPTH: usize = 16;
const INDEX_RULE: &str = "tuple-index";

impl<'s> Check<'s> {
    pub(crate) fn tuple_of(&mut self, all: impl IntoIterator<Item = Ty>) -> usize {
        let mut out = Fields {
            shape: Shape::Tuple,
            ..Fields::default()
        };
        for (i, ty) in all.into_iter().enumerate() {
            out.push(i.to_string(), ty, false, false);
        }
        self.inline_struct(out)
    }

    pub(crate) fn kept_tuple(&mut self, t: &Ty) -> Ty {
        let (st, ro) = self.t.tuple(t).expect("a tuple is made readonly");
        self.readonly_fields(st, ro)
    }

    pub(crate) fn readonly_fields(&mut self, st: usize, ro: Ro) -> Ty {
        let mut out = Fields {
            shape: self.t.structs[st].shape,
            ..Fields::default()
        };
        for (i, (n, t)) in self.t.fields(st).iter().enumerate() {
            out.push(n.clone(), t.clone(), true, self.t.left_out(st, i));
            out.known.push(self.t.field_known(st, i).cloned());
        }
        Ty::Struct(self.inline_struct(out), ro)
    }

    pub(crate) fn tuple_copy(&self, x: &str, st: usize) -> String {
        let all = (0..self.t.fields(st).len()).map(|i| format!("{x}[{i}]"));
        format!("[{}]", all.collect::<Vec<_>>().join(", "))
    }

    pub(crate) fn tuple_type(&mut self, l: &'s TSTupleType<'s>) -> C<Ty> {
        let mut all = vec![];
        for el in &l.element_types {
            let Some(t) = value_type(el) else {
                return fail(
                    el.span(),
                    "known-type-form",
                    "a tuple type names a fixed number of values, `[string, number]`: write a list, `T[]`, for any number of them, and `T | null` for one that may be missing",
                );
            };
            let t = self.resolve(t)?;
            if t == Ty::Void {
                return fail(
                    el.span(),
                    "void-is-not-a-value",
                    "a tuple holds values, and `void` has none",
                );
            }
            all.push(t);
        }
        if all.is_empty() {
            return fail(
                l.span,
                "known-type-form",
                "a tuple type names its values, `[string, number]`",
            );
        }
        Ok(Ty::Struct(self.tuple_of(all), Ro::Mut))
    }

    pub(crate) fn pattern_hint(&mut self, t: &'s TSType<'s>, env: &[(&'s str, Ty)]) -> Option<Ty> {
        let hint = self.shaped(t, env, 0);
        self.holds_tuple(&hint).then_some(hint)
    }

    fn holds_tuple(&self, t: &Ty) -> bool {
        match t {
            Ty::Array(t, ..) | Ty::Null(t, _) => self.holds_tuple(t),
            t => self.t.tuple(t).is_some(),
        }
    }

    pub(crate) fn call_hint(&mut self, t: &'s TSType<'s>, env: &[(&'s str, Ty)]) -> Option<Ty> {
        let TSType::TSFunctionType(f) = bare(t) else {
            return None;
        };
        if promised(&f.return_type.type_annotation).is_some() || f.params.rest.is_some() {
            return None;
        }
        let params = f.params.items.iter();
        let params: Option<Vec<Ty>> = params
            .map(|p| Some(self.shaped(&p.type_annotation.as_ref()?.type_annotation, env, 0)))
            .collect();
        let ret = self.shaped(&f.return_type.type_annotation, env, 0);
        let sig = FnSig {
            params: params?,
            rest: false,
            ret,
            asy: false,
        };
        let whole = !sig.params.iter().any(|t| self.t.open(t));
        whole.then(|| Ty::Fn(self.t.fn_index(sig)))
    }

    fn shaped(&mut self, t: &'s TSType<'s>, env: &[(&'s str, Ty)], depth: usize) -> Ty {
        let params: Vec<&str> = env.iter().map(|(p, _)| *p).collect();
        if depth > MAX_DEPTH {
            return Ty::Open;
        }
        if !mentions(t, &params) {
            return self.tried(|s| s.resolve(t)).unwrap_or(Ty::Open);
        }
        match t {
            TSType::TSParenthesizedType(p) => self.shaped(&p.type_annotation, env, depth),
            TSType::TSArrayType(a) => Ty::arr(self.shaped(&a.element_type, env, depth + 1)),
            TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Readonly => {
                self.shaped(&o.type_annotation, env, depth)
            }
            TSType::TSUnionType(u) => {
                let mut there = u.types.iter();
                let mut there = there
                    .by_ref()
                    .filter(|t| !matches!(t, TSType::TSNullKeyword(_)));
                match (there.next(), there.next()) {
                    (Some(t), None) => match self.shaped(t, env, depth) {
                        Ty::Open => Ty::Open,
                        t => t.or_null(),
                    },
                    _ => Ty::Open,
                }
            }
            TSType::TSTupleType(l) => {
                let all = l.element_types.iter().filter_map(value_type);
                let all: Vec<Ty> = all.map(|t| self.shaped(t, env, depth + 1)).collect();
                Ty::Struct(self.tuple_of(all), Ro::Mut)
            }
            TSType::TSTypeReference(r) => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return Ty::Open;
                };
                let n = id.name.as_str();
                match &r.type_arguments {
                    None => {
                        let own = env.iter().find(|(p, _)| *p == n);
                        own.map_or(Ty::Open, |(_, t)| t.clone())
                    }
                    Some(ta) => self.shaped_alias(n, &ta.params, env, depth + 1),
                }
            }
            _ => Ty::Open,
        }
    }

    fn shaped_alias(
        &mut self,
        n: &'s str,
        args: &'s [TSType<'s>],
        env: &[(&'s str, Ty)],
        depth: usize,
    ) -> Ty {
        match n {
            "Readonly" if args.len() == 1 => return self.shaped(&args[0], env, depth),
            "ReadonlyArray" if args.len() == 1 => {
                return Ty::arr(self.shaped(&args[0], env, depth));
            }
            _ => {}
        }
        let Some((body, params)) = self.plain_alias(n) else {
            return Ty::Open;
        };
        let args: Vec<Ty> = args.iter().map(|t| self.shaped(t, env, depth)).collect();
        let inner: Vec<_> = params.names.iter().copied().zip(args).collect();
        self.shaped(body, &inner, depth)
    }

    fn each_value(&self, a: &'s ArrayExpression<'s>, st: usize) -> C<Vec<&'s Expression<'s>>> {
        let mut out = vec![];
        for el in &a.elements {
            match el {
                ArrayExpressionElement::Elision(x) => return hole(x.span),
                ArrayExpressionElement::SpreadElement(s) => {
                    return fail(
                        s.span,
                        RULE,
                        format!(
                            "{} is a tuple: write each of its values, not a spread",
                            self.t.structs[st].name
                        ),
                    );
                }
                el => out.push(el.to_expression()),
            }
        }
        let want = self.t.fields(st).len();
        if out.len() != want {
            return fail(
                a.span,
                RULE,
                format!(
                    "{} has {want} value(s), and this has {}",
                    self.t.structs[st].name,
                    out.len()
                ),
            );
        }
        Ok(out)
    }

    pub(crate) fn tuple(&mut self, a: &'s ArrayExpression<'s>, (st, ro): (usize, Ro)) -> C<Expr> {
        let all = self.each_value(a, st)?;
        if self.t.open(&Ty::Struct(st, ro)) {
            return self.open_tuple(all, st, a.span);
        }
        let mut items = vec![];
        for (i, value) in all.into_iter().enumerate() {
            items.push(Item::Field(Prop {
                name: self.alloc.alloc_str(&i.to_string()),
                value,
                span: value.span(),
            }));
        }
        let ro = if ro == Ro::Deep { ro } else { Ro::Mut };
        self.object_of_type((st, ro), items, None, a.span)
    }

    fn open_tuple(&mut self, all: Vec<&'s Expression<'s>>, st: usize, span: Span) -> C<Expr> {
        let want: Vec<Ty> = self.t.fields(st).iter().map(|(_, t)| t.clone()).collect();
        let mut values = vec![];
        for (e, want) in all.into_iter().zip(&want) {
            if self.t.open(want) && matches!(unparen(e), Expression::NullLiteral(_)) {
                values.push(self.expr(e, None)?);
                continue;
            }
            let x = self.expr_as(e, want)?;
            let ty = x.ty.clone().value();
            values.push(self.convert(x, &ty));
        }
        Ok(self.made_tuple(values, span))
    }

    pub(crate) fn made_tuple(&mut self, values: Vec<Expr>, span: Span) -> Expr {
        let mut out = Fields {
            shape: Shape::Tuple,
            ..Fields::default()
        };
        for (i, x) in values.iter().enumerate() {
            out.push(i.to_string(), x.ty.clone(), false, false);
            out.known.push(lasting(x));
        }
        let st = self.inline_struct(out);
        let parts = values.into_iter().enumerate();
        let parts = parts.map(|(i, x)| Part::Field(i, x)).collect();
        Expr::new(Kind::Object(parts), Ty::Struct(st, Ro::Mut), span)
    }

    pub(crate) fn open_list(&mut self, a: &'s ArrayExpression<'s>, want: &Ty) -> C<Expr> {
        let hint = Fact::element(want).ty;
        let (numbers, made) = (self.numbers.len(), self.done.len());
        let mut all: Option<Ty> = None;
        let mut pieces = vec![];
        for el in &a.elements {
            let (piece, own) = match el {
                ArrayExpressionElement::Elision(x) => return hole(x.span),
                ArrayExpressionElement::SpreadElement(s) => {
                    let x = self.expr(&s.argument, Some(want))?;
                    let x = self.spread_list(x)?;
                    let own = Fact::element(&x.ty).ty;
                    (Piece::Spread(x), own)
                }
                el => {
                    let x = self.expr_as(el.to_expression(), &hint)?;
                    let own = x.ty.clone();
                    (Piece::One(x), own)
                }
            };
            pieces.push(piece);
            all = Some(match all {
                None => own,
                Some(was) => match self.met(&was, &own) {
                    Some(t) => t,
                    None => return self.unlike(&was, &own, el.span()),
                },
            });
        }
        let Some(el) = all else {
            return fail(
                a.span,
                "typed-empty-array",
                "empty array needs a type: `const a: f64[] = []`",
            );
        };
        if self.only_null(&el) {
            return fail(
                a.span,
                "null-with-a-type",
                "a value here is only ever `null`, which needs a type: write the type arguments, or give the list to a `const` with its type written",
            );
        }
        let fits = |p: &Piece| match p {
            Piece::One(x) => self.t.assignable(&x.ty, &el),
            Piece::Spread(x) => self.t.assignable(&Fact::element(&x.ty).ty, &el),
        };
        if !pieces.iter().all(fits) {
            self.numbers.truncate(numbers);
            self.drop_values(made);
            return self.array(a, Some(&Ty::arr(el)));
        }
        let pieces = pieces.into_iter().map(|p| match p {
            Piece::One(x) => Piece::One(self.convert(x, &el)),
            Piece::Spread(x) => Piece::Spread(self.elements_as(x, &el)),
        });
        let pieces = pieces.collect();
        Ok(Expr::new(Kind::Array(pieces), Ty::arr(el), a.span))
    }

    fn only_null(&self, t: &Ty) -> bool {
        let within =
            |(st, _): (usize, Ro)| self.t.fields(st).iter().any(|(_, t)| self.only_null(t));
        *t == Ty::NullLit || self.t.tuple(t).is_some_and(within)
    }

    pub(crate) fn other_kind(&mut self, e: &'s Expression<'s>, was: &Ty, done: Fail) -> Fail {
        let own = self.tried(|s| s.expr(e, None).map(|x| x.ty.value()));
        match own {
            Some(own) if own != Ty::NullLit => {
                let e: C<()> = self.unlike(was, &own, e.span());
                e.expect_err("the elements differ")
            }
            _ => done,
        }
    }

    fn unlike<T>(&self, was: &Ty, own: &Ty, span: Span) -> C<T> {
        let tuples = self.t.tuple(was).or(self.t.tuple(own)).is_some();
        let (own, was) = (self.name(own), self.name(was));
        let written = if tuples {
            String::new()
        } else {
            format!(
                "; for a fixed number of values with a type each, write that type, `[{was}, {own}]`"
            )
        };
        fail(
            span,
            "type-mismatch",
            format!(
                "the elements of a list share one type: this is {own}, and the ones before it are {was}{written}"
            ),
        )
    }

    pub(crate) fn met(&mut self, a: &Ty, b: &Ty) -> Option<Ty> {
        let (Some((x, r)), Some((y, s))) = (self.t.tuple(a), self.t.tuple(b)) else {
            if let (Some(m), Some(n)) = (a.num(), b.num()) {
                return mixed(m, n).map(Ty::Num);
            }
            return self.one_kind(a, b);
        };
        if x == y && r == s {
            return Some(a.clone());
        }
        let own = |st: usize, r: Ro| self.t.fields(st).iter().map(move |(_, t)| part(t, r));
        let (left, right): (Vec<Ty>, Vec<Ty>) = (own(x, r).collect(), own(y, s).collect());
        if left.len() != right.len() {
            return None;
        }
        let mut all = vec![];
        for (a, b) in left.iter().zip(&right) {
            all.push(self.met(a, b)?);
        }
        let kept = [x, y].iter().any(|st| self.t.field_kept(*st, 0));
        let both = Ty::Struct(self.tuple_of(all), r.max(s));
        Some(if kept { self.kept_tuple(&both) } else { both })
    }

    pub(crate) fn tuple_index(&mut self, on: &Ty, e: &'s Expression<'s>) -> C<f64> {
        let at = self.list_place(e)?;
        if let Some([Value::Num(i)]) = at.known.as_ref().map(|k| &k.vals[..]) {
            return Ok(f64::from_bits(*i));
        }
        fail(
            unparen(e).span(),
            INDEX_RULE,
            format!(
                "{} is a tuple, and each of its values has its own type: set one with a number written in place, `t[0] = x`",
                self.name(on)
            ),
        )
    }

    fn tuple_part(&self, on: &Ty, i: f64, span: Span) -> C<(usize, Fact)> {
        let (st, ro) = self.t.tuple(on).expect("a tuple is indexed");
        let fields = self.t.fields(st);
        let there = (0.0..fields.len() as f64).contains(&i) && i.fract() == 0.0;
        if !there {
            return fail(
                span,
                INDEX_RULE,
                format!(
                    "{} has {} value(s), so there is none at {i}",
                    self.name(on),
                    fields.len()
                ),
            );
        }
        let i = i as usize;
        let ty = part(&fields[i].1, ro);
        let known = self.t.field_known(st, i).cloned();
        Ok((i, Fact { ty, known }))
    }

    pub(crate) fn tuple_at(&self, on: Expr, i: f64, span: Span) -> C<Expr> {
        let (i, Fact { ty, known }) = self.tuple_part(&on.ty, i, span)?;
        let x = Expr::new(Kind::Field(Box::new(on), i), ty, span).with(known);
        Ok(self.plain_flag(x))
    }

    pub(crate) fn tuple_spot(
        &mut self,
        on: Expr,
        c: &'s ComputedMemberExpression<'s>,
    ) -> C<Spot<'s>> {
        let i = self.tuple_index(&on.ty, &c.expression)?;
        let (i, to) = self.tuple_part(&on.ty, i, c.span)?;
        if let Some((st, _)) = self.t.tuple(&on.ty)
            && self.t.field_kept(st, i)
        {
            let text = self.text(c.object.span());
            return fail(
                c.object.span(),
                "readonly-no-change",
                format!(
                    "`{text}` is {}, so it does not change: copy it into a local, `const copy: {} = {};`, and change the copy",
                    self.name(&on.ty),
                    self.name(&on.ty).trim_start_matches("readonly "),
                    self.tuple_copy(text, st),
                ),
            );
        }
        let name = i.to_string();
        Ok(Spot {
            place: To::Place(Place::Field(on, i)),
            to,
            from: Some(Origin::of(&c.object).field(&name)),
            path: self.path_of_index(c)?,
            of_this: None,
            element: false,
            touches: vec![],
        })
    }
}

pub(crate) fn value_type<'b, 's>(el: &'b TSTupleElement<'s>) -> Option<&'b TSType<'s>> {
    match el {
        TSTupleElement::TSNamedTupleMember(m) if m.optional => None,
        TSTupleElement::TSNamedTupleMember(m) => m.element_type.as_ts_type(),
        el => el.as_ts_type(),
    }
}
