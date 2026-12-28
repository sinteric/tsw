use std::collections::BTreeSet;

use crate::ir::{Expr, Kind, Lib, Moved, Part, Piece, Wait};
use crate::mixes::unfolded;
use crate::types::Ty;
use crate::typetab::Types;
use crate::visit::each_part;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Widening {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) turn: Turn,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turn {
    Number,
    Fields(Vec<String>),
    Whole,
    Part,
    Passed(Vec<usize>),
    Gives,
}

pub(crate) type Widenings = BTreeSet<Widening>;

fn whole(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => whole(t),
        t => t.int().is_some(),
    }
}

fn number(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => number(t),
        t => *t == Ty::F64,
    }
}

fn turns_number(x: &Expr) -> bool {
    matches!(&x.kind, Kind::Fit(from) if whole(&from.ty) && number(&x.ty))
}

fn turned(x: &Expr) -> Option<&Expr> {
    let Kind::Fit(from) = &x.kind else {
        return None;
    };
    if turns_number(x) {
        return Some(from);
    }
    turned(from)
}

fn passes(x: &Expr) -> Vec<usize> {
    let args = match &x.kind {
        Kind::Call(_, args) | Kind::Host(_, args) | Kind::Inline(_, args) => &args[..],
        Kind::CallValue(_, args) => &args[..],
        Kind::Await(w) => match &**w {
            Wait::Value(_, args) => &args[..],
            _ => &[],
        },
        _ => &[],
    };
    let turned = args.iter().enumerate();
    let turned = turned.filter(|(_, a)| turns_number(a) && a.span == x.span);
    turned.map(|(i, _)| i).collect()
}

fn passed_call(x: &Expr) -> bool {
    match &x.kind {
        Kind::CallValue(f, _) => f.span == x.span,
        Kind::Await(w) => matches!(&**w, Wait::Value(f, _) if f.span == x.span),
        _ => false,
    }
}

fn whole_part(from: &Ty, to: &Ty) -> bool {
    match (from.there(), unfolded(to).there()) {
        (Ty::Mix(from), Ty::Mix(to)) => from.iter().any(whole) && to.contains(&Ty::F64),
        _ => false,
    }
}

fn listed(p: &Piece) -> Option<&Expr> {
    let Piece::One(x) = p else {
        return None;
    };
    match &x.kind {
        Kind::Object(parts) => parts.iter().find_map(|p| match p {
            Part::Field(_, x) => turned(x),
            _ => None,
        }),
        _ => turned(x),
    }
}

fn field_read(t: &Types, x: &Expr) -> Option<String> {
    match &x.kind {
        Kind::Field(on, i) if on.span == x.span => {
            Some(t.fields(t.members(&on.ty)[0])[*i].0.clone())
        }
        Kind::Narrow(from, _) => field_read(t, from),
        _ => None,
    }
}

fn copied(t: &Types, from: &Ty, to: &Ty, pairs: &[Moved]) -> Vec<String> {
    let (a, b) = (t.fields(t.members(from)[0]), t.fields(t.members(to)[0]));
    let wider = pairs
        .iter()
        .filter(|m| whole(&a[m.from].1) && number(&b[m.to].1));
    wider.map(|m| a[m.from].0.clone()).collect()
}

pub(crate) fn note(t: &Types, x: &Expr, out: &mut Widenings) {
    let mut add = |from: &Expr, turn: Turn| {
        out.insert(Widening {
            start: from.span.start,
            end: from.span.end,
            turn,
        });
    };
    let passed = passes(x);
    if !passed.is_empty() {
        add(x, Turn::Passed(passed));
    }
    match &x.kind {
        Kind::Fit(from) if turns_number(x) && passed_call(from) => add(from, Turn::Gives),
        Kind::Fit(from) if turns_number(x) => add(from, Turn::Number),
        Kind::Fit(from) if whole_part(&from.ty, &x.ty) => add(from, Turn::Part),
        Kind::Keyed(k) => {
            if let Some(from) = k.arms.iter().find_map(|(_, x)| turned(x)) {
                add(from, Turn::Part);
            }
        }
        Kind::Array(pieces) => {
            for from in pieces.iter().filter_map(listed) {
                match field_read(t, from) {
                    Some(name) if from.span != x.span => add(from, Turn::Fields(vec![name])),
                    Some(_) if from.ty.int().is_some() => add(from, Turn::Part),
                    _ => {}
                }
            }
        }
        Kind::Pick(parts) => {
            let mut read = parts[1..].iter().filter_map(turned);
            let own = |from: &&Expr| from.span == x.span && field_read(t, from).is_some();
            if let Some(from) = read.find(own) {
                add(from, Turn::Part);
            }
        }
        Kind::Lib(Lib::Whole, from) => add(&from[0], Turn::Whole),
        Kind::Object(parts) => {
            for p in parts {
                let (Part::Some(from, pairs) | Part::Rest(from, pairs)) = p else {
                    continue;
                };
                let fields = copied(t, &from.ty, &x.ty, pairs);
                if !fields.is_empty() {
                    add(from, Turn::Fields(fields));
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn in_expr(t: &Types, x: &Expr, out: &mut Widenings) {
    each_part(x, |x| note(t, x, out));
}
