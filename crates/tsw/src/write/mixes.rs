use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::check::{WORDS, none_word};
use crate::ir::Expr;
use crate::layout::ma;
use crate::mixes::{Sort, unfolded};
use crate::types::{Num, Ro, Ty};

use super::Out;
use super::errors::HEAD;

const FLAG: BlockType = BlockType::Result(ValType::I32);

fn plain_alike(a: &Ty, b: &Ty) -> bool {
    a.plain() == b.plain()
}

impl<'c> Out<'c> {
    fn sort_of(&self, t: &Ty) -> Sort {
        self.t.sort(t).expect("a part of a union has a sort")
    }

    pub(crate) fn box_tid(&mut self, s: Sort) -> i32 {
        self.tid_of(&Ty::Struct(s.boxed(), Ro::Mut))
    }

    fn held_ptr(&mut self) -> u32 {
        let p = self.tmp(ValType::I32);
        self.e(I::LocalSet(p));
        p
    }

    pub(crate) fn held_tid(&mut self) -> u32 {
        let p = self.held_ptr();
        self.own_tid(p)
    }

    pub(crate) fn ids_made_as(&mut self, t: &Ty, by_fields: bool) -> Option<Vec<i32>> {
        let Ty::Struct(st, _) = t else {
            unreachable!("only objects are told apart by how they are made")
        };
        if by_fields {
            return Some(self.ids_come(&[*st]));
        }
        self.made_ids(*st)
    }

    fn own_tid(&mut self, p: u32) -> u32 {
        for i in [
            I::LocalGet(p),
            I::I32Const(HEAD),
            I::I32Sub,
            I::I32Load(ma(0, 2)),
        ] {
            self.e(i);
        }
        self.held_ptr()
    }

    pub(crate) fn boxed(&mut self, part: &Ty) {
        let v = self.new_local(part);
        self.set_vals(v, part);
        let at = self.sort_of(part).boxed();
        let p = self.new_struct(at);
        self.e(I::LocalGet(p));
        self.get_vals(v, part);
        self.store(part, 0);
        self.e(I::LocalGet(p));
    }

    pub(crate) fn boxed_as(&mut self, from: &Ty, mix: &Ty) {
        let part = self.t.part_for(mix, from);
        let part = part.unwrap_or_else(|| from.clone());
        self.coerce(from, &part);
        self.boxed(&part);
    }

    pub(crate) fn by_part(
        &mut self,
        from: &Ty,
        bt: BlockType,
        mut each: impl FnMut(&mut Self, &Ty, u32),
    ) {
        let p = self.held_ptr();
        let tid = self.own_tid(p);
        let parts = self.t.parts(from);
        let last = parts.len() - 1;
        for (k, part) in parts.iter().enumerate() {
            if k < last {
                let own = self.box_tid(self.sort_of(part));
                self.e(I::LocalGet(tid));
                self.e(I::I32Const(own));
                self.e(I::I32Eq);
                self.e(I::If(bt));
            }
            each(self, part, p);
            if k < last {
                self.e(I::Else);
            }
        }
        for _ in 0..last {
            self.e(I::End);
        }
    }

    pub(crate) fn mixed_as(&mut self, from: &Ty, to: &Ty) {
        let parts = self.t.parts(from);
        let alike = |a: &Ty| self.t.part_with(to, a).is_some();
        if parts.iter().all(alike) {
            return;
        }
        let bt = BlockType::Result(ValType::I32);
        self.by_part(from, bt, |s, part, p| {
            s.e(I::LocalGet(p));
            if s.t.part_with(to, part).is_none() {
                s.load(part, 0);
                s.boxed_as(part, to);
            }
        });
    }

    pub(crate) fn part_of_mix(&mut self, from: &Ty, to: &Ty, check: bool) {
        if check {
            let p = self.tmp(ValType::I32);
            self.e(I::LocalTee(p));
            self.holds(from, to);
            self.stop_if_zero();
            self.e(I::LocalGet(p));
        }
        if !matches!(to, Ty::Mix(..)) {
            self.load(to, 0);
        }
    }

