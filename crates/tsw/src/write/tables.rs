use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use crate::hash;
use crate::ir::{Expr, FuncId, Kind};
use crate::types::{Num, Own, Ro, Ty};

use super::Out;
use super::fixed::{Fixed, Thing, inside};

const FEW: usize = 8;

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Bits(u64),
    Text(Rc<str>),
    Nothing,
    Thing(Thing),
}

impl Key {
    fn of(out: &Out<'_>, v: Fixed, t: &Ty) -> Option<Key> {
        let Some(v) = inside(v) else {
            return Some(Key::Nothing);
        };
        if out.t.by_place(t) {
            return out.thing(&v).map(Key::Thing);
        }
        Some(match (v, t.there().num()) {
            (Fixed::Text(s), _) => Key::Text(s),
            (Fixed::Bits(b), Some(Num::F64)) => Key::float(f64::from_bits(b)),
            (Fixed::Bits(b), Some(Num::F32)) => Key::float(f64::from(f32::from_bits(b as u32))),
            (Fixed::Bits(b), Some(n)) if n.bits() == 64 => Key::Bits(b),
            (Fixed::Bits(b), _) => Key::Bits(u64::from(b as u32)),
            _ => return None,
        })
    }

    fn float(v: f64) -> Key {
        let v = if v.is_nan() { f64::NAN } else { v + 0.0 };
        Key::Bits(v.to_bits())
    }

    fn mark(&self) -> i32 {
        match self {
            Key::Bits(b) => hash::bits(*b),
            Key::Text(s) => hash::text(s),
            Key::Nothing => hash::NOTHING,
            Key::Thing(_) => 0,
        }
    }
}

fn slots(marks: &[i32]) -> Vec<i32> {
    if marks.len() <= FEW {
        return vec![];
    }
    let mut size = 16;
    while size * 3 < marks.len() * 8 {
        size *= 2;
    }
    let mut out = vec![0; size];
    for (i, mark) in marks.iter().enumerate() {
        let mut at = *mark as usize & (size - 1);
        while out[at] != 0 {
            at = (at + 1) & (size - 1);
        }
        out[at] = i as i32 + 1;
    }
    out
}

fn ints(all: &[i32]) -> Fixed {
    Fixed::List(all.iter().map(|v| Fixed::Bits(*v as u32 as u64)).collect())
}

fn whole_name(name: &str) -> Option<u32> {
    let n = name.parse::<u32>().ok().filter(|n| *n < u32::MAX)?;
    (n.to_string() == name).then_some(n)
}

impl<'c> Out<'c> {
    pub(crate) fn fixed_collection(&self, f: FuncId, args: &'c [Expr], ty: &Ty) -> Option<Fixed> {
        if let Some(own) = self.t.record(ty) {
            let pairs = self.fixed_pairs(f, args)?;
            return if own.kind == "Keyed" {
                self.fixed_keyed(pairs, ty, &own)
            } else {
                self.fixed_table(pairs, ty, &own)
            };
        }
        let own = self.t.own(ty)?;
        let map = own.family() == "Map";
        let given = match (self.library_name(f)?, args) {
            ("_new", []) => Fixed::List(Rc::new([])),
            ("_from" | "_copy", [x]) => self.fixed_value(x)?,
            _ => return None,
        };
        let Fixed::List(all) = self.whole(&given) else {
            return self.fixed_copy(&given);
        };
        let pairs = all.iter().map(|one| {
            Some(if map {
                (self.whole_part(one, 0)?, self.whole_part(one, 1)?)
            } else {
                (one.clone(), Fixed::Nothing)
            })
        });
        self.fixed_table(pairs.collect::<Option<_>>()?, ty, &own)
    }

    fn fixed_copy(&self, v: &Fixed) -> Option<Fixed> {
        match self.whole(v) {
            Fixed::Object(st, parts) => Some(Fixed::Object(*st, parts.iter().cloned().collect())),
            _ => None,
        }
    }

