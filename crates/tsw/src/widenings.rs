use std::collections::BTreeSet;

use crate::ir::{Expr, Func, Kind, Part};
use crate::types::Ty;
use crate::typetab::Types;
use crate::visit::{each_expr, each_part};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Widening {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) fields: Vec<String>,
}

pub(crate) type Widenings = BTreeSet<Widening>;

fn whole(t: &Ty) -> bool {
    match t {
        Ty::Null(t) => whole(t),
        t => t.int().is_some(),
    }
}

fn number(t: &Ty) -> bool {
    match t {
        Ty::Null(t) => number(t),
        t => *t == Ty::F64,
    }
}

fn copied(t: &Types, from: &Ty, to: &Ty, pairs: &[(usize, usize)]) -> Vec<String> {
    let (a, b) = (t.fields(t.members(from)[0]), t.fields(t.members(to)[0]));
    let wider = pairs
        .iter()
        .filter(|(i, j)| whole(&a[*i].1) && number(&b[*j].1));
    wider.map(|(i, _)| a[*i].0.clone()).collect()
}

fn note(t: &Types, x: &Expr, out: &mut Widenings) {
    let mut add = |from: &Expr, fields: Vec<String>| {
        out.insert(Widening {
            start: from.span.start,
            end: from.span.end,
            fields,
        });
    };
    match &x.kind {
        Kind::Fit(from) if whole(&from.ty) && number(&x.ty) => add(from, vec![]),
        Kind::Object(parts) => {
            for p in parts {
                let Part::Some(from, pairs) = p else { continue };
                let fields = copied(t, &from.ty, &x.ty, pairs);
                if !fields.is_empty() {
                    add(from, fields);
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn in_func(t: &Types, f: &Func, out: &mut Widenings) {
    each_expr(f, &mut |x| note(t, x, out));
}

pub(crate) fn in_expr(t: &Types, x: &Expr, out: &mut Widenings) {
    each_part(x, &mut |x| note(t, x, out));
}
