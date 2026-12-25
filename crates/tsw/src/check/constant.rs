use oxc_ast::ast::{
    BinaryExpression, BinaryOperator as B, Expression, TemplateLiteral, UnaryOperator,
};

use crate::known::{Known, Value};
use crate::syntax::unparen;

use super::{Check, Name};

const MAX_DEPTH: usize = 200;

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Num(bits) => Some(f64::from_bits(*bits)),
        _ => None,
    }
}

fn number_text(v: f64) -> String {
    let size = v.abs();
    if v == 0.0 || !v.is_finite() || (1e-6..1e21).contains(&size) {
        return match v {
            _ if v.is_nan() => "NaN".to_owned(),
            f64::INFINITY => "Infinity".to_owned(),
            f64::NEG_INFINITY => "-Infinity".to_owned(),
            _ => v.to_string(),
        };
    }
    let text = format!("{v:e}");
    match text.split_once('e') {
        Some((digits, power)) if !power.starts_with('-') => format!("{digits}e+{power}"),
        _ => text,
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        Value::Num(bits) => number_text(f64::from_bits(*bits)),
        Value::Bool(b) => b.to_string(),
    }
}

fn int32(v: f64) -> i32 {
    if v.is_finite() {
        v.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
    } else {
        0
    }
}

fn combined(op: B, l: &Value, r: &Value) -> Option<Value> {
    let (Some(a), Some(b)) = (number(l), number(r)) else {
        let whole = format!("{}{}", text(l), text(r));
        return (op == B::Addition).then(|| Value::Str(whole.into()));
    };
    let shift = int32(b) as u32 & 31;
    Some(Value::num(match op {
        B::Addition => a + b,
        B::Subtraction => a - b,
        B::Multiplication => a * b,
        B::Division => a / b,
        B::Remainder => a % b,
        B::BitwiseAnd => f64::from(int32(a) & int32(b)),
        B::BitwiseOR => f64::from(int32(a) | int32(b)),
        B::BitwiseXOR => f64::from(int32(a) ^ int32(b)),
        B::ShiftLeft => f64::from(int32(a) << shift),
        B::ShiftRight => f64::from(int32(a) >> shift),
        _ => return None,
    }))
}

impl<'s> Check<'s> {
    pub(crate) fn constant_text(&mut self, t: &'s TemplateLiteral<'s>) -> Option<Known> {
        let whole = self.template_value(t, 0)?;
        Some(Known::one(whole))
    }

    pub(crate) fn constant(&mut self, e: &'s Expression<'s>) -> Option<Value> {
        self.constant_at(e, 0)
    }

    fn template_value(&mut self, t: &'s TemplateLiteral<'s>, depth: usize) -> Option<Value> {
        let mut whole = String::new();
        for (i, q) in t.quasis.iter().enumerate() {
            whole.push_str(q.value.cooked.as_ref()?.as_str()?);
            if let Some(e) = t.expressions.get(i) {
                whole.push_str(&text(&self.constant_at(e, depth + 1)?));
            }
        }
        Some(Value::Str(whole.into()))
    }

    fn constant_at(&mut self, e: &'s Expression<'s>, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        match unparen(e) {
            Expression::NumericLiteral(n) => Some(Value::num(n.value)),
            Expression::StringLiteral(s) => Some(Value::Str(s.value.as_str()?.into())),
            Expression::TemplateLiteral(t) => self.template_value(t, depth),
            Expression::UnaryExpression(u) => {
                let v = number(&self.constant_at(&u.argument, depth + 1)?)?;
                match u.operator {
                    UnaryOperator::UnaryNegation => Some(Value::num(-v)),
                    UnaryOperator::BitwiseNot => Some(Value::num(f64::from(!int32(v)))),
                    _ => None,
                }
            }
            Expression::BinaryExpression(b) => self.constant_chain(b, depth),
            Expression::Identifier(id) => match self.lookup(id).ok()? {
                Some(Name::Var(v)) => v.fixed,
                Some(_) => None,
                None => {
                    let k = *self.const_names.get(id.name.as_str())?;
                    let def = self.consts[k].as_ref()?;
                    let init = def.init;
                    if def.written {
                        return None;
                    }
                    self.constant_at(init, depth + 1)
                }
            },
            _ => None,
        }
    }

    fn constant_chain(&mut self, b: &'s BinaryExpression<'s>, depth: usize) -> Option<Value> {
        let mut spine = vec![b];
        let mut first = &b.left;
        while let Expression::BinaryExpression(l) = first {
            spine.push(l);
            first = &l.left;
        }
        let mut v = self.constant_at(first, depth + 1)?;
        for b in spine.into_iter().rev() {
            let r = self.constant_at(&b.right, depth + 1)?;
            v = combined(b.operator, &v, &r)?;
        }
        Some(v)
    }
}
