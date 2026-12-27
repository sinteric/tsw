use std::collections::BTreeSet;

use crate::ir::{Expr, Kind, Lib, Moved, Part};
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
    match &x.kind {
        Kind::Fit(from) if whole(&from.ty) && number(&x.ty) => add(from, Turn::Number),
        Kind::Lib(Lib::Whole, from) => add(&from[0], Turn::Whole),
        Kind::Object(parts) => {
            for p in parts {
                let Part::Some(from, pairs) = p else { continue };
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
