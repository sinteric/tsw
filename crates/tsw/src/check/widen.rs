use oxc_ast::ast::{
    ArrayExpressionElement, BindingIdentifier, CallExpression, Expression, NewExpression,
    ObjectPropertyKind,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::syntax::{flexible, unparen};
use crate::types::{Num, Ty};

use super::Check;
use super::infer::{Body, Code};
use super::objlit::key_name;

const MAX_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Field(String),
    Element,
}

#[derive(Clone)]
pub(crate) struct Origin<'s> {
    pub(crate) at: &'s Expression<'s>,
    pub(crate) path: Vec<Step>,
}

impl<'s> Origin<'s> {
    pub(crate) fn of(at: &'s Expression<'s>) -> Origin<'s> {
        Origin { at, path: vec![] }
    }

    pub(crate) fn part(&self, step: Step) -> Origin<'s> {
        let mut path = self.path.clone();
        path.push(step);
        Origin { at: self.at, path }
    }

    pub(crate) fn element(&self) -> Origin<'s> {
        self.part(Step::Element)
    }

    pub(crate) fn field(&self, name: &str) -> Origin<'s> {
        self.part(Step::Field(name.to_owned()))
    }
}

pub(crate) fn number_of(t: &Ty) -> Option<Ty> {
    match t {
        Ty::Num(n) if !n.is_float() => Some(Ty::F64),
        Ty::Null(t, n) => number_of(t).map(|t| t.or(Some(*n))),
        _ => None,
    }
}

pub(crate) fn mixed(a: Num, b: Num) -> Option<Num> {
    match (a, b) {
        (a, b) if a == b => Some(a),
        (Num::F64, n) | (n, Num::F64) if !n.is_float() => Some(Num::F64),
        _ => None,
    }
}

fn keeps_elements(method: &str) -> bool {
    matches!(
        method,
        "slice"
            | "filter"
            | "sort"
            | "toSorted"
            | "reverse"
            | "toReversed"
            | "splice"
            | "toSpliced"
            | "with"
            | "concat"
            | "fill"
    )
}

fn gives_element(method: &str) -> bool {
    matches!(method, "find" | "findLast" | "at" | "pop" | "shift")
}

fn with<'a>(first: Step, rest: &[Step], buf: &'a mut Vec<Step>) -> &'a [Step] {
    buf.push(first);
    buf.extend_from_slice(rest);
    buf
}

fn made_in<'s>(make: &'s Expression<'s>, path: &[Step]) -> Option<(&'s Expression<'s>, Vec<Step>)> {
    let (Step::Element, rest) = path.split_first()? else {
        return None;
    };
    let Expression::ArrowFunctionExpression(f) = unparen(make) else {
        return None;
    };
    match Code::Arrow(f, None).body() {
        Body::Value(e) => Some((e, rest.to_vec())),
        Body::Block(_) | Body::Passed(..) => None,
    }
}

fn makes(n: &NewExpression<'_>, class: &str) -> bool {
    let named = matches!(unparen(&n.callee), Expression::Identifier(id) if id.name == class);
    named && n.type_arguments.is_none()
}

fn map_part(method: &str, path: &[Step]) -> Option<Vec<Step>> {
    let of = |place: &str, rest: &[Step]| {
        let pair = [Step::Element, Step::Field(place.to_owned())];
        Some([&pair, rest].concat())
    };
    match (method, path) {
        ("get", rest) => of("1", rest),
        ("values", [Step::Element, rest @ ..]) => of("1", rest),
        ("keys", [Step::Element, rest @ ..]) => of("0", rest),
        ("entries", path) => Some(path.to_vec()),
        _ => None,
    }
}

