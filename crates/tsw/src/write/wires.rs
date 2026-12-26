use wasm_encoder::{Instruction as I, ValType};

use crate::layout::{F_ALLOC, TID_RAW, ma};
use crate::types::Ty;
use crate::typetab::Wire;

use super::Out;

struct Pairs<'t> {
    key: &'t Ty,
    value: &'t Ty,
    size: u32,
    align: u32,
    value_at: u32,
}

impl Out<'_> {
    fn pairs_of<'t>(&self, (key, value): &'t (Ty, Ty)) -> Pairs<'t> {
        let (size, align, at) = self.case_layout([key, value]);
        Pairs {
            key,
            value,
            size,
            align,
            value_at: at[1],
        }
    }

    pub(crate) fn lower_wire(&mut self, w: &Wire, v: u32, addr: u32, off: u32) {
        self.get(v);
        self.e(I::Call(self.fn_at[w.out].idx));
        let x = self.spill_to(&w.ty);
        match &w.pairs {
            Some(pairs) => {
                let pairs = self.pairs_of(pairs);
                let lists = self.lists_in(&w.ty, x);
                self.lower_pairs(&pairs, lists, addr, off);
            }
            None => self.lower_mem(&w.ty, x, addr, off),
        }
    }

    fn lists_in(&mut self, t: &Ty, pair: u32) -> [u32; 2] {
        let Ty::Struct(st, _) = t else {
            unreachable!("keys and values come as a tuple")
        };
        [0, 1].map(|i| {
            let list = self.tmp(ValType::I32);
            self.get(pair);
            self.e(I::I32Load(ma(self.field_off(*st, i), 2)));
            self.e(I::LocalSet(list));
            list
        })
    }

    fn lower_pairs(&mut self, pairs: &Pairs<'_>, [keys, values]: [u32; 2], addr: u32, off: u32) {
        let n = self.tmp(ValType::I32);
        self.get(keys);
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        self.guard_count(n, pairs.size);
        self.get(n);
        self.e(I::I32Const(pairs.size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let blk = self.tmp(ValType::I32);
        self.e(I::LocalSet(blk));
        let held = self.data_of(values);
        let (i, data, dst) = self.list_loop_head(keys, n);
        self.at_place(blk, i, pairs.size);
        self.e(I::LocalSet(dst));
        for (el, data, at) in [(pairs.key, data, 0), (pairs.value, held, pairs.value_at)] {
            self.at_place(data, i, 1 << el.elem_shift());
            self.load(el, 0);
            let x = self.spill_to(el);
            self.lower_mem(el, x, dst, at);
        }
        self.list_loop_tail(i);
        self.get(addr);
        self.get(blk);
        self.e(I::I32Store(ma(off, 2)));
        self.get(addr);
        self.get(n);
        self.e(I::I32Store(ma(off + 4, 2)));
    }

    pub(crate) fn lift_wire(&mut self, w: &Wire, addr: u32, off: u32) {
        match &w.pairs {
            Some(pairs) => {
                let pairs = self.pairs_of(pairs);
                self.lift_pairs(&pairs, w.count, addr, off);
            }
            None => self.lift_mem(&w.ty, addr, off),
        }
        self.e(I::Call(self.fn_at[w.into].idx));
        let made = self.tmp(ValType::I32);
        self.e(I::LocalTee(made));
        self.e(I::I32Eqz);
        self.trap_if();
        self.get(made);
    }

    fn lift_pairs(&mut self, pairs: &Pairs<'_>, count: Option<usize>, addr: u32, off: u32) {
        let [p, n] = [off, off + 4].map(|at| {
            let l = self.tmp(ValType::I32);
            self.get(addr);
            self.e(I::I32Load(ma(at, 2)));
            self.e(I::LocalSet(l));
            l
        });
        self.guard_count(n, pairs.size);
        self.list_block_check(p, n, pairs.size, pairs.align);
        if let Some(count) = count {
            self.get(n);
            self.e(I::I32Const(count as i32));
            self.e(I::I32Ne);
            self.trap_if();
        }
        let keys = self.new_array(pairs.key, n, n);
        let values = self.new_array(pairs.value, n, n);
        let held = self.data_of(values);
        let (i, data, src) = self.list_loop_head(keys, n);
        self.at_place(p, i, pairs.size);
        self.e(I::LocalSet(src));
        for (el, data, at) in [(pairs.key, data, 0), (pairs.value, held, pairs.value_at)] {
            self.at_place(data, i, 1 << el.elem_shift());
            self.lift_mem(el, src, at);
            self.store(el, 0);
        }
        self.list_loop_tail(i);
        self.get(keys);
        self.get(values);
    }

    fn data_of(&mut self, list: u32) -> u32 {
        let data = self.tmp(ValType::I32);
        self.get(list);
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalSet(data));
        data
    }

    fn at_place(&mut self, data: u32, i: u32, size: u32) {
        self.get(data);
        self.get(i);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Add);
    }
}
