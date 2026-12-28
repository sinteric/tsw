use std::collections::HashSet;
use std::rc::Rc;

use oxc_ast::ast::BinaryOperator as B;
use wasm_encoder::{Ieee32, Ieee64, Instruction as I, ValType};

use crate::folds;
use crate::ir::{
    Back, Bit, Expr, Func, FuncId, Kind, Lib, Moved, Part, Piece, Shape, Stands, Step, StmtKind,
    Target, Wait,
};
use crate::layout::ENV_TID;
use crate::mixes::unfolded;
use crate::types::{Num, Ro, Ty};
use crate::visit::{each_expr, each_stmt};

use super::errors::HEAD;
use super::nums::MAX_EXACT;
use super::{Out, Together};

pub(crate) const FIXED_ROOM: usize = 1 << 20;

#[derive(Clone)]
pub(crate) enum Fixed {
    Bits(u64),
    Text(Rc<str>),
    Dec([u8; 16]),
    Nothing,
    There(Box<Fixed>),
    Object(usize, Rc<[Fixed]>),
    Box(usize, Box<Fixed>, Ty),
    List(Rc<[Fixed]>),
    Held(FuncId),
    Regex(usize, usize),
    Function(FuncId),
    Ran(usize),
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
pub(crate) enum Thing {
    Named(Target),
    Made(FuncId),
    At(usize),
}

impl Thing {
    fn at(parts: &Rc<[Fixed]>) -> Thing {
        Thing::At(Rc::as_ptr(parts).cast::<u8>() as usize)
    }
}

pub(crate) fn inside(v: Fixed) -> Option<Fixed> {
    match v {
        Fixed::Nothing => None,
        Fixed::There(v) => Some(*v),
        v => Some(v),
    }
}

pub(crate) fn present(v: Fixed, t: &Ty) -> Fixed {
    if t.is_ptr() {
        v
    } else {
        Fixed::There(Box::new(v))
    }
}

fn text_step(op: B, a: &str, b: &str) -> Option<bool> {
    folds::compared(op, Some(a.encode_utf16().cmp(b.encode_utf16())))
}

fn same(op: B, equal: bool) -> Option<bool> {
    match op {
        B::StrictEquality => Some(equal),
        B::StrictInequality => Some(!equal),
        _ => None,
    }
}

fn add_calls(f: &Func, out: &mut Vec<FuncId>) {
    each_stmt(f, |s| {
        if let StmtKind::Wait(_, Wait::Call(f, _)) = &s.kind {
            out.push(*f);
        }
    });
    each_expr(f, |x| {
        let back = match &x.kind {
            Kind::Call(f, _) | Kind::Begin(f, _) | Kind::Closure(f) => return out.push(*f),
            Kind::Each(e) => &e.back,
            Kind::Walk(w) => &w.back,
            _ => return,
        };
        if let Back::Named(Target::Func(f)) = back {
            out.push(*f);
        }
    });
}

impl<'c> Out<'c> {
    pub(crate) fn fix_constants(&mut self) {
        self.used_constants();
        for f in 0..self.funcs.len() {
            if !self.constants.contains(&f) {
                continue;
            }
            let func = self.func(f);
            let [stmt] = &func.body[..] else { continue };
            if let StmtKind::Return(Some(x)) = &stmt.kind
                && let Some(v) = self.fixed_value(x)
            {
                self.fixed.insert(f, v);
            }
        }
    }

    pub(crate) fn left(&self) -> Vec<FuncId> {
        let all = self.constants.iter().copied();
        let mut left: Vec<FuncId> = all.filter(|f| !self.fixed.contains_key(f)).collect();
        left.sort_by_key(|f| {
            let start = self.func(*f).span.start;
            (start < self.library, start)
        });
        left
    }

    pub(crate) fn used_library(&mut self) {
        let own = |f: &Func| f.span.start >= self.library;
        let mut calls = vec![];
        let mut seen: HashSet<FuncId> = HashSet::new();
        for (k, f) in self.funcs.iter().enumerate() {
            let Some(f) = f else { continue };
            let left = matches!(f.shape, Shape::Constant)
                && (!self.constants.contains(&k) || self.fixed.contains_key(&k));
            if !left && !own(f) {
                add_calls(f, &mut calls);
            }
        }
        calls.extend(self.ran.functions());
        calls.extend(self.t.wires.values().flat_map(|w| [w.out, w.into]));
        calls.extend(self.together.iter().flat_map(Together::written));
        while let Some(k) = calls.pop() {
            let f = self.func(k);
            if own(f) && seen.insert(k) {
                add_calls(f, &mut calls);
            }
        }
        self.library_used = seen;
    }

