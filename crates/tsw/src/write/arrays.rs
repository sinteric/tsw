use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::Expr;
use crate::layout::{F_RESERVE, F_STREQ, ma};
use crate::types::Ty;

use super::Out;
use super::stmt::element;

impl<'c> Out<'c> {
    pub(crate) fn slot_addr(&mut self, arr: u32, i: u32, el: &Ty) {
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(i));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    pub(crate) fn step_by(&mut self, i: u32, by: i32) {
        self.e(I::LocalGet(i));
        self.e(I::I32Const(by));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
    }

    pub(crate) fn held_array(&mut self, x: &'c Expr) -> (u32, u32) {
        let arr = self.held_list(x);
        (arr, self.count_of(arr))
    }

    pub(crate) fn held_list(&mut self, x: &'c Expr) -> u32 {
        self.expr(x);
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        arr
    }

    pub(crate) fn count_of(&mut self, arr: u32) -> u32 {
        let n = self.tmp(ValType::I32);
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        n
    }

    pub(crate) fn element_at(&mut self, on: &'c Expr, at: &'c Expr) {
        let el = element(&on.ty);
        let arr = self.held_list(on);
        let i = self.held_index(at);
        self.slot_addr(arr, i, el);
        self.load(el, 0);
    }

    pub(crate) fn held_index(&mut self, at: &'c Expr) -> u32 {
        self.expr(at);
        let i = self.tmp(ValType::I32);
        self.e(I::I32WrapI64);
        self.e(I::LocalSet(i));
        i
    }

    pub(crate) fn put(&mut self, on: &'c Expr, at: &'c Expr, value: &'c Expr) {
        let el = element(&on.ty);
        let arr = self.held_list(on);
        let i = self.held_index(at);
        self.expr(value);
        let held = self.new_local(el);
        self.set_vals(held, el);
        self.slot_addr(arr, i, el);
        self.get_vals(held, el);
        self.store(el, 0);
    }

    pub(crate) fn resize(&mut self, on: &'c Expr, len: &'c Expr) {
        let el = element(&on.ty);
        let arr = self.held_list(on);
        self.expr(len);
        let n = self.tmp(ValType::I64);
        for op in [
            I::LocalSet(n),
            I::LocalGet(arr),
            I::I32Const(1 << el.elem_shift()),
            I::LocalGet(n),
            I::Call(self.fb + F_RESERVE),
            I::LocalGet(arr),
            I::LocalGet(n),
            I::I64Store32(ma(0, 2)),
        ] {
            self.e(op);
        }
    }

    pub(crate) fn copy_elements(&mut self, args: &'c [Expr]) {
        let [to, at, from, start, count] = args else {
            unreachable!("the library copies with five arguments")
        };
        let el = element(&to.ty);
        let to = self.held_list(to);
        let at = self.held_index(at);
        let from = self.held_list(from);
        let start = self.held_index(start);
        let count = self.held_index(count);
        self.slot_addr(to, at, el);
        self.slot_addr(from, start, el);
        for op in [
            I::LocalGet(count),
            I::I32Const(el.elem_shift() as i32),
            I::I32Shl,
            I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
        ] {
            self.e(op);
        }
    }

    pub(crate) fn whole_copy(&mut self, arr: u32, el: &Ty) -> u32 {
        let n = self.count_of(arr);
        let zero = self.tmp(ValType::I32);
        self.e(I::I32Const(0));
        self.e(I::LocalSet(zero));
        self.copy_of(arr, zero, n, el)
    }

