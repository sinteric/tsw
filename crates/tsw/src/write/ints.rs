use oxc_ast::ast::BinaryOperator;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::sites::TrapKind;

use super::Out;

impl Out<'_> {
    fn ck_locals(&mut self) -> [u32; 3] {
        match self.ck {
            Some(c) => c,
            None => {
                let c = [
                    self.tmp(ValType::I64),
                    self.tmp(ValType::I64),
                    self.tmp(ValType::I64),
                ];
                self.ck = Some(c);
                c
            }
        }
    }

    pub(crate) fn checked(&mut self, op: BinaryOperator) {
        let [a, b, r] = self.ck_locals();
        self.e(I::LocalSet(b));
        self.e(I::LocalTee(a));
        self.e(I::LocalGet(b));
        match op {
            BinaryOperator::Addition => self.e(I::I64Add),
            BinaryOperator::Subtraction => self.e(I::I64Sub),
            _ => self.e(I::I64Mul),
        }
        self.e(I::LocalSet(r));
        match op {
            BinaryOperator::Addition | BinaryOperator::Subtraction => {
                let (x, y) = if op == BinaryOperator::Addition {
                    (b, r)
                } else {
                    (a, b)
                };
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(r));
                self.e(I::I64Xor);
                self.e(I::LocalGet(x));
                self.e(I::LocalGet(y));
                self.e(I::I64Xor);
                self.e(I::I64And);
                self.e(I::I64Const(0));
                self.e(I::I64LtS);
                self.e(I::If(BlockType::Empty));
                self.trap(TrapKind::Overflow);
                self.e(I::End);
            }
            _ => {
                self.e(I::LocalGet(a));
                self.e(I::I64Eqz);
                self.e(I::I32Eqz);
                self.e(I::If(BlockType::Empty));
                self.e(I::LocalGet(r));
                self.e(I::LocalGet(a));
                self.marked(TrapKind::Overflow, I::I64DivS);
                self.e(I::LocalGet(b));
                self.e(I::I64Ne);
                self.e(I::If(BlockType::Empty));
                self.trap(TrapKind::Overflow);
                self.e(I::End);
                self.e(I::End);
            }
        }
        self.e(I::LocalGet(r));
    }

    pub(crate) fn idiv(&mut self) {
        let [a, b, _] = self.ck_locals();
        self.e(I::LocalSet(b));
        self.e(I::LocalSet(a));
        self.e(I::LocalGet(a));
        self.e(I::I64Const(i64::MIN));
        self.e(I::I64Eq);
        self.e(I::LocalGet(b));
        self.e(I::I64Const(-1));
        self.e(I::I64Eq);
        self.e(I::I32And);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        self.marked(TrapKind::Divide, I::I64DivS);
    }

    pub(crate) fn shift(&mut self, op: BinaryOperator) {
        if let Some(&I::I64Const(k)) = self.code.last()
            && (0..64).contains(&k)
        {
            self.shift_by(op, k);
            return;
        }
        let [a, b, r] = self.ck_locals();
        self.e(I::LocalSet(b));
        self.e(I::LocalSet(a));
        self.e(I::LocalGet(b));
        self.e(I::I64Const(63));
        self.e(I::I64GtU);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Shift);
        self.e(I::End);
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        if op == BinaryOperator::ShiftRight {
            self.e(I::I64ShrS);
            return;
        }
        self.e(I::I64Shl);
        self.e(I::LocalTee(r));
        self.e(I::LocalGet(b));
        self.e(I::I64ShrS);
        self.e(I::LocalGet(a));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(r));
    }

    fn shift_by(&mut self, op: BinaryOperator, k: i64) {
        if op == BinaryOperator::ShiftRight {
            self.e(I::I64ShrS);
            return;
        }
        self.code.pop();
        let [a, _, r] = self.ck_locals();
        self.e(I::LocalTee(a));
        self.e(I::I64Const(k));
        self.e(I::I64Shl);
        self.e(I::LocalTee(r));
        self.e(I::I64Const(k));
        self.e(I::I64ShrS);
        self.e(I::LocalGet(a));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(r));
    }
}