    fn used_constants(&mut self) {
        let constant = |f: &Func| matches!(f.shape, Shape::Constant);
        let mut calls = vec![];
        for f in self.funcs.iter().flatten().filter(|f| !constant(f)) {
            add_calls(f, &mut calls);
        }
        let all = self.funcs.iter().enumerate();
        let own = all.filter_map(|(k, f)| Some((k, f.as_ref()?)));
        let own = own.filter(|(_, f)| constant(f) && f.span.start < self.library);
        calls.extend(own.map(|(k, _)| k));
        let mut seen: HashSet<FuncId> = HashSet::new();
        while let Some(f) = calls.pop() {
            if constant(self.func(f)) && seen.insert(f) {
                add_calls(self.func(f), &mut calls);
            }
        }
        self.constants = seen;
    }

    pub(crate) fn fixed_value(&self, x: &'c Expr) -> Option<Fixed> {
        Some(match (&x.kind, &x.ty) {
            (Kind::Int(v), _) => Fixed::Bits(*v as u64),
            (Kind::Float(v), Ty::Num(Num::F32)) => Fixed::Bits(u64::from((*v as f32).to_bits())),
            (Kind::Float(v), _) => Fixed::Bits(v.to_bits()),
            (Kind::Bool(b), _) => Fixed::Bits(u64::from(*b)),
            (Kind::Str(s), _) => Fixed::Text(s.as_str().into()),
            (Kind::Dec(bytes), _) => Fixed::Dec(*bytes),
            (Kind::Null, _) => Fixed::Nothing,
            (Kind::Regex(r), Ty::Struct(st, _)) => Fixed::Regex(*r, *st),
            (Kind::Closure(f), _) if self.caps(*f).is_empty() => Fixed::Function(*f),
            (Kind::Lit(k), t) => {
                let set = &self.t.lits[t.plain_lits()?];
                Fixed::Bits(self.lit_id(&set.members[*k]) as u64)
            }
            (Kind::Fit(from), to) => self.fixed_as(self.fixed_value(from)?, &from.ty, to)?,
            (Kind::Cast(from, to), _) => self.fixed_cast(self.fixed_value(from)?, &from.ty, to)?,
            (Kind::ToNum(a), Ty::Num(to)) => {
                Fixed::Bits(folds::converted(a.num()?, *to, self.fixed_bits(a)?)?)
            }
            (Kind::Neg(a), Ty::Num(n)) => Fixed::Bits(folds::negated(*n, self.fixed_bits(a)?)?),
            (Kind::Chain(a, steps), Ty::Num(n)) => self.fixed_chain(*n, a, steps)?,
            (Kind::Flip(a), Ty::Num(n)) => Fixed::Bits(folds::flipped(*n, self.fixed_bits(a)?)?),
            (Kind::Template(bits), _) => self.fixed_text(bits)?,
            (Kind::Join(parts), _) => self.fixed_join(parts)?,
            (Kind::Field(on, i), _) => self.fixed_field(on, *i)?,
            (Kind::Object(parts), ty) => self.fixed_object(ty, parts)?,
            (Kind::Array(pieces), _) => self.fixed_list(pieces)?,
            (Kind::Pick(all), _) => {
                let [test, yes, no] = &**all;
                self.fixed_value(if self.fixed_test(test)? { yes } else { no })?
            }
            (Kind::OrElse(two), ty) => match (inside(self.fixed_value(&two[0])?), ty) {
                (Some(v), Ty::Null(t, _)) => present(v, t),
                (Some(v), _) => v,
                (None, _) => self.fixed_value(&two[1])?,
            },
            (_, Ty::Bool) => Fixed::Bits(u64::from(self.fixed_flag(x)?)),
            (Kind::Call(f, _), _) if let Some(v) = self.fixed.get(f) => match v {
                Fixed::Bits(_) | Fixed::There(_) | Fixed::Nothing => v.clone(),
                Fixed::Text(_) | Fixed::Dec(_) => v.clone(),
                _ => Fixed::Held(*f),
            },
            (Kind::Call(f, args), ty) => self.fixed_collection(*f, args, ty)?,
            (Kind::Index(on, at), Ty::Null(t, _)) => {
                let at = self.fixed_bits(at)?;
                let all = self.fixed_items(on)?;
                let there = usize::try_from(at).ok().and_then(|i| all.get(i));
                there.map_or(Fixed::Nothing, |v| match v {
                    Fixed::Nothing | Fixed::There(_) => v.clone(),
                    v => present(v.clone(), t),
                })
            }
            (Kind::Lib(Lib::Whole, on), _) => {
                let (from, bits) = (on[0].num()?, self.fixed_bits(&on[0])?);
                let to = folds::converted(from, Num::I64, bits)?;
                let back = folds::converted(Num::I64, from, to)?;
                Fixed::Bits((back == bits).then_some(to)?)
            }
            (Kind::Lib(Lib::Rank, on), _) => Fixed::Bits(self.fixed_rank(&on[0])? as u64),
            (Kind::Lib(Lib::At, on), _) => {
                let i = usize::try_from(self.fixed_bits(&on[1])?).ok()?;
                self.fixed_items(&on[0])?.get(i)?.clone()
            }
            _ => return None,
        })
    }

