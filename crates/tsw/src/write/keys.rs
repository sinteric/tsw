use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::hash::{MARKS, NOTHING, SPREAD};
use crate::ir::{Expr, Kind};
use crate::known::Value;
use crate::layout::F_SHASH;
use crate::types::{Num, Ty};

use super::Out;
use super::stmt::element;

impl<'c> Out<'c> {
    pub(crate) fn key_hash(&mut self, k: &'c Expr) {
        self.expr(k);
        let Ty::Null(inner, _) = &k.ty else {
            self.hash_of(&k.ty);
            return;
        };
        let held = self.new_local(inner);
        let there = if inner.is_ptr() {
            held
        } else {
            let there = self.tmp(ValType::I32);
            self.e(I::LocalSet(there));
            there
        };
        self.e(I::LocalSet(held));
        self.e(I::LocalGet(there));
        self.e(I::If(BlockType::Result(ValType::I32)));
        self.e(I::LocalGet(held));
        self.hash_of(inner);
        self.e(I::Else);
        self.e(I::I32Const(NOTHING));
        self.e(I::End);
    }

    pub(crate) fn hash_of(&mut self, t: &Ty) {
        match t {
            Ty::Str | Ty::Forms(_) => {
                self.e(I::Call(self.fb + F_SHASH));
                return;
            }
            Ty::Mix(..) => {
                self.hash_of_mix(t);
                return;
            }
            Ty::Num(n) | Ty::Nums(n, _) if n.is_float() => self.float_bits(*n),
            Ty::Num(n) | Ty::Nums(n, _) if n.val() == ValType::I64 => {}
            Ty::Fn(_) => {
                self.origin();
                self.e(I::I64ExtendI32U);
            }
            _ => self.e(I::I64ExtendI32U),
        }
        let h = self.tmp(ValType::I64);
        let fold = [
            I::LocalTee(h),
            I::LocalGet(h),
            I::I64Const(32),
            I::I64ShrU,
            I::I64Xor,
        ];
        for op in fold.clone() {
            self.e(op);
        }
        self.e(I::I64Const(SPREAD));
        self.e(I::I64Mul);
        for op in fold {
            self.e(op);
        }
        self.e(I::I32WrapI64);
        self.e(I::I32Const(MARKS));
        self.e(I::I32And);
    }

    fn float_bits(&mut self, n: Num) {
        self.no_sign_on_zero(n);
        if n == Num::F32 {
            self.e(I::F64PromoteF32);
        }
        let v = self.tmp(ValType::F64);
        self.e(I::LocalTee(v));
        self.e(I::F64Const(f64::NAN.into()));
        self.e(I::LocalGet(v));
        self.e(I::LocalGet(v));
        self.e(I::F64Eq);
        self.e(I::Select);
        self.e(I::I64ReinterpretF64);
    }

    pub(crate) fn no_sign_on_zero(&mut self, n: Num) {
        if n == Num::F32 {
            self.e(I::F32Const(0.0.into()));
            self.e(I::F32Add);
        } else {
            self.e(I::F64Const(0.0.into()));
            self.e(I::F64Add);
        }
    }

    pub(crate) fn key_kept(&mut self, k: &'c Expr) {
        self.expr(k);
        if let mix @ Ty::Mix(..) = k.ty.there() {
            self.mix_kept(mix, matches!(k.ty, Ty::Null(..)));
            return;
        }
        let n = k.ty.there().num().expect("only a float is changed");
        if !matches!(k.ty, Ty::Null(..)) {
            self.no_sign_on_zero(n);
            return;
        }
        let there = self.tmp(ValType::I32);
        self.e(I::LocalSet(there));
        self.no_sign_on_zero(n);
        self.e(I::LocalGet(there));
    }

    pub(crate) fn same_key(&mut self, a: &'c Expr, b: &'c Expr) {
        let (x, y) = (self.new_local(&a.ty), self.new_local(&a.ty));
        self.expr(a);
        self.set_vals(x, &a.ty);
        self.expr(b);
        self.set_vals(y, &a.ty);
        let Ty::Null(inner, _) = &a.ty else {
            self.same(&a.ty, x, y, true);
            return;
        };
        let tag = u32::from(!inner.is_ptr());
        for at in [x + tag, y + tag] {
            self.e(I::LocalGet(at));
            self.e(I::I32Eqz);
        }
        self.e(I::I32Or);
        self.e(I::If(BlockType::Result(ValType::I32)));
        for at in [x + tag, y + tag] {
            self.e(I::LocalGet(at));
            self.e(I::I32Eqz);
        }
        self.e(I::I32Eq);
        self.e(I::Else);
        self.same(inner, x, y, true);
        self.e(I::End);
    }

    pub(crate) fn rank(&mut self, key: &'c Expr) {
        if let Kind::Lit(k) = key.kind {
            self.e(I::I64Const(k as i64));
            return;
        }
        let set = match &key.ty {
            Ty::Lits(set) => *set,
            Ty::Nums(_, vals) => {
                self.number_rank(key, vals);
                return;
            }
            _ => unreachable!("only a union has places"),
        };
        self.expr(key);
        let ids = self.set_ids(set);
        self.id_to_index(&ids);
        self.e(I::I64ExtendI32U);
    }

    fn number_rank(&mut self, key: &'c Expr, vals: &[Value]) {
        if let Kind::Fit(from) = &key.kind
            && let Kind::Int(k) = from.kind
        {
            let at = vals.iter().position(|v| v.number() as i128 == k);
            self.e(I::I64Const(at.expect("one of its numbers") as i64));
            return;
        }
        self.expr(key);
        let first = vals[0].number() as i64;
        let in_a_row = |(i, v): (usize, &Value)| v.number() as i64 == first + i as i64;
        if vals.iter().enumerate().all(in_a_row) {
            self.e(I::I64Const(first));
            self.e(I::I64Sub);
            return;
        }
        let (x, at) = (self.tmp(ValType::I64), self.tmp(ValType::I64));
        self.e(I::LocalSet(x));
        self.e(I::I64Const(0));
        self.e(I::LocalSet(at));
        for (i, v) in vals.iter().enumerate().skip(1) {
            self.e(I::I64Const(i as i64));
            self.e(I::LocalGet(at));
            self.e(I::LocalGet(x));
            self.e(I::I64Const(v.number() as i64));
            self.e(I::I64Eq);
            self.e(I::Select);
            self.e(I::LocalSet(at));
        }
        self.e(I::LocalGet(at));
    }

    pub(crate) fn forget(&mut self, args: &'c [Expr]) {
        let [on, at, count] = args else {
            unreachable!("the library clears with three arguments")
        };
        let el = element(&on.ty);
        let arr = self.held_list(on);
        let at = self.held_index(at);
        let count = self.held_index(count);
        self.slot_addr(arr, at, el);
        for op in [
            I::I32Const(0),
            I::LocalGet(count),
            I::I32Const(el.elem_shift() as i32),
            I::I32Shl,
            I::MemoryFill(0),
        ] {
            self.e(op);
        }
    }
}
