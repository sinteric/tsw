use std::cmp::Ordering;
use std::fmt::{Display, LowerExp};

use oxc_ast::ast::BinaryOperator as B;

use crate::types::Num;

pub(crate) const MAX_FOLD: usize = 1 << 16;

fn digits<T: Display + LowerExp>(v: T) -> String {
    let text = format!("{v:e}");
    let (digits, power) = text.split_once('e').expect("`e` writes a power");
    let power: i32 = power.parse().expect("a power is a number");
    if (-6..21).contains(&power) {
        v.to_string()
    } else {
        format!("{digits}e{power:+}")
    }
}

fn special(v: f64) -> Option<&'static str> {
    match v {
        _ if v.is_nan() => Some("NaN"),
        f64::INFINITY => Some("Infinity"),
        f64::NEG_INFINITY => Some("-Infinity"),
        0.0 => Some("0"),
        _ => None,
    }
}

pub(crate) fn number_text(v: f64) -> String {
    special(v).map_or_else(|| digits(v), str::to_owned)
}

fn single_text(v: f32) -> String {
    special(f64::from(v)).map_or_else(|| digits(v), str::to_owned)
}

pub(crate) fn bits_text(n: Num, bits: u64) -> String {
    match n {
        Num::F64 => number_text(f64::from_bits(bits)),
        Num::F32 => single_text(f32::from_bits(bits as u32)),
        n => int(bits, n).to_string(),
    }
}

pub(crate) fn decimal_text(bytes: &[u8; 16]) -> String {
    let mut whole = [0; 16];
    whole[..12].copy_from_slice(&bytes[..12]);
    let scale = usize::from(bytes[12]);
    let mut text = u128::from_le_bytes(whole).to_string();
    if scale > 0 {
        text = format!("{text:0>width$}", width = scale + 1);
        text.insert(text.len() - scale, '.');
    }
    if bytes[15] & 0x80 != 0 {
        text.insert(0, '-');
    }
    text
}

fn int(bits: u64, n: Num) -> i128 {
    if n.signed() {
        i128::from(bits as i64)
    } else {
        i128::from(bits)
    }
}

fn int_step(op: B, n: Num, a: i128, b: i128) -> Option<i128> {
    let count = || u32::try_from(b).ok().filter(|k| *k < n.bits());
    match op {
        B::Addition => a.checked_add(b),
        B::Subtraction => a.checked_sub(b),
        B::Multiplication => a.checked_mul(b),
        B::Remainder => a.checked_rem(b),
        B::BitwiseAnd => Some(a & b),
        B::BitwiseOR => Some(a | b),
        B::BitwiseXOR => Some(a ^ b),
        B::ShiftLeft => Some(a << count()?),
        B::ShiftRight => Some(a >> count()?),
        _ => None,
    }
}

fn double_step(op: B, a: f64, b: f64) -> Option<f64> {
    Some(match op {
        B::Addition => a + b,
        B::Subtraction => a - b,
        B::Multiplication => a * b,
        B::Division => a / b,
        B::Remainder => a % b,
        _ => return None,
    })
}

fn single_step(op: B, a: f32, b: f32) -> Option<f32> {
    Some(match op {
        B::Addition => a + b,
        B::Subtraction => a - b,
        B::Multiplication => a * b,
        B::Division => a / b,
        B::Remainder => a % b,
        _ => return None,
    })
}

pub(crate) fn step(op: B, n: Num, a: u64, b: u64) -> Option<u64> {
    match n {
        Num::F64 => double_step(op, f64::from_bits(a), f64::from_bits(b)).map(f64::to_bits),
        Num::F32 => {
            let (a, b) = (f32::from_bits(a as u32), f32::from_bits(b as u32));
            single_step(op, a, b).map(|v| u64::from(v.to_bits()))
        }
        n => {
            let v = int_step(op, n, int(a, n), int(b, n))?;
            (n.min()..=n.max()).contains(&v).then_some(v as u64)
        }
    }
}

pub(crate) fn converted(from: Num, to: Num, bits: u64) -> Option<u64> {
    let float = match from {
        Num::F64 => Some(f64::from_bits(bits)),
        Num::F32 => Some(f64::from(f32::from_bits(bits as u32))),
        _ => None,
    };
    match (float, to) {
        (Some(v), Num::F64) => Some(v.to_bits()),
        (Some(v), Num::F32) => Some(u64::from((v as f32).to_bits())),
        (Some(v), to) => {
            let whole = v.trunc();
            let held = whole as i128;
            let fits = !v.is_nan() && (to.min()..=to.max()).contains(&held);
            fits.then_some(held as u64)
        }
        (None, Num::F64) => Some((int(bits, from) as f64).to_bits()),
        (None, Num::F32) => Some(u64::from((int(bits, from) as f32).to_bits())),
        (None, to) => {
            let v = int(bits, from);
            (to.min()..=to.max()).contains(&v).then_some(v as u64)
        }
    }
}

pub(crate) fn negated(n: Num, a: u64) -> Option<u64> {
    match n {
        Num::F64 => Some((-f64::from_bits(a)).to_bits()),
        Num::F32 => Some(u64::from((-f32::from_bits(a as u32)).to_bits())),
        n => step(B::Subtraction, n, 0, a),
    }
}

pub(crate) fn flipped(n: Num, a: u64) -> Option<u64> {
    if n.signed() {
        Some(!a)
    } else {
        (!n.is_float()).then(|| n.max() as u64 ^ a)
    }
}

pub(crate) fn order(n: Num, a: u64, b: u64) -> Option<Ordering> {
    match n {
        Num::F64 => f64::from_bits(a).partial_cmp(&f64::from_bits(b)),
        Num::F32 => f32::from_bits(a as u32).partial_cmp(&f32::from_bits(b as u32)),
        n => Some(int(a, n).cmp(&int(b, n))),
    }
}

pub(crate) fn compared(op: B, order: Option<Ordering>) -> Option<bool> {
    Some(match op {
        B::StrictEquality => order == Some(Ordering::Equal),
        B::StrictInequality => order != Some(Ordering::Equal),
        B::LessThan => order.is_some_and(Ordering::is_lt),
        B::LessEqualThan => order.is_some_and(Ordering::is_le),
        B::GreaterThan => order.is_some_and(Ordering::is_gt),
        B::GreaterEqualThan => order.is_some_and(Ordering::is_ge),
        _ => return None,
    })
}
