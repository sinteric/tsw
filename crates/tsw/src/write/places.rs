use std::collections::{HashMap, HashSet};

use crate::check::Checked;
use crate::ir::{Expr, Kind, Part, Piece};
use crate::types::Ty;
use crate::typetab::Types;
use crate::visit::each_expr;
use crate::widenings::{self, Widenings};

use super::Out;
use super::crossing::Crossing;

type Field = (usize, usize);

#[derive(Default)]
pub(crate) struct Places {
    slots: HashMap<usize, Vec<u32>>,
    sizes: HashMap<usize, u32>,
}

struct Links<'a> {
    t: &'a Types,
    up: HashMap<Field, Field>,
    seen: HashSet<(usize, usize)>,
    unions: HashSet<usize>,
}

fn holds_objects(t: &Ty) -> bool {
    match t {
        Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) => true,
        Ty::Array(t, ..) | Ty::Null(t, _) => holds_objects(t),
        _ => false,
    }
}

impl Links<'_> {
    fn root(&self, mut f: Field) -> Field {
        while let Some(up) = self.up.get(&f) {
            if *up == f {
                break;
            }
            f = *up;
        }
        f
    }

    fn link(&mut self, a: Field, b: Field) {
        let (a, b) = (self.root(a), self.root(b));
        let (low, high) = if a < b { (a, b) } else { (b, a) };
        self.up.insert(low, low);
        self.up.insert(high, low);
    }

    fn types(&mut self, a: &Ty, b: &Ty) {
        match (a, b) {
            (Ty::Null(a, _), b) => self.types(a, b),
            (a, Ty::Null(b, _)) => self.types(a, b),
            (Ty::Array(a, ..), Ty::Array(b, ..)) => self.types(a, b),
            (Ty::Mix(..), b) => {
                for a in self.t.parts(a) {
                    self.types(&a, b);
                }
            }
            (a, Ty::Mix(..)) => {
                for b in self.t.parts(b) {
                    self.types(a, &b);
                }
            }
            (a, b) if holds_objects(a) && holds_objects(b) => {
                let to = self.t.members(b);
                for a in self.t.members(a) {
                    for b in &to {
                        self.structs(a, *b);
                    }
                }
            }
            _ => {}
        }
    }

    fn structs(&mut self, a: usize, b: usize) {
        if a == b || !self.seen.insert((a.min(b), a.max(b))) {
            return;
        }
        let t = self.t;
        for (j, (name, to)) in t.fields(b).iter().enumerate() {
            if let Some(i) = t.field_named(a, name) {
                self.link((a, i), (b, j));
                self.types(&t.fields(a)[i].1, to);
            }
        }
    }

    fn unions_in(&mut self, t: &Ty) {
        match t {
            Ty::Union(u, _) | Ty::Cases(u, ..) if self.unions.insert(*u) => {
                let all = &self.t.unions[*u].variants;
                for (k, a) in all.iter().enumerate() {
                    for b in &all[..k] {
                        self.structs(*a, *b);
                    }
                }
            }
            Ty::Array(t, ..) | Ty::Null(t, _) => self.unions_in(t),
            Ty::Mix(..) => {
                for t in self.t.parts(t) {
                    self.unions_in(&t);
                }
            }
            _ => {}
        }
    }

    fn seen_in(&mut self, x: &Expr) {
        self.unions_in(&x.ty);
        match &x.kind {
            Kind::Fit(from) => self.types(&from.ty, &x.ty),
            Kind::Cast(from, to) => self.types(&from.ty, to),
            Kind::Object(parts) => {
                for p in parts {
                    let (Part::Some(from, pairs) | Part::Rest(from, pairs)) = p else {
                        continue;
                    };
                    let (a, b) = (self.t.members(&from.ty)[0], self.t.members(&x.ty)[0]);
                    for m in pairs {
                        self.types(&self.t.fields(a)[m.from].1, &self.t.fields(b)[m.to].1);
                    }
                }
            }
            Kind::Array(pieces) => {
                for p in pieces {
                    if let Piece::Spread(from) = p {
                        self.types(&from.ty, &x.ty);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Places {
    pub(crate) fn of(checked: &Checked, crossing: &Crossing) -> (Places, Widenings) {
        let t = &checked.types;
        let mut widenings = checked.widenings.clone();
        let mut links = Links {
            t,
            up: HashMap::new(),
            seen: HashSet::new(),
            unions: HashSet::new(),
        };
        for f in checked.funcs.iter().flatten() {
            for l in &f.locals {
                links.unions_in(&l.ty);
            }
            each_expr(f, |x| {
                links.seen_in(x);
                widenings::note(t, x, &mut widenings);
            });
        }
        for c in &t.classes {
            if let Some(base) = c.base {
                links.structs(c.st, t.classes[base].st);
            }
        }
        for (st, def) in t.structs.iter().enumerate() {
            if let Some(whole) = def.part_of {
                links.structs(whole, st);
            }
        }
        for u in 0..t.unions.len() {
            links.unions_in(&Ty::Union(u, crate::types::Ro::Mut));
        }
        for (a, b) in crossing.alike() {
            let (a, b) = (&t.fns[a], &t.fns[b]);
            let parts = a.params.iter().zip(&b.params);
            for (a, b) in parts.chain([(&a.ret, &b.ret)]) {
                links.types(a, b);
            }
        }
        (Places::placed(&links), widenings)
    }

    fn placed(links: &Links<'_>) -> Places {
        let t = links.t;
        let mut classes: HashMap<Field, Vec<Field>> = HashMap::new();
        for f in links.up.keys() {
            classes.entry(links.root(*f)).or_default().push(*f);
        }
        let mut roots: Vec<Field> = classes.keys().copied().collect();
        roots.sort_unstable();
        let mut taken: HashMap<usize, Vec<bool>> = HashMap::new();
        let mut at: HashMap<Field, u32> = HashMap::new();
        for root in roots {
            let all = &classes[&root];
            let width = |f: &Field| t.fields(f.0)[f.1].1.slots() as usize;
            let free = |slot: usize| {
                all.iter().all(|f| {
                    let used = taken.get(&f.0);
                    let hit = |k: usize| used.is_some_and(|u| u.get(k) == Some(&true));
                    !(slot..slot + width(f)).any(hit)
                })
            };
            let slot = (0..).find(|s| free(*s)).expect("slots do not run out");
            for f in all {
                take(taken.entry(f.0).or_default(), slot, width(f));
                at.insert(*f, slot as u32);
            }
        }
        let mut out = Places::default();
        for (st, mut used) in taken {
            let mut slots = vec![];
            for (i, (_, ty)) in t.fields(st).iter().enumerate() {
                let width = ty.slots() as usize;
                let own = at.get(&(st, i)).copied().unwrap_or_else(|| {
                    let free = |s: &usize| !(*s..s + width).any(|k| used.get(k) == Some(&true));
                    let slot = (0..).find(free).expect("slots do not run out");
                    take(&mut used, slot, width);
                    slot as u32
                });
                slots.push(own);
            }
            out.sizes.insert(st, 8 * used.len() as u32);
            out.slots.insert(st, slots);
        }
        out
    }
}

fn take(used: &mut Vec<bool>, slot: usize, width: usize) {
    if used.len() < slot + width {
        used.resize(slot + width, false);
    }
    used[slot..slot + width].fill(true);
}

impl Out<'_> {
    pub(crate) fn field_off(&self, st: usize, i: usize) -> u32 {
        match self.places.slots.get(&st) {
            Some(slots) => 8 * slots[i],
            None => 8 * slots_of(&self.t.fields(st)[..i]),
        }
    }

    pub(crate) fn struct_size(&self, st: usize) -> u32 {
        let size = match self.places.sizes.get(&st) {
            Some(size) => *size,
            None => 8 * slots_of(self.t.fields(st)),
        };
        size.max(8)
    }
}

fn slots_of(fields: &[(String, Ty)]) -> u32 {
    fields.iter().map(|(_, t)| t.slots()).sum()
}