    fn fixed_test(&self, x: &'c Expr) -> Option<bool> {
        Some(self.fixed_bits(x)? != 0)
    }

    fn fixed_flag(&self, x: &'c Expr) -> Option<bool> {
        match &x.kind {
            Kind::Not(a) => Some(!self.fixed_test(a)?),
            Kind::All(all) => {
                let all: Option<Vec<bool>> = all.iter().map(|x| self.fixed_test(x)).collect();
                Some(all?.into_iter().all(|on| on))
            }
            Kind::Any(all) => {
                let all: Option<Vec<bool>> = all.iter().map(|x| self.fixed_test(x)).collect();
                Some(all?.into_iter().any(|on| on))
            }
            Kind::IsNull(a, equal) => Some(inside(self.fixed_value(a)?).is_none() == *equal),
            Kind::Compare(op, a, b) => {
                let (l, r) = (self.fixed_value(a)?, self.fixed_value(b)?);
                match (l, r, &a.ty) {
                    (Fixed::Bits(l), Fixed::Bits(r), Ty::Num(n)) => {
                        folds::compared(*op, folds::order(*n, l, r))
                    }
                    (Fixed::Bits(l), Fixed::Bits(r), _) => same(*op, l == r),
                    (Fixed::Text(l), Fixed::Text(r), _) => text_step(*op, &l, &r),
                    (l, r, _) => same(*op, self.thing(&l)? == self.thing(&r)?),
                }
            }
            _ => None,
        }
    }

    pub(crate) fn thing(&self, v: &Fixed) -> Option<Thing> {
        Some(match self.whole(v) {
            Fixed::Object(_, parts) | Fixed::List(parts) => Thing::at(parts),
            Fixed::Function(f) => match (&self.func(*f).shape, self.stands.get(f)) {
                (Shape::Named { target, .. }, _) => Thing::Named(*target),
                (_, Some(Stands::Named(target))) => Thing::Named(*target),
                (_, Some(Stands::Marked | Stands::Wraps)) => return None,
                _ => Thing::Made(*f),
            },
            _ => return None,
        })
    }

    fn fixed_bits(&self, x: &'c Expr) -> Option<u64> {
        match self.fixed_value(x)? {
            Fixed::Bits(b) => Some(b),
            _ => None,
        }
    }

    fn fixed_chain(&self, n: Num, first: &'c Expr, steps: &'c [Step]) -> Option<Fixed> {
        let mut v = self.fixed_bits(first)?;
        for s in steps {
            v = folds::step(s.op, n, v, self.fixed_bits(&s.right)?)?;
        }
        Some(Fixed::Bits(v))
    }

    fn fits_in(&self, more: usize) -> Option<usize> {
        self.fixed_room.get().checked_sub(more)
    }

    pub(crate) fn takes(&self, more: usize) -> Option<()> {
        self.fixed_room.set(self.fits_in(more)?);
        Some(())
    }

    fn fixed_text(&self, bits: &'c [Bit]) -> Option<Fixed> {
        let mut out = String::new();
        for b in bits {
            match b {
                Bit::Text(s) => out.push_str(s),
                Bit::Value(x) => out.push_str(&self.text_at(x)?),
            }
            self.fits_in(out.len())?;
        }
        self.takes(out.len())?;
        Some(Fixed::Text(out.into()))
    }