impl<'s> Check<'s> {
    fn places(
        &self,
        at: &'s Expression<'s>,
        path: &[Step],
        depth: usize,
        one: bool,
    ) -> Option<Vec<&'s Expression<'s>>> {
        if depth > MAX_DEPTH {
            return None;
        }
        let at = unparen(at);
        let Some((first, rest)) = path.split_first() else {
            return Some(vec![at]);
        };
        let go = |e, path: &[Step]| self.places(e, path, depth + 1, one);
        let mut buf = vec![];
        match (at, first) {
            (Expression::ObjectExpression(o), Step::Field(name)) => {
                o.properties.iter().rev().find_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p) => {
                        let own = key_name(&p.key) == Some(name.as_str());
                        own.then(|| go(&p.value, rest)).flatten()
                    }
                    ObjectPropertyKind::SpreadProperty(s) => go(&s.argument, path),
                    ObjectPropertyKind::MethodProperty(_) => None,
                })
            }
            (Expression::ArrayExpression(a), Step::Element) => {
                let mut out = vec![];
                for el in &a.elements {
                    out.extend(match el {
                        ArrayExpressionElement::SpreadElement(s) => go(&s.argument, path)?,
                        ArrayExpressionElement::Elision(_) => return None,
                        el => go(el.to_expression(), rest)?,
                    });
                    if one {
                        break;
                    }
                }
                Some(out)
            }
            (Expression::ArrayExpression(a), Step::Field(name)) => {
                let el = a.elements.get(name.parse::<usize>().ok()?)?;
                go(el.as_expression()?, rest)
            }
            (Expression::ConditionalExpression(c), _) => {
                let mut out = go(&c.consequent, path)?;
                if !one {
                    out.extend(go(&c.alternate, path)?);
                }
                Some(out)
            }
            (Expression::LogicalExpression(l), _) => {
                let mut out = go(&l.right, path)?;
                if !one {
                    out.extend(go(&l.left, path)?);
                }
                Some(out)
            }
            (Expression::TSNonNullExpression(x), _) => go(&x.expression, path),
            (Expression::StaticMemberExpression(m), _) if self.read_from.contains_key(&m.span) => {
                go(self.read_from[&m.span], path)
            }
            (Expression::StaticMemberExpression(m), _) => {
                let own = Step::Field(m.property.name.to_string());
                go(&m.object, with(own, path, &mut buf))
            }
            (Expression::ComputedMemberExpression(c), _) => {
                go(&c.object, with(Step::Element, path, &mut buf))
            }
            (Expression::Identifier(id), _) => {
                let from = self.origin(self.symbol(id)?)?;
                go(from.at, &[from.path.as_slice(), path].concat())
            }
            (Expression::CallExpression(c), _) => {
                let (e, path) = self.made_by(c, path)?;
                go(e, &path)
            }
            (Expression::NewExpression(n), Step::Element) if makes(n, "Map") || makes(n, "Set") => {
                go(n.arguments.first()?.as_expression()?, path)
            }
            _ => None,
        }
    }

    fn made_by(
        &self,
        c: &'s CallExpression<'s>,
        path: &[Step],
    ) -> Option<(&'s Expression<'s>, Vec<Step>)> {
        let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
            return None;
        };
        if self.is_map(&m.object) {
            return Some((&m.object, map_part(m.property.name.as_str(), path)?));
        }
        let mut buf = vec![];
        let from_new = matches!(unparen(&m.object), Expression::NewExpression(_));
        let arg = |i: usize| c.arguments.get(i).and_then(|a| a.as_expression());
        match m.property.name.as_str() {
            "fill" if from_new => {
                let (Step::Element, rest) = path.split_first()? else {
                    return None;
                };
                Some((arg(0)?, rest.to_vec()))
            }
            "from" => match arg(1) {
                Some(make) => made_in(make, path),
                None => Some((arg(0)?, path.to_vec())),
            },
            "flatMap" => {
                let (e, rest) = made_in(arg(0)?, path)?;
                Some((e, with(Step::Element, &rest, &mut buf).to_vec()))
            }
            name if keeps_elements(name) => Some((&m.object, path.to_vec())),
            name if gives_element(name) => {
                Some((&m.object, with(Step::Element, path, &mut buf).to_vec()))
            }
            "reduce" | "reduceRight" if c.arguments.len() == 1 => {
                Some((&m.object, with(Step::Element, path, &mut buf).to_vec()))
            }
            "map" => made_in(arg(0)?, path),
            _ => None,
        }
    }

    fn is_map(&self, e: &'s Expression<'s>) -> bool {
        let mut e = unparen(e);
        for _ in 0..MAX_DEPTH {
            e = match e {
                Expression::NewExpression(n) => return makes(n, "Map"),
                Expression::Identifier(id) => {
                    let from = self.symbol(id).and_then(|sym| self.origin(sym));
                    match from.filter(|from| from.path.is_empty()) {
                        Some(from) => unparen(from.at),
                        None => return false,
                    }
                }
                _ => return false,
            };
        }
        false
    }

    fn origin(&self, sym: SymbolId) -> Option<&Origin<'s>> {
        self.origins[sym.index()].as_ref()
    }

    fn traced(&self, e: &'s Expression<'s>) -> bool {
        let mut e = unparen(e);
        loop {
            e = match e {
                Expression::StaticMemberExpression(m) if self.read_from.contains_key(&m.span) => {
                    return true;
                }
                Expression::StaticMemberExpression(m) => unparen(&m.object),
                Expression::ComputedMemberExpression(c) => unparen(&c.object),
                Expression::TSNonNullExpression(x) => unparen(&x.expression),
                Expression::Identifier(id) => {
                    return self
                        .symbol(id)
                        .is_some_and(|sym| self.origin(sym).is_some());
                }
                _ => return true,
            };
        }
    }

    pub(crate) fn note_origin(&mut self, b: &BindingIdentifier<'s>, from: Option<Origin<'s>>) {
        let (Some(sym), Some(from)) = (b.symbol_id.get(), from) else {
            return;
        };
        if from.path.is_empty() || self.traced(from.at) {
            self.origins[sym.index()] = Some(from);
        }
    }

    fn numbers_wanted(&self, have: &Ty, need: &Ty, path: &mut Vec<Step>, out: &mut Vec<Vec<Step>>) {
        if path.len() > MAX_DEPTH {
            return;
        }
        match (have, need) {
            (Ty::Num(a), Ty::Num(Num::F64)) if !a.is_float() => out.push(path.clone()),
            (Ty::Null(a, _), Ty::Null(b, _)) => self.numbers_wanted(a, b, path, out),
            (Ty::Null(a, _), b) => self.numbers_wanted(a, b, path, out),
            (a, Ty::Null(b, _)) => self.numbers_wanted(a, b, path, out),
            (Ty::Array(a, ..), Ty::Array(b, ..)) => {
                path.push(Step::Element);
                self.numbers_wanted(a, b, path, out);
                path.pop();
            }
            (Ty::Struct(a, _), Ty::Struct(b, _)) if a != b => {
                for (name, need) in self.t.fields(*b) {
                    let Some(p) = self.t.field_named(*a, name) else {
                        continue;
                    };
                    path.push(Step::Field(name.clone()));
                    self.numbers_wanted(&self.t.field(*a, p).1, need, path, out);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn widen(&mut self, from: &Origin<'s>, have: &Ty, need: &Ty) -> bool {
        let mut wanted = vec![];
        self.numbers_wanted(have, need, &mut vec![], &mut wanted);
        let mut marks: Vec<Span> = vec![];
        for w in wanted {
            let path = [from.path.as_slice(), &w].concat();
            let Some(all) = self.places(from.at, &path, 0, false) else {
                return false;
            };
            marks.extend(all.iter().map(|e| e.span()));
        }
        marks.retain(|s| !self.wide.contains(s));
        let new = !marks.is_empty();
        self.widened.extend(marks);
        new
    }

    pub(crate) fn keep_widened_in(&mut self, at: Span) -> bool {
        if !self.widened.iter().all(|s| at.contains_inclusive(*s)) {
            return false;
        }
        self.wide.extend(self.widened.drain(..));
        true
    }

    pub(crate) fn named_origin(&self, e: &'s Expression<'s>) -> Option<Origin<'s>> {
        let Expression::Identifier(id) = unparen(e) else {
            return None;
        };
        self.origin_of(self.symbol(id))
    }

    pub(crate) fn declared_at(&self, from: &Origin<'s>) -> Option<(u32, &'s str)> {
        if !from.path.is_empty() {
            return None;
        }
        let before = self.src.get(..from.at.span().start as usize)?.trim_end();
        let before = before.strip_suffix('=')?.trim_end();
        let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let start = before.trim_end_matches(part).len();
        let name = &before[start..];
        (!name.is_empty()).then_some((before.len() as u32, name))
    }

    pub(crate) fn origin_of(&self, sym: Option<SymbolId>) -> Option<Origin<'s>> {
        self.origin(sym?).cloned()
    }

    pub(crate) fn assumed(&self, ty: &Ty, span: Span) -> Expr {
        Expr::new(Kind::Null, ty.clone(), span)
    }

    pub(crate) fn as_widened(&self, at: Span, x: Expr) -> Expr {
        match number_of(&x.ty) {
            Some(t) if self.wide.contains(&at) => self.convert(x, &t),
            _ => x,
        }
    }

    pub(crate) fn loose(&self, e: &'s Expression<'s>, x: &Expr) -> bool {
        x.loose || x.ty == Ty::I64 && self.loose_code(e)
    }

    pub(crate) fn loose_code(&self, e: &'s Expression<'s>) -> bool {
        let e = unparen(e);
        matches!(
            e,
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_)
        ) && self.loose_origin(&Origin::of(e))
    }

    pub(crate) fn loose_origin(&self, from: &Origin<'s>) -> bool {
        if !self.traced(from.at) {
            return false;
        }
        let mut path = from.path.clone();
        let mut at = unparen(from.at);
        loop {
            at = match at {
                Expression::StaticMemberExpression(m) if self.read_from.contains_key(&m.span) => {
                    break;
                }
                Expression::StaticMemberExpression(m) => {
                    path.insert(0, Step::Field(m.property.name.to_string()));
                    unparen(&m.object)
                }
                Expression::ComputedMemberExpression(c) => {
                    path.insert(0, Step::Element);
                    unparen(&c.object)
                }
                _ => break,
            };
        }
        let all = self.places(at, &path, 0, true).unwrap_or_default();
        all.first().is_some_and(|e| flexible(self.src, e))
    }
}