    fn fixed_table(&self, pairs: Vec<(Fixed, Fixed)>, ty: &Ty, own: &Own) -> Option<Fixed> {
        self.takes(pairs.len())?;
        let mut places: HashMap<Key, usize> = HashMap::new();
        let (mut keys, mut held, mut marks) = (vec![], vec![], vec![]);
        for (key, value) in pairs {
            let found = Key::of(self, key.clone(), &own.args[0])?;
            let mark = found.mark();
            match places.entry(found) {
                Entry::Occupied(at) => held[*at.get()] = value,
                Entry::Vacant(at) => {
                    at.insert(keys.len());
                    keys.push(self.kept_key(key, &own.args[0]));
                    held.push(value);
                    marks.push(mark);
                }
            }
        }
        let table = [
            ("keys", Fixed::List(keys.into())),
            ("slots", ints(&slots(&marks))),
            ("marks", ints(&marks)),
            ("moved", ints(&[])),
            ("walked", Fixed::Bits(1)),
            (
                "stale",
                Fixed::Bits(u64::from(self.t.by_place(&own.args[0]))),
            ),
        ];
        let Ty::Struct(st, _) = ty.plain() else {
            return None;
        };
        let at = self.t.field_named(st, "table")?;
        let Ty::Struct(inner, _) = &self.t.fields(st)[at].1 else {
            return None;
        };
        let table = self.fixed_struct(*inner, table)?;
        let mut parts = vec![("table", table)];
        if own.family() != "Set" {
            parts.push(("held", Fixed::List(held.into())));
        }
        self.fixed_struct(st, parts)
    }

    fn fixed_keyed(&self, pairs: Vec<(Fixed, Fixed)>, ty: &Ty, own: &Own) -> Option<Fixed> {
        self.takes(pairs.len())?;
        let ids = self.key_bits(&own.args[0])?;
        let mut order: Vec<usize> = vec![];
        let mut held = vec![Fixed::Nothing; ids.len()];
        for (key, value) in pairs {
            let rank = Self::rank_of(&key, &ids)?;
            if !order.contains(&rank) {
                order.push(rank);
            }
            held[rank] = value;
        }
        let names = self.t.key_names(&own.args[0])?;
        order.sort_by_key(|rank| whole_name(&names[*rank]).unwrap_or(u32::MAX));
        let order = order.iter().map(|k| Fixed::Bits(ids[*k]));
        let Ty::Struct(st, _) = ty.plain() else {
            return None;
        };
        let order = Fixed::List(order.collect());
        self.fixed_struct(st, [("order", order), ("held", Fixed::List(held.into()))])
    }

    pub(crate) fn fixed_rank(&self, key: &'c Expr) -> Option<usize> {
        let ids = self.key_bits(&key.ty)?;
        Self::rank_of(&self.fixed_value(key)?, &ids)
    }

    fn key_bits(&self, keys: &Ty) -> Option<Vec<u64>> {
        if let Ty::Nums(_, vals) = keys {
            return Some(vals.iter().map(|v| v.number() as i64 as u64).collect());
        }
        let ids = self.set_ids(keys.plain_lits()?);
        Some(ids.iter().map(|id| *id as u64).collect())
    }

    fn rank_of(key: &Fixed, ids: &[u64]) -> Option<usize> {
        match key {
            Fixed::Bits(id) => ids.iter().position(|k| k == id),
            _ => None,
        }
    }

