use wasm_encoder::{Instruction as I, ValType};

use crate::types::Ty;

use super::Out;

impl Out<'_> {
    fn select_by(&mut self, values: &[i32]) {
        let x = self.tmp(ValType::I32);
        self.e(I::LocalSet(x));
        self.e(I::I32Const(values[0]));
        for (k, v) in values.iter().enumerate().skip(1) {
            self.e(I::I32Const(*v));
            self.e(I::LocalGet(x));
            self.e(I::I32Const(k as i32));
            self.e(I::I32Ne);
            self.e(I::Select);
        }
    }

    fn remap(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let members = self.t.lits[from].members.iter();
        let values: Vec<i32> = members
            .map(|m| self.t.lit_index(to, m).map_or(-1, |k| k as i32))
            .collect();
        if values.iter().enumerate().any(|(k, v)| *v != k as i32) {
            self.select_by(&values);
        }
    }

    pub(crate) fn widen(&mut self, set: usize) {
        let members = self.t.lits[set].members.clone();
        let texts: Vec<i32> = members.iter().map(|m| self.intern(m)).collect();
        if let [only] = texts[..] {
            self.e(I::Drop);
            self.e(I::I32Const(only));
            return;
        }
        self.select_by(&texts);
    }

    pub(crate) fn coerce(&mut self, from: &Ty, to: &Ty) {
        match (from, to) {
            (Ty::Lits(a), Ty::Lits(b)) => self.remap(*a, *b),
            (Ty::Lits(a), Ty::Str) => self.widen(*a),
            (Ty::Null(x), Ty::Null(y)) => self.coerce_inside(x, y),
            (Ty::NullLit, Ty::Null(_)) => {
                for v in to.vals() {
                    self.zero(v);
                }
            }
            (from, Ty::Null(t)) => {
                self.coerce(from, t);
                if !t.is_ptr() {
                    self.e(I::I32Const(1));
                }
            }
            _ => {}
        }
    }

    fn coerce_inside(&mut self, from: &Ty, to: &Ty) {
        if from == to || !matches!(from, Ty::Lits(_)) {
            return;
        }
        let tag = self.tmp(ValType::I32);
        self.e(I::LocalSet(tag));
        self.coerce(from, to);
        if to.is_ptr() {
            self.e(I::I32Const(0));
            self.e(I::LocalGet(tag));
            self.e(I::Select);
        } else {
            self.e(I::LocalGet(tag));
        }
    }
}