    fn fixed_join(&self, parts: &'c [Expr]) -> Option<Fixed> {
        let mut out = String::new();
        for x in parts {
            out.push_str(&self.text_at(x)?);
            self.fits_in(out.len())?;
        }
        self.takes(out.len())?;
        Some(Fixed::Text(out.into()))
    }

    fn text_at(&self, x: &'c Expr) -> Option<Rc<str>> {
        match (self.fixed_value(x)?, &x.ty) {
            (Fixed::Box(_, v, part), _) => self.fixed_words(*v, &part),
            (v, t) => self.fixed_words(v, t),
        }
    }

    fn fixed_words(&self, v: Fixed, t: &Ty) -> Option<Rc<str>> {
        let text = match (v, t) {
            (Fixed::Text(s), _) => return Some(s),
            (Fixed::Bits(b), Ty::Num(n) | Ty::Nums(n, _)) => folds::bits_text(*n, b),
            (Fixed::Bits(b), Ty::Bool | Ty::Is(_)) => (b != 0).to_string(),
            (Fixed::Dec(bytes), _) => folds::decimal_text(&bytes),
            (v, t @ Ty::Lits(_)) => match self.fixed_as(v, t, &Ty::Str)? {
                Fixed::Text(s) => return Some(s),
                _ => return None,
            },
            _ => return None,
        };
        Some(text.into())
    }

    pub(crate) fn whole<'f>(&'f self, v: &'f Fixed) -> &'f Fixed {
        match v {
            Fixed::Held(f) => self.whole(&self.fixed[f]),
            v => v,
        }
    }

    fn fixed_field(&self, on: &'c Expr, i: usize) -> Option<Fixed> {
        let v = self.fixed_value(on)?;
        self.part_of(&v, &on.ty, i)
    }

    pub(crate) fn part_of(&self, v: &Fixed, on: &Ty, i: usize) -> Option<Fixed> {
        let Fixed::Object(st, parts) = self.whole(v) else {
            return None;
        };
        let name = &self.t.fields(self.t.members(on)[0])[i].0;
        parts.get(self.t.field_named(*st, name)?).cloned()
    }

    fn fixed_object(&self, ty: &Ty, parts: &'c [Part]) -> Option<Fixed> {
        let st = self.t.members(ty)[0];
        let fields = self.t.fields(st);
        let mut out = vec![Fixed::Nothing; fields.len()];
        for p in parts {
            match p {
                Part::Field(i, x) => out[*i] = self.fixed_value(x)?,
                Part::All(x) => {
                    let from = self.fixed_value(x)?;
                    for (i, to) in out.iter_mut().enumerate() {
                        *to = self.part_of(&from, ty, i)?;
                    }
                }
                Part::Some(x, pairs) | Part::Rest(x, pairs) => {
                    let from = self.fixed_value(x)?;
                    if matches!(from, Fixed::Nothing) {
                        continue;
                    }
                    for m in pairs {
                        let want = &fields[m.to].1;
                        self.fixed_move(&from, &x.ty, m, want, &mut out[m.to])?;
                    }
                }
            }
        }
        Some(Fixed::Object(st, out.into()))
    }

    fn fixed_move(
        &self,
        from: &Fixed,
        ty: &Ty,
        m: &Moved,
        want: &Ty,
        to: &mut Fixed,
    ) -> Option<()> {
        let own = &self.t.fields(self.t.members(ty)[0])[m.from].1;
        let v = self.part_of(from, ty, m.from)?;
        if !m.if_there || !matches!(v, Fixed::Nothing) {
            *to = self.fixed_as(v, own, want)?;
        }
        Some(())
    }

    fn fixed_list(&self, pieces: &'c [Piece]) -> Option<Fixed> {
        let mut out = vec![];
        for p in pieces {
            match p {
                Piece::One(x) => out.push(self.fixed_value(x)?),
                Piece::Spread(x) => {
                    let from = self.fixed_value(x)?;
                    let Fixed::List(all) = self.whole(&from) else {
                        return None;
                    };
                    self.takes(all.len())?;
                    out.extend(all.iter().cloned());
                }
            }
        }
        Some(Fixed::List(out.into()))
    }

