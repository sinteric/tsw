use std::f64::consts;

use oxc_ast::ast::{
    BinaryExpression, CallExpression, Expression, IdentifierReference, StaticMemberExpression,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, MathOp, Piece, Target};
use crate::known::{Known, Value};
use crate::syntax::{ident_of, unparen};
use crate::types::{Num, Ty};

use super::calls::takes;
use super::chain::is_equal;
use super::flow::Fact;
use super::given::{CONSOLE, LEVELS};
use super::json::JSON;
use super::library::Called;
use super::powers::REAL;
use super::rest::Args;
use super::widen::mixed;
use super::{C, Check, fail, fail_fix};

const OBJECT: [&str; 6] = [
    "entries",
    "fromEntries",
    "groupBy",
    "hasOwn",
    "keys",
    "values",
];
const SPACES: [&str; 8] = [
    "Math", "Number", "String", "Array", "Map", "Object", CONSOLE, JSON,
];
const MAX_SAFE: i128 = (1 << 53) - 1;

enum Constant {
    Whole(i128),
    Real(f64),
}

fn constant(space: &str, name: &str) -> Option<Constant> {
    use Constant::{Real, Whole};
    Some(match (space, name) {
        ("Math", "PI") => Real(consts::PI),
        ("Math", "E") => Real(consts::E),
        ("Math", "LN2") => Real(consts::LN_2),
        ("Math", "LN10") => Real(consts::LN_10),
        ("Math", "LOG2E") => Real(consts::LOG2_E),
        ("Math", "LOG10E") => Real(consts::LOG10_E),
        ("Math", "SQRT2") => Real(consts::SQRT_2),
        ("Math", "SQRT1_2") => Real(consts::FRAC_1_SQRT_2),
        ("Number", "MAX_SAFE_INTEGER") => Whole(MAX_SAFE),
        ("Number", "MIN_SAFE_INTEGER") => Whole(-MAX_SAFE),
        ("Number", "EPSILON") => Real(f64::EPSILON),
        ("Number", "MAX_VALUE") => Real(f64::MAX),
        ("Number", "MIN_VALUE") => Real(f64::from_bits(1)),
        ("Number", "POSITIVE_INFINITY") => Real(f64::INFINITY),
        ("Number", "NEGATIVE_INFINITY") => Real(f64::NEG_INFINITY),
        ("Number", "NaN") => Real(f64::NAN),
        _ => return None,
    })
}

fn real(v: f64, exp: Option<&Ty>, span: Span) -> Expr {
    let single = exp.and_then(|t| t.there().num()) == Some(Num::F32);
    let ty = if single { Ty::Num(Num::F32) } else { Ty::F64 };
    let known = Some(Known::one(Value::num(v)));
    Expr::new(Kind::Float(v), ty, span).with(known)
}

fn nan_side<'s>(b: &'s BinaryExpression<'s>) -> Option<&'s Expression<'s>> {
    let nan = |e: &Expression<'_>| match unparen(e) {
        Expression::Identifier(id) => id.name == "NaN",
        Expression::StaticMemberExpression(m) => {
            m.property.name == "NaN"
                && matches!(&m.object, Expression::Identifier(id) if id.name == "Number")
        }
        _ => false,
    };
    match (nan(&b.left), nan(&b.right)) {
        (true, _) => Some(&b.right),
        (_, true) => Some(&b.left),
        _ => None,
    }
}

fn own_type(x: &Expr, spread: bool) -> Ty {
    match &x.ty {
        Ty::Array(..) if spread => Fact::element(&x.ty).ty,
        t => t.clone(),
    }
}

fn lowest(op: MathOp, ty: &Ty, span: Span) -> Expr {
    let n = ty.num().expect("Math compares numbers");
    let kind = match (op, n.is_float()) {
        (MathOp::Max, true) => Kind::Float(f64::NEG_INFINITY),
        (_, true) => Kind::Float(f64::INFINITY),
        (MathOp::Max, false) => Kind::Int(n.min()),
        (_, false) => Kind::Int(n.max()),
    };
    Expr::new(kind, ty.clone(), span)
}