    pub(crate) fn array_search(&mut self, on: &'c Expr, x: &'c Expr, includes: bool) {
        let el = element(&on.ty);
        let arr = self.held_list(on);
        self.expr(x);
        let needle = self.new_local(el);
        self.e(I::LocalSet(needle));
        let n = self.count_of(arr);
        let (found, i) = (self.tmp(ValType::I32), self.tmp(ValType::I32));
        let at = self.new_local(el);
        for i in [
            I::I32Const(-1),
            I::LocalSet(found),
            I::I32Const(0),
            I::LocalSet(i),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(i),
            I::LocalGet(n),
            I::I32GeU,
            I::BrIf(1),
        ] {
            self.e(i);
        }
        self.slot_addr(arr, i, el);
        self.load(el, 0);
        self.e(I::LocalSet(at));
        self.same(el, at, needle, includes);
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(i));
        self.e(I::LocalSet(found));
        self.e(I::Br(2));
        self.e(I::End);
        self.step_by(i, 1);
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(found));
        if includes {
            self.e(I::I32Const(0));
            self.e(I::I32GeS);
        } else {
            self.e(I::I64ExtendI32S);
        }
    }

    pub(crate) fn same(&mut self, el: &Ty, x: u32, y: u32, nan_is_nan: bool) {
        self.e(I::LocalGet(x));
        self.e(I::LocalGet(y));
        match el {
            Ty::Num(n) | Ty::Nums(n, _) => {
                self.num_eq(*n, true);
                if n.is_float() && nan_is_nan {
                    self.e(I::LocalGet(x));
                    self.e(I::LocalGet(x));
                    self.num_eq(*n, false);
                    self.e(I::LocalGet(y));
                    self.e(I::LocalGet(y));
                    self.num_eq(*n, false);
                    self.e(I::I32And);
                    self.e(I::I32Or);
                }
            }
            Ty::Str | Ty::Forms(_) => self.e(I::Call(self.fb + F_STREQ)),
            Ty::Mix(..) => self.same_mix(el, nan_is_nan),
            _ => self.same_place(el),
        }
    }

    pub(crate) fn array_slice(&mut self, args: &'c [Expr]) {
        let el = element(&args[0].ty);
        let arr = self.held_list(&args[0]);
        let mut bounds = vec![];
        for x in &args[1..] {
            self.expr(x);
            let at = self.tmp(ValType::I64);
            self.e(I::LocalSet(at));
            bounds.push(at);
        }
        let n = self.tmp(ValType::I64);
        self.e(I::LocalGet(arr));
        self.e(I::I64Load32U(ma(0, 2)));
        self.e(I::LocalSet(n));
        let start = if let Some(at) = bounds.first() {
            self.slice_bound(*at, n)
        } else {
            let zero = self.tmp(ValType::I64);
            self.e(I::I64Const(0));
            self.e(I::LocalSet(zero));
            zero
        };
        let end = bounds.get(1).map_or(n, |at| self.slice_bound(*at, n));
        let count = self.tmp(ValType::I32);
        for i in [
            I::LocalGet(end),
            I::LocalGet(start),
            I::I64Sub,
            I::I64Const(0),
            I::LocalGet(end),
            I::LocalGet(start),
            I::I64GtS,
            I::Select,
            I::I32WrapI64,
            I::LocalSet(count),
        ] {
            self.e(i);
        }
        let from = self.tmp(ValType::I32);
        self.e(I::LocalGet(start));
        self.e(I::I32WrapI64);
        self.e(I::LocalSet(from));
        let h = self.copy_of(arr, from, count, el);
        self.e(I::LocalGet(h));
    }

    pub(crate) fn copy_of(&mut self, arr: u32, from: u32, count: u32, el: &Ty) -> u32 {
        let h = self.new_array(el, count, count);
        self.e(I::LocalGet(h));
        self.e(I::I32Load(ma(8, 2)));
        self.slot_addr(arr, from, el);
        self.e(I::LocalGet(count));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        h
    }

    fn slice_bound(&mut self, v: u32, n: u32) -> u32 {
        let out = self.tmp(ValType::I64);
        for i in [
            I::LocalGet(n),
            I::LocalGet(v),
            I::I64Add,
            I::LocalTee(out),
            I::I64Const(0),
            I::LocalGet(out),
            I::I64Const(0),
            I::I64GtS,
            I::Select,
            I::LocalGet(v),
            I::LocalGet(n),
            I::LocalGet(v),
            I::LocalGet(n),
            I::I64LtS,
            I::Select,
            I::LocalGet(v),
            I::I64Const(0),
            I::I64LtS,
            I::Select,
            I::LocalSet(out),
        ] {
            self.e(i);
        }
        out
    }

    pub(crate) fn array_reverse(&mut self, on: &'c Expr, copy: bool) {
        let el = element(&on.ty);
        let (arr, n) = self.held_array(on);
        let dst = if copy { self.new_array(el, n, n) } else { arr };
        let (i, j) = (self.tmp(ValType::I32), self.tmp(ValType::I32));
        for op in [
            I::I32Const(0),
            I::LocalSet(i),
            I::LocalGet(n),
            I::I32Const(1),
            I::I32Sub,
            I::LocalSet(j),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(j),
            I::LocalGet(i),
            if copy { I::I32LtS } else { I::I32LeS },
            I::BrIf(1),
        ] {
            self.e(op);
        }
        let (a, b) = (self.new_local(el), self.new_local(el));
        for (at, v) in [(i, a), (j, b)] {
            self.slot_addr(arr, at, el);
            self.load(el, 0);
            self.set_vals(v, el);
        }
        for (at, v) in [(i, b), (j, a)] {
            self.slot_addr(dst, at, el);
            self.get_vals(v, el);
            self.store(el, 0);
        }
        self.step_by(i, 1);
        self.step_by(j, -1);
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(dst));
    }

    pub(crate) fn js_round(&mut self) {
        let x = self.tmp(ValType::F64);
        let r = self.tmp(ValType::F64);
        self.e(I::LocalTee(x));
        self.e(I::F64Floor);
        self.e(I::LocalTee(r));
        self.e(I::F64Const(1.0.into()));
        self.e(I::F64Add);
        self.e(I::LocalGet(r));
        self.e(I::LocalGet(x));
        self.e(I::LocalGet(r));
        self.e(I::F64Sub);
        self.e(I::F64Const(0.5.into()));
        self.e(I::F64Ge);
        self.e(I::Select);
        self.e(I::LocalGet(x));
        self.e(I::F64Copysign);
    }
}
