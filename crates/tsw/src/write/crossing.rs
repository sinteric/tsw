use std::collections::HashMap;

use crate::check::Checked;
use crate::crossed::Crossed;
use crate::types::Ty;
use crate::typetab::Types;
use crate::wit::{FuncType, Wit, call_export_name};

#[derive(Default)]
pub(crate) struct Crossing {
    pub(crate) fns: Vec<usize>,
    one: HashMap<usize, usize>,
}

impl Crossing {
    pub(crate) fn of(checked: &Checked) -> Crossing {
        let t = &checked.types;
        let mut all = Crossed::of(t, &checked.hosts, &checked.exports, &checked.funcs).fns;
        all.sort_unstable();
        let mut out = Crossing::default();
        let mut named = HashMap::new();
        for k in all {
            let first = *named.entry(call_export_name(&func_type(t, k))).or_insert(k);
            if first == k {
                out.fns.push(k);
            }
            out.one.insert(k, first);
        }
        out
    }

    pub(crate) fn one(&self, t: &Types, k: usize) -> Option<usize> {
        self.one.get(&t.bare_fn(k)).copied()
    }

    pub(crate) fn alike(&self) -> impl Iterator<Item = (usize, usize)> {
        let pairs = self.one.iter().map(|(k, first)| (*k, *first));
        pairs.filter(|(k, first)| k != first)
    }
}

pub(crate) fn func_type(t: &Types, k: usize) -> FuncType {
    match t.wit(&Ty::Fn(k)) {
        Some(Wit::Func(f)) => *f,
        _ => unreachable!("a function that crosses has a type there"),
    }
}
