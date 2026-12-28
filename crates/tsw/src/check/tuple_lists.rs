use oxc_ast::ast::{BinaryOperator, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{
    EachOp, Expr, FuncId, Kind, Lib, Listed, LocalId, Part, Piece, Stmt, StmtKind, StrOp, Target,
};
use crate::types::{Ro, Seal, Ty};

use super::assign::after;
use super::flow::Fact;
use super::{C, Check, fail, fail_fix};

const RESIZES: [&str; 5] = ["push", "pop", "shift", "unshift", "splice"];
const REORDERS: [&str; 4] = ["sort", "reverse", "fill", "copyWithin"];
const LATE: [&str; 6] = [
    "flatMap",
    "reduceRight",
    "findLast",
    "findLastIndex",
    "entries",
    "values",
];
const WALKS: [&str; 8] = [
    "forEach",
    "map",
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "reduce",
];
const MAKERS: [&str; 15] = [
    "tsw$Array$concat",
    "tsw$Array$flat",
    "tsw$Array$flatMap",
    "tsw$Array$splice",
    "tsw$Array$toSorted$texts",
    "tsw$Array$toSpliced",
    "tsw$Array$with",
    "tsw$Array$fill$new",
    "tsw$Array$from$from",
    "tsw$Array$from$copy",
    "tsw$Array$from$map",
    "tsw$Record$keys",
    "tsw$Record$values",
    "tsw$Keyed$keys",
    "tsw$Keyed$values",
];

impl<'s> Check<'s> {
    fn tuple_apart(&mut self, x: Expr) -> (Stmt, LocalId, impl Fn() -> Expr + use<'s>) {
        let (ty, span) = (x.ty.clone(), x.span);
        let at = self.new_local(ty.clone());
        let kind = StmtKind::Let(at, x);
        let on = move || Expr::new(Kind::Local(at), ty.clone(), span);
        (Stmt { kind, span }, at, on)
    }

    fn held_tuple(&mut self, x: Expr, span: Span) -> (Vec<Stmt>, impl Fn() -> Expr + use<'s>) {
        let ty = x.ty.clone();
        let (first, at) = match x.kind {
            Kind::Local(at) => (vec![], at),
            _ => {
                let at = self.new_local(ty.clone());
                let kind = StmtKind::Let(at, x);
                (vec![Stmt { kind, span }], at)
            }
        };
        (first, move || Expr::new(Kind::Local(at), ty.clone(), span))
    }

    fn tuple_values(&mut self, on: &dyn Fn() -> Expr, span: Span) -> C<(Vec<Expr>, Ty)> {
        let (st, _) = self.t.tuple(&on().ty).expect("the values of a tuple");
        let mut all = vec![];
        for i in 0..self.t.fields(st).len() {
            all.push(self.tuple_at(on(), i as f64, span)?);
        }
        let parted = all.iter().any(|x| *x.ty.there() == Ty::F64);
        let types = all.iter().map(|x| match x.ty.clone().value() {
            t if parted && t.there().int().is_some() => Ty::F64.or(t.nil()),
            t => t,
        });
        let types: Vec<Ty> = types.collect();
        let mut own = types.iter().cloned();
        let first = own.next().expect("a tuple has a value");
        let ty = match own.try_fold(first, |a, b| self.met(&a, &b)) {
            Some(ty) => ty,
            None => self.one_type_of(types.into_iter().map(|t| (t, span)).collect(), span)?,
        };
        let mut values = vec![];
        for x in all {
            values.push(self.fit(x, &ty, span)?);
        }
        Ok((values, ty))
    }

    pub(crate) fn tuple_as_list(&mut self, x: Expr) -> C<Expr> {
        if self.t.tuple(&x.ty).is_none() {
            return Ok(x);
        }
        let span = x.span;
        let (first, on) = self.held_tuple(x, span);
        let (values, ty) = self.tuple_values(&on, span)?;
        let pieces = values.into_iter().map(Piece::One).collect();
        let list = Ty::Array(Box::new(ty), Seal::Read, None);
        Ok(after(
            first,
            Some(Expr::new(Kind::Array(pieces), list, span)),
            span,
        ))
    }

    pub(crate) fn tuple_method(&mut self, on: Expr, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        self.tuple_stays(&on.ty, m)?;
        let method = m.property.name.as_str();
        if LATE.contains(&method) {
            return self.copied_first(m.object.span(), &format!(".{method}(...)"));
        }
        if WALKS.contains(&method) {
            self.tuple_walked(on)
        } else {
            let (first, _, on) = self.tuple_apart(on);
            let list = self.tuple_as_list(on())?;
            let span = list.span;
            Ok(after(vec![first], Some(list), span))
        }
    }

    pub(crate) fn read_last(&mut self, mut x: Expr) -> Expr {
        let span = x.span;
        let (Kind::Lib(_, args) | Kind::Call(_, args)) = &mut x.kind else {
            return x;
        };
        let [on, rest @ ..] = &mut args[..] else {
            return x;
        };
        if rest.iter().all(is_plain) {
            return x;
        }
        let Kind::After(first, list) = &mut on.kind else {
            return x;
        };
        let mut early = std::mem::take(first);
        let list = std::mem::replace(&mut **list, Expr::new(Kind::Null, Ty::NullLit, span));
        *on = list;
        for arg in rest {
            let at = self.new_local(arg.ty.clone());
            let held = Expr::new(Kind::Local(at), arg.ty.clone(), arg.span);
            let kind = StmtKind::Let(at, std::mem::replace(arg, held));
            early.push(Stmt { kind, span });
        }
        after(early, Some(x), span)
    }

    pub(crate) fn copied_first<T>(&self, tuple: Span, call: &str) -> C<T> {
        let copy = format!("[...{}]", self.text(tuple));
        fail_fix(
            tuple,
            "tuple-values",
            format!(
                "this goes over a list, and a tuple is kept in another form: copy it first, `{copy}{call}`"
            ),
            Some((tuple, copy)),
        )
    }

    pub(crate) fn tuple_walked(&mut self, x: Expr) -> C<Expr> {
        let span = x.span;
        let (first, tuple, on) = self.tuple_apart(x);
        let at = self.new_local(Ty::I64);
        let (mut values, ty) = self.tuple_values(&on, span)?;
        let count = values.len();
        let last = values.pop().expect("a tuple has a value");
        let read = self.by_place(values, at, last);
        let ty = Ty::Array(Box::new(ty), Seal::Read, None);
        let listed = Listed {
            tuple,
            first: vec![first],
            count,
            at,
            read,
        };
        Ok(Expr::new(Kind::Listed(Box::new(listed)), ty, span))
    }

    fn by_place(&self, values: Vec<Expr>, place: LocalId, rest: Expr) -> Expr {
        let (ty, span) = (rest.ty.clone(), rest.span);
        values.into_iter().enumerate().rfold(rest, |x, (i, value)| {
            let at = Expr::new(Kind::Local(place), Ty::I64, span);
            let i = Expr::new(Kind::Int(i as i128), Ty::I64, span);
            let is = Kind::Compare(BinaryOperator::StrictEquality, Box::new(at), Box::new(i));
            let is = Expr::new(is, Ty::Bool, span);
            let value = self.convert(value, &ty);
            Expr::new(Kind::Pick(Box::new([is, value, x])), ty.clone(), span)
        })
    }

    fn tuple_stays(&self, on: &Ty, m: &'s StaticMemberExpression<'s>) -> C<()> {
        let method = m.property.name.as_str();
        let (name, text) = (self.name(on), self.text(m.object.span()));
        let say = if RESIZES.contains(&method) {
            format!(
                "`{method}` changes how many values there are, and {name} always has the same number: make it a list, `T[]`"
            )
        } else if REORDERS.contains(&method) {
            format!(
                "`{method}` changes a list in place, and in {name} each value keeps its own place: change a copy, `[...{text}].{method}(...)`"
            )
        } else {
            return Ok(());
        };
        fail(m.property.span, "tuple-values", say)
    }

    pub(crate) fn tuple_by_place(&mut self, on: Expr, at: Expr, span: Span) -> C<Expr> {
        let (mut first, on) = self.held_tuple(on, span);
        let (values, ty) = self.tuple_values(&on, span)?;
        let place = self.new_local(Ty::I64);
        let kind = StmtKind::Let(place, at);
        first.push(Stmt { kind, span });
        let maybe = ty.or_null();
        let none = Expr::new(Kind::Null, maybe, span);
        let x = self.by_place(values, place, none);
        self.assumed_there.insert(span);
        Ok(after(first, Some(x), span))
    }

    pub(crate) fn list_as_tuple(&mut self, list: Expr, want: &Ty, span: Span) -> C<Expr> {
        let text = self.text(list.span);
        if !self.made_now(&list) {
            return fail_fix(
                list.span,
                "as-checks-one-value",
                format!(
                    "a list is kept in another form than {}, so this makes a new one, and a change of one would not be seen in the other: copy it, `[...{text}]`",
                    self.name(want)
                ),
                Some((list.span, format!("[...{text}]"))),
            );
        }
        let (st, _) = self.t.tuple(want).expect("a list is read as a tuple");
        let parts: Vec<Ty> = self.t.fields(st).iter().map(|(_, t)| t.clone()).collect();
        let el = Fact::element(&list.ty);
        let (mut first, on) = self.held_tuple(list, span);
        let count = Expr::new(Kind::Lib(Lib::Length, vec![on()]), Ty::I64, span);
        let want_count = Expr::new(Kind::Int(parts.len() as i128), Ty::I64, span);
        let op = BinaryOperator::StrictEquality;
        let same = Kind::Compare(op, Box::new(count), Box::new(want_count));
        let same = Expr::new(same, Ty::Bool, span);
        let test = Kind::Lib(Lib::Assert, vec![same]);
        let kind = StmtKind::Expr(Expr::new(test, Ty::Void, span));
        first.push(Stmt { kind, span });
        let mut values = vec![];
        for (i, part) in parts.iter().enumerate() {
            let at = Expr::new(Kind::Int(i as i128), Ty::I64, span);
            let kind = Kind::Index(Box::new(on()), Box::new(at));
            let maybe = el.clone().or_null();
            let x = Expr::new(kind, maybe.ty, span).with(maybe.known);
            let x = match el.ty.nil() {
                Some(_) => x,
                None => self.asserted(x, span)?,
            };
            values.push(Part::Field(i, self.cast_part(x, part, span)?));
        }
        let made = Expr::new(Kind::Object(values), Ty::Struct(st, Ro::Mut), span);
        Ok(after(first, Some(made), span))
    }

    fn cast_part(&self, x: Expr, want: &Ty, span: Span) -> C<Expr> {
        let Err(why) = self.goes_in(&x, want, span, false) else {
            return Ok(self.convert(x, want));
        };
        if !self.t.castable(&x.ty, want) {
            return Err(why);
        }
        Ok(Expr::new(
            Kind::Cast(Box::new(x), want.clone()),
            want.clone().opened().0,
            span,
        ))
    }

    fn made_now(&self, x: &Expr) -> bool {
        match &x.kind {
            Kind::Array(_) => true,
            Kind::Each(each) => match each.op {
                EachOp::Map | EachOp::Filter | EachOp::ToSorted => true,
                EachOp::Sort => self.made_now(&each.list),
                _ => false,
            },
            Kind::Lib(Lib::Slice | Lib::ToReversed | Lib::Text(StrOp::Split), _) => true,
            Kind::Lib(Lib::Reverse, args) => self.made_now(&args[0]),
            Kind::Call(f, args) => match self.library_name(*f) {
                Some("tsw$Array$sort$texts" | "tsw$Array$fill") => self.made_now(&args[0]),
                Some(name) => MAKERS.contains(&name),
                None => false,
            },
            Kind::After(_, x) => self.made_now(x),
            _ => false,
        }
    }

    fn library_name(&self, f: FuncId) -> Option<&'s str> {
        let mut made = self.fn_insts.iter();
        let ((name, _), _) = made.find(|(_, to)| **to == Target::Func(f))?;
        Some(name)
    }
}

fn is_plain(x: &Expr) -> bool {
    matches!(
        x.kind,
        Kind::Local(_)
            | Kind::Int(_)
            | Kind::Float(_)
            | Kind::Str(_)
            | Kind::Lit(_)
            | Kind::Bool(_)
    )
}