    pub(crate) fn fixed_as(&self, v: Fixed, from: &Ty, to: &Ty) -> Option<Fixed> {
        let (from, to) = (&unfolded(from), &unfolded(to));
        Some(match (from, to) {
            (Ty::Lits(_), Ty::Lits(b)) => {
                let Fixed::Bits(id) = v else { return None };
                self.set_ids(*b).contains(&(id as i32)).then_some(v)?
            }
            (from @ Ty::Lits(_), Ty::Forms(_)) => {
                let text = self.fixed_as(v, from, &Ty::Str)?;
                self.fixed_as(text, &Ty::Str, to)?
            }
            (Ty::Str | Ty::Forms(_), Ty::Forms(all)) => {
                matches!(&v, Fixed::Text(s) if all.has(s)).then_some(v)?
            }
            (Ty::Lits(a), Ty::Str) => {
                let Fixed::Bits(id) = v else { return None };
                let mut all = self.t.lits[*a].members.iter();
                Fixed::Text(all.find(|m| self.lit_id(m) == id as i32)?.as_str().into())
            }
            (Ty::Str | Ty::Forms(_), Ty::Lits(b)) => {
                let Fixed::Text(s) = v else { return None };
                self.t.lit_index(*b, &s)?;
                Fixed::Bits(self.lit_id(&s) as u64)
            }
            (Ty::Bool, Ty::Is(b)) => {
                matches!(v, Fixed::Bits(x) if x == u64::from(*b)).then_some(v)?
            }
            (Ty::Never, _) => return None,
            _ if let (Some(a), Some(Num::F64)) = (from.int(), to.num()) => {
                let Fixed::Bits(x) = v else { return None };
                let v = if a.signed() {
                    i128::from(x as i64)
                } else {
                    i128::from(x)
                };
                let exact = v.unsigned_abs() <= MAX_EXACT as u128;
                Fixed::Bits(exact.then_some(v as f64)?.to_bits())
            }
            (Ty::Mix(..), Ty::Mix(..)) => self.fixed_mix(v, from, to)?,
            (Ty::Null(x, _), Ty::Null(y, _)) => match inside(v) {
                Some(v) => present(self.fixed_as(v, x, y)?, y),
                None => Fixed::Nothing,
            },
            (Ty::NullLit, Ty::Null(..)) => Fixed::Nothing,
            (from, Ty::Null(t, _)) => present(self.fixed_as(v, from, t)?, t),
            (from, Ty::Mix(..)) => self.fixed_box(v, from)?,
            _ => v,
        })
    }

    pub(crate) fn fixed_box(&self, v: Fixed, part: &Ty) -> Option<Fixed> {
        let sort = self.t.sort(part)?;
        Some(Fixed::Box(sort.boxed(), Box::new(v), part.clone()))
    }

    fn fixed_mix(&self, v: Fixed, from: &Ty, to: &Ty) -> Option<Fixed> {
        let Fixed::Box(at, inner, part) = &v else {
            return None;
        };
        let part = self.boxed_part(from, *at, part)?;
        if self.t.part_with(to, &part).is_some() {
            return Some(v);
        }
        let want = self.t.part_for(to, &part)?;
        let inner = self.fixed_as((**inner).clone(), &part, &want)?;
        self.fixed_box(inner, &want)
    }

    pub(crate) fn boxed_part(&self, mix: &Ty, at: usize, part: &Ty) -> Option<Ty> {
        self.t.parts(mix).into_iter().find(|t| {
            let sort = self.t.sort(t);
            sort.is_some_and(|s| s.boxed() == at) && self.t.sort(part) == sort
        })
    }

    pub(crate) fn fixed_read(&mut self, f: FuncId) -> bool {
        let ty = &self.func(f).ret;
        let v = match self.fixed.get(&f) {
            None => return false,
            Some(Fixed::Bits(v)) => Some(*v),
            Some(Fixed::There(v)) if let Fixed::Bits(v) = **v => Some(v),
            Some(Fixed::Nothing) => None,
            Some(_) => {
                let at = self.fixed_at(f).expect("the constant is fixed");
                self.e(I::I32Const(at));
                return true;
            }
        };
        let Some(v) = v else {
            for vt in ty.vals() {
                self.zero(vt);
            }
            return true;
        };
        self.e(match ty.vals()[0] {
            ValType::I64 => I::I64Const(v as i64),
            ValType::F64 => I::F64Const(Ieee64::new(v)),
            ValType::F32 => I::F32Const(Ieee32::new(v as u32)),
            _ => I::I32Const(v as i32),
        });
        if ty.slots() == 2 {
            self.e(I::I32Const(1));
        }
        true
    }