    pub(crate) fn mix_or_null(&mut self, from: &Ty, to: &Ty, check: bool) {
        let p = self.tmp(ValType::I32);
        self.e(I::LocalTee(p));
        let whole = to.clone().or_null();
        let bt = self.block_type(&whole);
        self.e(I::If(bt));
        self.e(I::LocalGet(p));
        self.part_of_mix(from, to, check);
        if !to.is_ptr() {
            self.e(I::I32Const(1));
        }
        self.e(I::Else);
        for v in whole.vals() {
            self.zero(v);
        }
        self.e(I::End);
    }

    fn sure(&mut self, from: &Ty, answer: bool) {
        self.drop_vals(from);
        self.e(I::I32Const(i32::from(answer)));
    }

    pub(crate) fn holds(&mut self, from: &Ty, to: &Ty) {
        match (&unfolded(from), &unfolded(to)) {
            (from, to) if plain_alike(from, to) => self.sure(from, true),
            (from, Ty::Never) => self.sure(from, false),
            (Ty::Null(t, _), to) => self.holds_there(t, to),
            (Ty::Mix(..), to) => self.holds_parts(from, to),
            (Ty::Made, to) => self.told_by_id(to),
            (Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..), to) => self.made_as_one(from, to),
            (Ty::Str | Ty::Forms(_), Ty::Lits(set)) => self.is_lit(*set),
            (Ty::Str | Ty::Forms(_), Ty::Forms(all)) => self.has_form(all),
            (Ty::Num(n), Ty::Nums(_, vals)) => {
                let x = self.is_among(*n, vals);
                self.e(I::LocalGet(x));
            }
            (from, _) => self.sure(from, true),
        }
    }

    fn holds_there(&mut self, t: &Ty, to: &Ty) {
        let there = self.held_ptr();
        let v = if t.is_ptr() {
            there
        } else {
            let v = self.new_local(t);
            self.set_vals(v, t);
            v
        };
        self.e(I::LocalGet(there));
        if *to == Ty::NullLit {
            self.e(I::I32Eqz);
            return;
        }
        self.e(I::If(FLAG));
        self.get_vals(v, t);
        self.holds(t, to.there());
        self.e(I::Else);
        self.e(I::I32Const(i32::from(to.nil().is_some())));
        self.e(I::End);
    }

    fn holds_parts(&mut self, from: &Ty, to: &Ty) {
        let kept = self.t.parts(to);
        let p = self.held_ptr();
        let tid = self.own_tid(p);
        let mut any = false;
        for part in self.t.parts(from) {
            let sort = self.sort_of(&part);
            let own = kept.iter().find(|t| self.t.sort(t) == Some(sort)).cloned();
            let Some(own) = own else { continue };
            let id = self.box_tid(sort);
            self.e(I::LocalGet(tid));
            self.e(I::I32Const(id));
            self.e(I::I32Eq);
            if !plain_alike(&own, &part) {
                self.e(I::If(FLAG));
                self.e(I::LocalGet(p));
                self.load(&part, 0);
                self.holds(&part, &own);
                self.e(I::Else);
                self.e(I::I32Const(0));
                self.e(I::End);
            }
            if any {
                self.e(I::I32Or);
            }
            any = true;
        }
        if !any {
            self.e(I::I32Const(0));
        }
    }

    fn told_by_id(&mut self, to: &Ty) {
        let p = self.held_ptr();
        let tid = self.own_tid(p);
        let kept = self.t.members(to);
        let ids: Vec<i32> = kept
            .iter()
            .filter_map(|st| self.made_ids(*st))
            .flatten()
            .collect();
        self.is_one_of(tid, &ids);
    }

    fn made_ids(&mut self, st: usize) -> Option<Vec<i32>> {
        let all = match self.t.structs[st].cls {
            Some(class) => self.t.made_from(class),
            None if self.t.unknown_record(st) => {
                let all = 0..self.t.structs.len();
                all.filter(|i| self.t.made_as_record(*i)).collect()
            }
            None => {
                let name = self.t.made_name(st)?;
                let all = 0..self.t.structs.len();
                all.filter(|i| self.t.made_name(*i) == Some(name)).collect()
            }
        };
        Some(all.into_iter().map(|i| self.object_tid(i)).collect())
    }

    fn object_tid(&mut self, st: usize) -> i32 {
        self.tid_of(&Ty::Struct(st, Ro::Mut))
    }

    fn made_as_one(&mut self, from: &Ty, to: &Ty) {
        let (all, kept) = (self.t.members(from), self.t.members(to));
        if all.iter().all(|st| kept.contains(st)) {
            return self.sure(from, true);
        }
        if let Ty::Union(u, _) | Ty::Cases(u, ..) = from
            && !self.t.unions[*u].tag.is_empty()
        {
            return self.is_of_kinds(*u, to);
        }
        if let Ty::Union(u, _) | Ty::Cases(u, ..) = from
            && !self.t.unions[*u].told.is_empty()
        {
            return self.has_come(&all, &kept);
        }
        let p = self.held_ptr();
        let tid = self.own_tid(p);
        let own: Option<Vec<Vec<i32>>> = kept.iter().map(|st| self.made_ids(*st)).collect();
        if let Some(ids) = own {
            self.is_one_of(tid, &ids.concat());
            return;
        }
        let gone = all.into_iter().filter(|st| !kept.contains(st));
        let gone: Vec<i32> = gone.filter_map(|st| self.made_ids(st)).flatten().collect();
        self.is_one_of(tid, &gone);
        self.e(I::I32Eqz);
    }

    fn has_come(&mut self, all: &[usize], kept: &[usize]) {
        let (own, gone): (Vec<usize>, Vec<usize>) = all.iter().partition(|st| kept.contains(st));
        let (own, gone) = (self.ids_come(&own), self.ids_come(&gone));
        let p = self.held_ptr();
        let tid = self.own_tid(p);
        if own.len() <= gone.len() {
            return self.is_one_of(tid, &own);
        }
        self.is_one_of(tid, &gone);
        self.e(I::I32Eqz);
    }

    fn ids_come(&mut self, members: &[usize]) -> Vec<i32> {
        let mut all: Vec<usize> = members.to_vec();
        for st in members {
            all.extend(self.comes.get(st).into_iter().flatten());
        }
        let parts = 0..self.t.structs.len();
        let parts: Vec<usize> = parts.filter(|i| all.contains(&self.t.whole(*i))).collect();
        all.extend(parts);
        all.sort_unstable();
        all.dedup();
        all.into_iter().map(|st| self.object_tid(st)).collect()
    }

    pub(crate) fn typeof_word(&mut self, on: &'c Expr) {
        self.expr(on);
        self.word_id(&unfolded(&on.ty));
    }

    fn word_id(&mut self, t: &Ty) {
        match t {
            Ty::Null(there, nil) => {
                let tag = self.held_ptr();
                let v = if there.is_ptr() {
                    tag
                } else {
                    let v = self.new_local(there);
                    self.set_vals(v, there);
                    v
                };
                self.e(I::LocalGet(tag));
                self.e(I::If(FLAG));
                self.get_vals(v, there);
                self.word_id(there);
                self.e(I::Else);
                self.e(I::I32Const(self.lit_id(none_word(*nil))));
                self.e(I::End);
            }
            Ty::Mix(..) => self.by_part(t, FLAG, |s, part, _| {
                let word = s.t.words(part)[0];
                s.e(I::I32Const(s.lit_id(word)));
            }),
            t => {
                let word = self.t.words(t).first().copied().unwrap_or(WORDS[6]);
                self.drop_vals(t);
                self.e(I::I32Const(self.lit_id(word)));
            }
        }
    }

    pub(crate) fn text_of_mix(&mut self, t: &Ty) {
        self.by_part(t, FLAG, |s, part, p| {
            s.e(I::LocalGet(p));
            s.load(part, 0);
            s.text_of(part);
        });
    }

    pub(crate) fn hash_of_mix(&mut self, t: &Ty) {
        self.by_part(t, FLAG, |s, part, p| {
            s.e(I::LocalGet(p));
            s.load(part, 0);
            s.hash_of(part);
        });
    }

    pub(crate) fn mix_kept(&mut self, t: &Ty, maybe: bool) {
        let mut parts = self.t.parts(t).into_iter();
        let float = |t: &Ty| t.num().is_some_and(Num::is_float);
        let part = parts.find(float).expect("only a float is changed");
        let n = part.num().expect("the part is a number");
        let p = self.held_ptr();
        self.e(I::LocalGet(p));
        if maybe {
            self.e(I::If(FLAG));
            self.is_number(p, &part);
            self.e(I::Else);
            self.e(I::I32Const(0));
            self.e(I::End);
        } else {
            self.e(I::Drop);
            self.is_number(p, &part);
        }
        self.e(I::If(FLAG));
        self.e(I::LocalGet(p));
        self.load(&part, 0);
        self.no_sign_on_zero(n);
        self.boxed(&part);
        self.e(I::Else);
        self.e(I::LocalGet(p));
        self.e(I::End);
    }

    fn is_number(&mut self, p: u32, part: &Ty) {
        let own = self.box_tid(self.sort_of(part));
        let tid = self.own_tid(p);
        self.e(I::LocalGet(tid));
        self.e(I::I32Const(own));
        self.e(I::I32Eq);
    }

    pub(crate) fn same_mix(&mut self, t: &Ty, nan_is_nan: bool) {
        let y = self.held_ptr();
        let x = self.held_ptr();
        let (a, b) = (self.own_tid(x), self.own_tid(y));
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        self.e(I::I32Eq);
        self.e(I::If(FLAG));
        self.e(I::LocalGet(x));
        self.by_part(t, FLAG, |s, part, x| {
            if *part == Ty::Dec {
                return s.e(I::I32Const(0));
            }
            let (l, r) = (s.new_local(part), s.new_local(part));
            for (from, to) in [(x, l), (y, r)] {
                s.e(I::LocalGet(from));
                s.load(part, 0);
                s.set_vals(to, part);
            }
            s.same(part, l, r, nan_is_nan);
        });
        self.e(I::Else);
        self.e(I::I32Const(0));
        self.e(I::End);
    }

    fn held_side(&mut self, x: &'c Expr) -> u32 {
        self.expr(x);
        let at = self.new_local(&x.ty);
        self.set_vals(at, &x.ty);
        at
    }

    pub(crate) fn same_as_part(&mut self, l: &'c Expr, r: &'c Expr, equal: bool) {
        let (p, v) = (self.held_side(l), self.held_side(r));
        let ((l, p), (r, v)) = match l.ty.there() {
            Ty::Mix(..) => ((l, p), (r, v)),
            _ => ((r, v), (l, p)),
        };
        let maybe = matches!(l.ty, Ty::Null(..));
        if maybe {
            self.e(I::LocalGet(p));
            self.e(I::If(FLAG));
        }
        let own = self.box_tid(self.sort_of(&r.ty));
        let tid = self.own_tid(p);
        self.e(I::LocalGet(tid));
        self.e(I::I32Const(own));
        self.e(I::I32Eq);
        self.e(I::If(FLAG));
        let x = self.new_local(&r.ty);
        self.e(I::LocalGet(p));
        self.load(&r.ty, 0);
        self.set_vals(x, &r.ty);
        self.same(&r.ty, x, v, false);
        self.e(I::Else);
        self.e(I::I32Const(0));
        self.e(I::End);
        if maybe {
            self.e(I::Else);
            self.e(I::I32Const(0));
            self.e(I::End);
        }
        if !equal {
            self.e(I::I32Eqz);
        }
    }
}