pub(crate) fn called_only<T>(name: &str, span: Span) -> C<T> {
    let many = matches!(name, "Math.max" | "Math.min" | "Math.hypot");
    let given = if many { "a, b" } else { "x" };
    let made = format!("({given}) => {name}({given})");
    let fix = many.then(|| (span, format!("(a: number, b: number) => {name}(a, b)")));
    fail_fix(
        span,
        "no-detached-method",
        format!("`{name}` is called, not taken as a value: `{made}`"),
        fix,
    )
}

impl<'s> Check<'s> {
    pub(crate) fn space_of(&mut self, e: &'s Expression<'s>) -> C<Option<&'s str>> {
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(None);
        };
        let name = id.name.as_str();
        if !SPACES.contains(&name) {
            return Ok(None);
        }
        let own = self.in_library(id.span) || !(self.named_here(name) || self.hidden(id)?);
        Ok(own.then_some(name))
    }

    pub(super) fn named_here(&self, name: &str) -> bool {
        self.class_named(name).is_some() || self.value_here(name)
    }

    fn value_here(&self, name: &str) -> bool {
        self.const_decls.contains_key(name)
            || self.const_names.contains_key(name)
            || self.named_target(name).is_some()
    }

    pub(crate) fn hidden(&mut self, id: &'s IdentifierReference<'s>) -> C<bool> {
        Ok(self.value_here(&id.name) || self.lookup(id)?.is_some())
    }

    pub(crate) fn own_constant(&self, e: &Expression<'_>) -> bool {
        match e {
            Expression::Identifier(id) => {
                matches!(id.name.as_str(), "Infinity" | "NaN") && !self.named_here(&id.name)
            }
            Expression::StaticMemberExpression(m) => ident_of(&m.object)
                .is_some_and(|s| constant(s, &m.property.name).is_some() && !self.named_here(s)),
            _ => false,
        }
    }

    pub(crate) fn constant_of(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Option<Expr>> {
        let Some(space) = self.space_of(&m.object)? else {
            return Ok(None);
        };
        let name = m.property.name.as_str();
        match constant(space, name) {
            Some(Constant::Real(v)) => Ok(Some(real(v, exp, m.span))),
            Some(Constant::Whole(v)) => {
                let float = exp.is_some_and(|t| t.there() == &Ty::F64);
                if float {
                    return Ok(Some(real(v as f64, exp, m.span)));
                }
                let known = Some(Known::one(Value::num(v as f64)));
                let x = Expr::new(Kind::Int(v), Ty::I64, m.span).with(known);
                Ok(Some(Expr { loose: true, ..x }))
            }
            None if self.static_named(space, name) => {
                called_only(&format!("{space}.{name}"), m.span)
            }
            None => self.no_static(space, name, m.span),
        }
    }

    pub(crate) fn only_called(&self, m: &StaticMemberExpression<'_>) -> C<()> {
        let name = m.property.name.as_str();
        match ident_of(&m.object) {
            Some(space) if self.static_named(space, name) && !self.named_here(space) => {
                called_only(&format!("{space}.{name}"), m.span)
            }
            _ => Ok(()),
        }
    }

    fn static_named(&self, space: &str, name: &str) -> bool {
        let forms = ["number", "static", "copy"];
        space == "Math" && MathOp::of(name).is_some()
            || forms
                .iter()
                .any(|f| self.library_fn(space, &format!("{name}${f}")).is_some())
            || space == "Math" && self.library_fn(space, name).is_some()
            || space == "Map" && name == "groupBy"
            || space == CONSOLE && LEVELS.contains(&name)
            || space == "Object" && OBJECT.contains(&name)
            || space == JSON && matches!(name, "parse" | "stringify")
    }

    pub(crate) fn no_static<T>(&self, space: &str, name: &str, span: Span) -> C<T> {
        if space == "Math" {
            self.no_math(name, span)?;
        }
        let has = match space {
            "Math" => {
                "abs, acos, acosh, asin, asinh, atan, atan2, atanh, cbrt, ceil, cos, cosh, exp, expm1, floor, hypot, log, log10, log1p, log2, max, min, pow, round, sign, sin, sinh, sqrt, tan, tanh and trunc, and PI, E, LN2, LN10, LOG2E, LOG10E, SQRT2 and SQRT1_2"
            }
            "Number" => {
                "isFinite, isInteger, isNaN and isSafeInteger, and EPSILON, MAX_SAFE_INTEGER, MIN_SAFE_INTEGER, MAX_VALUE, MIN_VALUE, NaN, POSITIVE_INFINITY and NEGATIVE_INFINITY"
            }
            "String" => "fromCharCode and fromCodePoint",
            "Map" => "groupBy",
            CONSOLE => "debug, error, info, log and warn",
            JSON => "stringify, and `parseJson<T>(text)` reads a text",
            "Object" => "entries, fromEntries, groupBy, hasOwn, keys and values",
            _ => "from",
        };
        fail(
            span,
            "known-name",
            format!("`{space}` has no `{name}` here: it has {has}"),
        )
    }

    pub(crate) fn named_number(&self, name: &str, exp: Option<&Ty>, span: Span) -> Option<Expr> {
        match name {
            "Infinity" => Some(real(f64::INFINITY, exp, span)),
            "NaN" => Some(real(f64::NAN, exp, span)),
            _ => None,
        }
    }

    pub(crate) fn nan_test(&self, b: &'s BinaryExpression<'s>) -> C<()> {
        let Some(x) = nan_side(b) else {
            return Ok(());
        };
        let not = if is_equal(b.operator) { "" } else { "!" };
        let test = format!("{not}Number.isNaN({})", self.text(unparen(x).span()));
        fail_fix(
            b.span,
            "compare-with-nan",
            format!(
                "`NaN` is not equal to anything, itself included, so this always gives the same answer: `{test}`"
            ),
            Some((b.span, test)),
        )
    }

    pub(crate) fn static_call(
        &mut self,
        (space, m): (&'s str, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let name = m.property.name.as_str();
        let found = match space {
            "Array" => return self.array_static(c, m, args, exp),
            "Object" => return self.object_static(c, m, args, exp),
            CONSOLE => return self.console_call(m, c, args.counted()?),
            JSON => return self.json_static(c, m, args),
            "Math" if REAL.contains(&name) => return self.real_call(c, name, args, exp),
            "Math" => match self.library_fn(space, name) {
                Some(f) => {
                    self.takes_numbers(name, args)?;
                    Some(f)
                }
                None => return self.math_call(c, name, m.span, args, exp),
            },
            "Map" => self.library_fn(space, name).filter(|_| name == "groupBy"),
            "String" => self.library_fn(space, &format!("{name}$static")),
            _ if matches!(name, "parseInt" | "parseFloat") => {
                return self.loose_parse(c, name, args.counted()?);
            }
            _ => {
                let args = args.counted()?;
                let got = args.first().and_then(|a| self.tried(|s| s.expr(a, None)));
                let got = got.map(|x| x.ty);
                if let ([x], Some(got)) = (args, &got) {
                    self.tests_a_number(c, name, x, got)?;
                }
                let whole = got.is_some_and(|t| t.int().is_some());
                let form = if whole { "whole" } else { "number" };
                self.library_fn("Number", &format!("{name}${form}"))
            }
        };
        let Some(name) = found else {
            return self.no_static(space, name, m.span);
        };
        let called = Called {
            name,
            types: c.type_arguments.as_deref(),
            args,
            on: None,
            span: c.span,
        };
        self.library_function(called, exp)
    }

    fn takes_numbers(&mut self, name: &str, args: &Args<'s>) -> C<()> {
        for a in args.counted()? {
            let x = self.tried(|s| s.expr(a, None));
            if let Some(x) = x.filter(|x| x.ty.num().is_none()) {
                self.maybe_number(&x.ty, a.span(), name)?;
            }
        }
        Ok(())
    }

    pub(crate) fn number_test<T>(&self, c: &CallExpression<'_>, name: &str, n: usize) -> C<T> {
        if n != 1 {
            return takes(c.span, &format!("`{name}`"), 1);
        }
        fail_fix(
            c.span,
            "strict-parse",
            format!(
                "`{name}` does not exist here, because JavaScript's turns what it is given into a number first: `Number.{name}(x)` tests a number"
            ),
            Some((Span::empty(c.span.start), "Number.".to_owned())),
        )
    }

    fn spread_in(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        let x = self.expr(e, None)?;
        self.spread_list(x)
    }

    pub(crate) fn extreme_of(
        &mut self,
        c: &'s CallExpression<'s>,
        op: MathOp,
        args: &Args<'s>,
    ) -> C<Expr> {
        let method = if op == MathOp::Max { "max" } else { "min" };
        let hint = args.after(0).find(|(_, spread)| *spread);
        let hint = hint.and_then(|(e, _)| self.tried(|s| s.spread_in(e)));
        let hint = hint.map(|x| own_type(&x, true));
        let (mut items, mut all) = (vec![], None);
        for (e, spread) in args.after(0) {
            let x = match spread {
                true => self.spread_in(e)?,
                false => self.expr(e, hint.as_ref())?,
            };
            let one = own_type(&x, spread);
            let Ty::Num(n) = one else {
                self.maybe_number(&one, e.span(), method)?;
                unreachable!("a value that is not a number is refused")
            };
            let both = all.map_or(Some(n), |all| mixed(all, n));
            let Some(both) = both else {
                return self.mixed_numbers(c.span, all.unwrap_or(n), n);
            };
            all = Some(both);
            items.push((x, spread));
        }
        let ty = Ty::Num(all.expect("it has a value"));
        let plain = items.iter().any(|(_, spread)| !spread);
        let float = ty.num().is_some_and(Num::is_float);
        let mut found = (float || plain).then(|| lowest(op, &ty, c.span));
        if found.is_none() && items.len() > 1 {
            let lists = items.drain(..).map(|(x, _)| self.elements_as(x, &ty));
            let pieces = lists.map(Piece::Spread).collect();
            let list = Expr::new(Kind::Array(pieces), Ty::arr(ty.clone()), c.span);
            items.push((list, true));
        }
        for (x, spread) in items {
            found = Some(if spread {
                let list = self.elements_as(x, &ty);
                self.extreme_in(method, found, list, c.span)?
            } else {
                let x = self.convert(x, &ty);
                let first = found.expect("a plain value has one before it");
                let kind = Kind::Lib(Lib::Math(op), vec![first, x]);
                Expr::new(kind, ty.clone(), c.span)
            });
        }
        Ok(found.expect("it has a value"))
    }

    fn extreme_in(&mut self, method: &str, first: Option<Expr>, list: Expr, span: Span) -> C<Expr> {
        let ty = Fact::element(&list.ty).ty;
        let form = if first.is_some() { "more" } else { "only" };
        let name = self
            .library_fn("Math", &format!("{method}${form}"))
            .expect("the library finds the largest and the smallest");
        let Target::Func(func) = self.inst_fn(name, vec![ty.clone()], span)? else {
            unreachable!("the library is part of the program")
        };
        let sig = self.target_sig(Target::Func(func));
        let list = self.convert(list, sig.params.last().expect("it takes the list"));
        let args = first.into_iter().chain([list]).collect();
        Ok(Expr::new(Kind::Call(func, args), ty, span))
    }
}