    fn fixed_at(&mut self, f: FuncId) -> Option<i32> {
        if let Some(at) = self.fixed_places.get(&f) {
            return Some(*at);
        }
        let v = self.fixed.get(&f)?.clone();
        let at = self.word_of(&v, &self.func(f).ret) as i32;
        self.fixed_places.insert(f, at);
        Some(at)
    }

    pub(crate) fn made_room(&mut self, st: usize) -> usize {
        let tid = self.tid_of(&Ty::Struct(st, Ro::Mut));
        let at = self.room(HEAD as usize + self.struct_size(st) as usize);
        self.data[at..at + 4].copy_from_slice(&tid.to_le_bytes());
        at + HEAD as usize
    }

    pub(crate) fn function_room(&mut self, f: FuncId, slots: u32) -> usize {
        let slot = self.fn_at[f].slot.expect("a function value has a slot") as i32;
        let at = self.room(HEAD as usize + 8 + 8 * slots as usize);
        self.data[at..at + 4].copy_from_slice(&(ENV_TID + slot).to_le_bytes());
        self.data[at + HEAD as usize..][..4].copy_from_slice(&slot.to_le_bytes());
        at + HEAD as usize
    }

    pub(crate) fn room(&mut self, bytes: usize) -> usize {
        let at = self.data.len().next_multiple_of(8);
        self.data.resize(at + bytes, 0);
        at
    }

    pub(crate) fn list_room(&mut self, el: &Ty, n: usize) -> (usize, usize) {
        let head = self.room(16);
        let data = self.room(n << el.elem_shift());
        let n = (n as u32).to_le_bytes();
        self.data[head..head + 4].copy_from_slice(&n);
        self.data[head + 4..head + 8].copy_from_slice(&n);
        self.data[head + 8..head + 12].copy_from_slice(&(data as u32).to_le_bytes());
        (head, data)
    }

    pub(crate) fn word_of(&mut self, v: &Fixed, t: &Ty) -> u64 {
        let thing = match v {
            Fixed::Object(..) | Fixed::List(_) | Fixed::Function(_) => self.thing(v),
            _ => None,
        };
        if let Some((_, at)) = thing.and_then(|thing| self.things.get(&thing)) {
            return *at;
        }
        let at = self.new_word(v, t);
        self.placed(v, at);
        if let Some(thing) = thing {
            self.things.insert(thing, (v.clone(), at));
        }
        at
    }

    fn new_word(&mut self, v: &Fixed, t: &Ty) -> u64 {
        match v {
            Fixed::Bits(b) => *b,
            Fixed::Text(s) => self.intern(s) as u64,
            Fixed::Dec(bytes) => {
                self.uses_dec = true;
                self.intern_dec(*bytes) as u64
            }
            Fixed::Nothing => 0,
            Fixed::Regex(r, st) => self.regex_place(*r, *st) as u64,
            Fixed::Function(f) => self.function_room(*f, 0) as u64,
            Fixed::Ran(i) => self.ran_place(*i) as u64,
            Fixed::There(v) => self.word_of(v, t),
            Fixed::Held(f) => {
                let at = self.fixed_at(*f);
                at.expect("only a fixed constant is held") as u64
            }
            Fixed::Object(st, parts) => {
                let at = self.made_room(*st);
                for (i, v) in parts.iter().enumerate() {
                    let ty = self.t.fields(*st)[i].1.clone();
                    self.put_fixed(v, &ty, at + self.field_off(*st, i) as usize);
                }
                at as u64
            }
            Fixed::Box(st, v, part) => {
                let at = self.made_room(*st);
                self.put_fixed(v, part, at);
                at as u64
            }
            Fixed::List(all) => {
                let el = match t {
                    Ty::Null(t, _) => super::stmt::element(t),
                    t => super::stmt::element(t),
                };
                let (head, data) = self.list_room(el, all.len());
                for (i, v) in all.iter().enumerate() {
                    self.put_fixed(v, el, data + (i << el.elem_shift()));
                }
                head as u64
            }
        }
    }

    pub(crate) fn put_fixed(&mut self, v: &Fixed, t: &Ty, at: usize) {
        let inner = match t {
            Ty::Null(t, _) => t,
            t => t,
        };
        let word = self.word_of(v, inner).to_le_bytes();
        let n = inner.num().map_or(4, |n| n.bytes() as usize);
        self.data[at..at + n].copy_from_slice(&word[..n]);
        if matches!(t, Ty::Null(t, _) if !t.is_ptr()) && matches!(v, Fixed::There(_)) {
            self.data[at + 8] = 1;
        }
    }
}
