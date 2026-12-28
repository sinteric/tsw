use std::collections::HashMap;

use wasm_encoder::{Instruction as I, ValType};

use crate::layout::{F_STREQ, ma};
use crate::mixes::unfolded;
use crate::sites::TrapKind;
use crate::types::{Num, Ty};
use crate::typetab::Types;

use super::Out;

pub(crate) type LitIds = HashMap<String, i32>;

pub(crate) fn lit_ids(t: &Types) -> LitIds {
    let mut sets: Vec<&Vec<String>> = t.lits.iter().map(|s| &s.members).collect();
    sets.sort_by_key(|ms| std::cmp::Reverse(ms.len()));
    let mut ids = LitIds::new();
    for m in sets.into_iter().flatten() {
        if !ids.contains_key(m) {
            ids.insert(m.clone(), ids.len() as i32);
        }
    }
    ids
}

fn run_from(ids: &[i32]) -> Option<i32> {
    let first = *ids.first()?;
    let run = |(k, id): (i32, &i32)| *id == first + k;
    (0..).zip(ids).all(run).then_some(first)
}

impl Out<'_> {
    pub(crate) fn lit_id(&self, text: &str) -> i32 {
        self.lit_ids[text]
    }

    pub(crate) fn set_ids(&self, set: usize) -> Vec<i32> {
        let members = self.t.lits[set].members.iter();
        members.map(|m| self.lit_ids[m]).collect()
    }

    pub(crate) fn kind_ids(&self, u: usize) -> Vec<i32> {
        let all = 0..self.t.unions[u].variants.len();
        let id = |v| match self.t.kind_of(u, v) {
            Some(crate::known::Value::Str(s)) => self.lit_ids[&*s],
            Some(crate::known::Value::Bool(b)) => i32::from(b),
            _ => unreachable!("each member has its tag"),
        };
        all.map(id).collect()
    }

    pub(crate) fn index_to_id(&mut self, ids: &[i32]) {
        match run_from(ids) {
            Some(0) => {}
            Some(first) => {
                self.e(I::I32Const(first));
                self.e(I::I32Add);
            }
            None => {
                let index: Vec<i32> = (0..ids.len() as i32).collect();
                self.select_by(&index, ids);
            }
        }
    }

    pub(crate) fn id_to_index(&mut self, ids: &[i32]) {
        match run_from(ids) {
            Some(0) => {}
            Some(first) => {
                self.e(I::I32Const(first));
                self.e(I::I32Sub);
            }
            None => {
                let index: Vec<i32> = (0..ids.len() as i32).collect();
                self.select_by(ids, &index);
            }
        }
    }

    pub(crate) fn select_by(&mut self, keys: &[i32], values: &[i32]) {
        let x = self.tmp(ValType::I32);
        self.e(I::LocalSet(x));
        self.e(I::I32Const(values[0]));
        for (k, v) in keys.iter().zip(values).skip(1) {
            self.e(I::I32Const(*v));
            self.e(I::LocalGet(x));
            self.e(I::I32Const(*k));
            self.e(I::I32Ne);
            self.e(I::Select);
        }
    }

    fn held_to(&mut self, from: usize, to: usize) {
        if self.t.lits_fit(from, to) {
            return;
        }
        let ids = self.set_ids(to);
        let x = self.tmp(ValType::I32);
        self.e(I::LocalSet(x));
        self.is_one_of(x, &ids);
        self.stop_if_zero();
        self.e(I::LocalGet(x));
    }

    fn find_lit(&mut self, set: usize) {
        let at = self.lit_at(set);
        self.lit_there(at);
        self.stop_if_zero();
        self.e(I::LocalGet(at));
    }

    pub(crate) fn is_lit(&mut self, set: usize) {
        let at = self.lit_at(set);
        self.lit_there(at);
    }

    fn lit_there(&mut self, at: u32) {
        self.e(I::LocalGet(at));
        self.e(I::I32Const(-1));
        self.e(I::I32Ne);
    }

    fn lit_at(&mut self, set: usize) -> u32 {
        let text = self.tmp(ValType::I32);
        let at = self.tmp(ValType::I32);
        self.e(I::LocalSet(text));
        self.e(I::I32Const(-1));
        self.e(I::LocalSet(at));
        for m in self.t.lits[set].members.clone() {
            let id = self.lit_ids[&m];
            let m = self.intern(&m);
            self.e(I::I32Const(id));
            self.e(I::LocalGet(at));
            self.e(I::LocalGet(text));
            self.e(I::I32Const(m));
            self.e(I::Call(self.fb + F_STREQ));
            self.e(I::Select);
            self.e(I::LocalSet(at));
        }
        at
    }

    pub(crate) fn widen(&mut self, set: usize) {
        if let [only] = &self.t.lits[set].members.clone()[..] {
            let only = self.intern(only);
            self.e(I::Drop);
            self.e(I::I32Const(only));
            return;
        }
        let texts = self.lit_texts();
        self.e(I::I32Const(2));
        self.e(I::I32Shl);
        self.e(I::I32Load(ma(texts, 2)));
    }

    fn lit_texts(&mut self) -> u32 {
        if let Some(at) = self.lit_texts {
            return at;
        }
        let mut all: Vec<(i32, String)> = self
            .lit_ids
            .iter()
            .map(|(m, id)| (*id, m.clone()))
            .collect();
        all.sort_unstable();
        let words: Vec<i32> = all.iter().map(|(_, m)| self.intern(m)).collect();
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let at = self.data.len() as u32;
        self.data.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        self.lit_texts = Some(at);
        at
    }

    fn is_flag(&mut self, b: bool) {
        let x = self.tmp(ValType::I32);
        self.e(I::LocalTee(x));
        if !b {
            self.e(I::I32Eqz);
        }
        self.stop_if_zero();
        self.e(I::LocalGet(x));
    }

    pub(crate) fn coerce(&mut self, from: &Ty, to: &Ty) {
        let (from, to) = (&unfolded(from), &unfolded(to));
        if from == to {
            return;
        }
        match (from, to) {
            (Ty::Lits(a), Ty::Lits(b)) => self.held_to(*a, *b),
            (Ty::Lits(a), Ty::Str | Ty::Forms(_)) => self.widen(*a),
            (Ty::Str | Ty::Forms(_), Ty::Lits(b)) => self.find_lit(*b),
            (Ty::Bool, Ty::Is(b)) => self.is_flag(*b),
            (Ty::Never, _) => self.trap(TrapKind::Assert),
            (Ty::Mix(..), Ty::Mix(..)) => self.mixed_as(from, to),
            _ if let (Some(a), Some(Num::F64)) = (from.int(), to.num()) => self.exact_number(a),
            (Ty::Null(x, _), Ty::Null(y, _)) => self.coerce_inside(x, y),
            (Ty::NullLit, Ty::Null(..)) => {
                for v in to.vals() {
                    self.zero(v);
                }
            }
            (from, Ty::Null(t, _)) => {
                self.coerce(from, t);
                if !t.is_ptr() {
                    self.e(I::I32Const(1));
                }
            }
            (from, Ty::Mix(..)) => self.boxed_as(from, to),
            _ => {}
        }
    }

    fn coerce_inside(&mut self, from: &Ty, to: &Ty) {
        let (from, to) = (&unfolded(from), &unfolded(to));
        let same = !matches!(
            (from, to),
            (Ty::Lits(_) | Ty::Num(_) | Ty::Nums(..), _)
                | (_, Ty::Lits(_) | Ty::Is(_) | Ty::Mix(..))
        );
        if from == to || same {
            return;
        }
        self.where_there(from, &to.clone().or_null(), |s| s.coerce(from, to));
    }

    pub(crate) fn where_there(&mut self, from: &Ty, whole: &Ty, make: impl FnOnce(&mut Self)) {
        let to = whole.there();
        let there = self.tmp(ValType::I32);
        let val = if from.is_ptr() {
            there
        } else {
            self.new_local(from)
        };
        self.e(I::LocalSet(there));
        if val != there {
            self.e(I::LocalSet(val));
        }
        self.e(I::LocalGet(there));
        let bt = self.block_type(whole);
        self.e(I::If(bt));
        self.e(I::LocalGet(val));
        make(self);
        if !to.is_ptr() {
            self.e(I::I32Const(1));
        }
        self.e(I::Else);
        for v in to.vals() {
            self.zero(v);
        }
        if !to.is_ptr() {
            self.e(I::I32Const(0));
        }
        self.e(I::End);
    }
}