    fn library_name(&self, f: FuncId) -> Option<&'c str> {
        let f = self.func(f);
        let name = f.name.split('<').next()?.rsplit('$').next()?;
        (f.span.start >= self.library).then_some(name)
    }

    fn fixed_pairs(&self, f: FuncId, args: &'c [Expr]) -> Option<Vec<(Fixed, Fixed)>> {
        let (on, more) = match (self.library_name(f)?, args) {
            ("_new", []) => return Some(vec![]),
            ("_copy", [x]) => return self.pairs_at(x),
            ("_from", [all]) => {
                let all = self.fixed_items(all)?;
                let pair = |one| Some((self.whole_part(one, 0)?, self.whole_part(one, 1)?));
                return all.iter().map(pair).collect();
            }
            ("_from", [keys, values]) => return self.zipped(keys, values),
            ("_with", [on, keys, values]) => (on, self.zipped(keys, values)?),
            ("set" | "_set", [on, key, value]) => {
                (on, vec![(self.fixed_value(key)?, self.fixed_value(value)?)])
            }
            ("_over" | "_some" | "_all", [on, x]) => (on, self.pairs_at(x)?),
            _ => return None,
        };
        let mut out = self.pairs_at(on)?;
        out.extend(more);
        Some(out)
    }

    fn pairs_at(&self, x: &'c Expr) -> Option<Vec<(Fixed, Fixed)>> {
        if let Kind::Call(f, args) = &x.kind
            && !self.fixed.contains_key(f)
        {
            return self.fixed_pairs(*f, args);
        }
        let v = self.fixed_value(x)?;
        let Fixed::Object(st, parts) = self.whole(&v) else {
            return None;
        };
        let part = |name| parts.get(self.t.field_named(*st, name)?);
        let held = self.listed(part("held")?)?;
        if let Some(table) = part("table") {
            let Fixed::Object(inner, table) = self.whole(table) else {
                return None;
            };
            let keys = self.listed(table.get(self.t.field_named(*inner, "keys")?)?)?;
            return Some(keys.iter().cloned().zip(held.iter().cloned()).collect());
        }
        let ids = self.key_bits(&self.t.own_at(*st, Ro::Mut)?.args[0])?;
        let pair = |key: &Fixed| Some((key.clone(), held[Self::rank_of(key, &ids)?].clone()));
        self.listed(part("order")?)?.iter().map(pair).collect()
    }

    fn zipped(&self, keys: &'c Expr, values: &'c Expr) -> Option<Vec<(Fixed, Fixed)>> {
        let (keys, values) = (self.fixed_items(keys)?, self.fixed_items(values)?);
        Some(keys.iter().cloned().zip(values.iter().cloned()).collect())
    }

    pub(crate) fn fixed_items(&self, x: &'c Expr) -> Option<Rc<[Fixed]>> {
        self.listed(&self.fixed_value(x)?)
    }

    fn listed(&self, v: &Fixed) -> Option<Rc<[Fixed]>> {
        match self.whole(v) {
            Fixed::List(all) => Some(Rc::clone(all)),
            _ => None,
        }
    }

    fn fixed_struct(
        &self,
        st: usize,
        parts: impl IntoIterator<Item = (&'static str, Fixed)>,
    ) -> Option<Fixed> {
        let unset = |t: &Ty| match t {
            Ty::Null(..) => Fixed::Nothing,
            _ => Fixed::Bits(0),
        };
        let mut out: Vec<Fixed> = self.t.fields(st).iter().map(|(_, t)| unset(t)).collect();
        for (name, v) in parts {
            out[self.t.field_named(st, name)?] = v;
        }
        Some(Fixed::Object(st, out.into()))
    }

    fn whole_part(&self, v: &Fixed, i: usize) -> Option<Fixed> {
        match self.whole(v) {
            Fixed::Object(_, parts) => parts.get(i).cloned(),
            _ => None,
        }
    }

    fn kept_key(&self, v: Fixed, t: &Ty) -> Fixed {
        let minus = match t.there().num() {
            Some(Num::F64) => (-0.0_f64).to_bits(),
            Some(Num::F32) => u64::from((-0.0_f32).to_bits()),
            _ => return v,
        };
        match v {
            Fixed::Bits(b) if b == minus => Fixed::Bits(0),
            Fixed::There(inner) => Fixed::There(Box::new(self.kept_key(*inner, t))),
            v => v,
        }
    }
}
