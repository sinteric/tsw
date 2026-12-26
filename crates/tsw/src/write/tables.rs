use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use crate::hash;
use crate::ir::Expr;
use crate::types::{Num, Ty};

use super::Out;
use super::fixed::{Fixed, inside};

const FEW: usize = 8;

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Bits(u64),
    Text(Rc<str>),
    Nothing,
}

impl Key {
    fn of(v: Fixed, t: &Ty) -> Option<Key> {
        let Some(v) = inside(v) else {
            return Some(Key::Nothing);
        };
        Some(match (v, t.there()) {
            (Fixed::Text(s), _) => Key::Text(s),
            (Fixed::Bits(b), Ty::Num(Num::F64)) => Key::float(f64::from_bits(b)),
            (Fixed::Bits(b), Ty::Num(Num::F32)) => Key::float(f64::from(f32::from_bits(b as u32))),
            (Fixed::Bits(b), Ty::Num(n)) if n.bits() == 64 => Key::Bits(b),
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

impl<'c> Out<'c> {
    pub(crate) fn fixed_collection(&self, args: &'c [Expr], ty: &Ty) -> Option<Fixed> {
        let own = self.t.own(ty)?;
        let map = own.family() == "Map";
        let given = match args {
            [] => Fixed::List(Rc::new([])),
            [x] => self.fixed_value(x)?,
            _ => return None,
        };
        let Fixed::List(all) = self.whole(&given) else {
            return args.first().and_then(|x| self.t.own(&x.ty)).map(|_| given);
        };
        self.takes(all.len())?;
        let mut places: HashMap<Key, usize> = HashMap::new();
        let (mut keys, mut held, mut marks) = (vec![], vec![], vec![]);
        for one in all.iter() {
            let (key, value) = if map {
                (self.whole_part(one, 0)?, self.whole_part(one, 1)?)
            } else {
                (one.clone(), Fixed::Nothing)
            };
            let found = Key::of(key.clone(), &own.args[0])?;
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
        if map {
            parts.push(("held", Fixed::List(held.into())));
        }
        self.fixed_struct(st, parts)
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
        let minus = match t.there() {
            Ty::Num(Num::F64) => (-0.0_f64).to_bits(),
            Ty::Num(Num::F32) => u64::from((-0.0_f32).to_bits()),
            _ => return v,
        };
        match v {
            Fixed::Bits(b) if b == minus => Fixed::Bits(0),
            Fixed::There(inner) => Fixed::There(Box::new(self.kept_key(*inner, t))),
            v => v,
        }
    }
}
