use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Expr, FuncId, Lib, Shape};
use crate::layout::{F_THROW, G_ERROR, G_TURNS, STACK_GLOBALS, ma};
use crate::types::Ty;

use super::Out;
use super::errors::Label;

const CODE: usize = 1;
const PASSES: usize = 2;
const ERROR: usize = 8;
const FAILED: i64 = -2;

impl<'c> Out<'c> {
    pub(crate) fn turns_at(&self) -> u32 {
        G_TURNS + if self.call_stack { STACK_GLOBALS } else { 0 }
    }

    fn call_part(&self, i: usize) -> u32 {
        let all = self.together.as_ref();
        self.field_off(all.expect("calls run together here").call, i)
    }

    pub(crate) fn turns(&mut self, lib: Lib, args: &'c [Expr]) {
        self.exprs(args);
        let at = self.turns_at();
        self.e(match lib {
            Lib::Turns => I::GlobalGet(at),
            Lib::Turn => I::GlobalSet(at),
            Lib::Answered => I::GlobalGet(at + 1),
            _ => I::GlobalSet(at + 1),
        });
    }

    pub(crate) fn wake(&mut self, on: &'c Expr) {
        self.expr(on);
        let at = self.tmp(ValType::I32);
        self.e(I::LocalTee(at));
        self.e(I::LocalGet(at));
        self.e(I::I32Load(ma(self.call_part(CODE), 2)));
        let type_index = self.type_idx(vec![ValType::I32], vec![]);
        self.e(I::CallIndirect {
            type_index,
            table_index: 0,
        });
        self.wakes += 1;
    }

    pub(crate) fn given_by(&mut self, on: &'c Expr, ty: &Ty) {
        self.expr(on);
        self.load(ty, self.result_off());
    }

    pub(crate) fn begin(&mut self, f: FuncId, args: &'c [Expr]) {
        self.exprs(args);
        self.e(I::Call(self.fn_at[f].idx));
    }

    pub(crate) fn known_by(&mut self, f: FuncId, fp: u32) {
        let Some(place) = self.woken.iter().position(|w| *w == f) else {
            return;
        };
        let code = self.n_lifts as i32 + place as i32;
        self.e(I::LocalGet(fp));
        self.e(I::I32Const(code));
        self.e(I::I32Store(ma(self.call_part(CODE), 2)));
        if self.passes.contains(&f) {
            self.e(I::LocalGet(fp));
            self.e(I::I32Const(1));
            self.e(I::I32Store(ma(self.call_part(PASSES), 2)));
        }
    }

    pub(crate) fn failed(&mut self, f: FuncId) {
        if self.together.is_none() || matches!(self.func(f).shape, Shape::Steps(_)) {
            return self.set_state(-1);
        }
        let fp = self.fp();
        self.e(I::GlobalGet(self.turns_at()));
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(fp));
        self.e(I::GlobalGet(G_ERROR));
        self.e(I::I32Store(ma(self.call_part(ERROR), 2)));
        self.take_error();
        self.set_state(FAILED);
        self.e(I::Else);
        self.set_state(-1);
        self.e(I::End);
    }

    pub(crate) fn go_on_in(&mut self, sub_off: u32, go: impl FnOnce(&mut Self)) {
        if self.together.is_none() {
            return go(self);
        }
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Const(0));
        self.e(I::I64GeS);
        self.e(I::If(BlockType::Empty));
        go(self);
        self.e(I::End);
    }

    pub(crate) fn sub_failed(&mut self, sub_off: u32, throws: bool) {
        if self.together.is_none() || !throws {
            return;
        }
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Const(FAILED));
        self.e(I::I64Eq);
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.e(I::I32Load(ma(self.call_part(ERROR), 2)));
        self.code.push(I::I32Const(0));
        self.code.push(I::Call(self.fb + F_THROW));
        self.jump(Label::Throw);
        self.e(I::End);
    }

    pub(crate) fn asks(&mut self) {
        if let Some(asks) = self.together.as_ref().map(|all| all.asks) {
            let fp = self.fp();
            self.e(I::LocalGet(fp));
            self.e(I::Call(self.fn_at[asks].idx));
        }
    }

    pub(crate) fn unless_ready(&mut self) {
        let Some(asked) = self.together.as_ref().map(|all| all.asked) else {
            return self.e(I::I32Eqz);
        };
        let ready = self.tmp(ValType::I32);
        let fp = self.fp();
        self.e(I::LocalSet(ready));
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(ready));
        self.e(I::Call(self.fn_at[asked].idx));
    }

    pub(crate) fn sub_waits(&mut self, sub: u32) {
        let called = self.together.as_ref().map(|all| all.called);
        let Some(called) = called else {
            self.e(I::LocalGet(sub));
            return self.not_done();
        };
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(sub));
        self.e(I::Call(self.fn_at[called].idx));
    }

    pub(crate) fn wait_group(&mut self, group: &'c Expr, k: i64) {
        let all = self.together.as_ref().expect("calls run together here");
        let (waits, again) = (self.fn_at[all.waits].idx, self.fn_at[all.again].idx);
        let fp = self.fp();
        self.first_time();
        self.args(std::slice::from_ref(group));
        self.e(I::LocalGet(fp));
        self.e(I::Call(waits));
        self.suspend_if(k);
        self.when_resumed();
        self.args(std::slice::from_ref(group));
        self.e(I::Call(again));
        self.wait_again_if(k);
        self.e(I::End);
    }
}
