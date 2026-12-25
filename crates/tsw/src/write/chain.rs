use oxc_ast::ast::BinaryOperator as B;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Expr, Kind};
use crate::layout::{F_ALLOC, F_CONCAT, F_SCMP, F_SJOIN, F_STREQ, TID_RAW, ma};
use crate::types::Ty;

use super::Out;

const JOIN_FROM: usize = 4;

impl<'c> Out<'c> {
    pub(crate) fn operator(&mut self, x: &'c Expr) {
        match &x.kind {
            Kind::Not(a) => {
                self.expr(a);
                self.e(I::I32Eqz);
            }
            Kind::Neg(a) => {
                self.expr(a);
                self.num_neg(a.num().expect("only a number is negated"));
            }
            Kind::Flip(a) => {
                self.expr(a);
                self.flip(a.num().expect("only an integer is flipped"));
            }
            Kind::Chain(first, steps) => {
                self.expr(first);
                for s in steps {
                    self.expr(&s.right);
                    self.cur_span = s.span;
                    self.arith(s.op, &x.ty);
                }
            }
            Kind::Compare(op, l, r) => {
                self.expr(l);
                self.expr(r);
                self.compare(*op, &l.ty);
            }
            Kind::IsNull(a, equal) => {
                self.expr(a);
                self.is_null(&a.ty, *equal);
            }
            Kind::HasTag(a, v, equal) => {
                self.expr(a);
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(*v as i32));
                self.e(if *equal { I::I32Eq } else { I::I32Ne });
            }
            Kind::All(parts) => self.all_or_any(parts, true),
            Kind::Any(parts) => self.all_or_any(parts, false),
            Kind::Pick(arms) => self.pick(arms, &x.ty),
            Kind::OrElse(sides) => self.or_else(sides, &x.ty),
            _ => unreachable!("only an operator is written here"),
        }
    }

    fn compare(&mut self, op: B, t: &Ty) {
        let same = matches!(op, B::StrictEquality | B::StrictInequality);
        let equal = op == B::StrictEquality;
        match t {
            Ty::Num(n) if same => self.num_eq(*n, equal),
            Ty::Num(n) => self.num_order(*n, op),
            Ty::Str if same => {
                self.e(I::Call(self.fb + F_STREQ));
                if !equal {
                    self.e(I::I32Eqz);
                }
            }
            Ty::Str => {
                self.e(I::Call(self.fb + F_SCMP));
                self.e(I::I32Const(0));
                self.e(match op {
                    B::LessThan => I::I32LtS,
                    B::LessEqualThan => I::I32LeS,
                    B::GreaterThan => I::I32GtS,
                    _ => I::I32GeS,
                });
            }
            _ => self.e(if equal { I::I32Eq } else { I::I32Ne }),
        }
    }

    fn is_null(&mut self, t: &Ty, equal: bool) {
        let Ty::Null(inner) = t else {
            unreachable!("only a nullable value is tested for null")
        };
        if inner.is_ptr() {
            if equal {
                self.e(I::I32Eqz);
            } else {
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            }
            return;
        }
        let tag = self.tmp(ValType::I32);
        self.e(I::LocalSet(tag));
        self.e(I::Drop);
        self.e(I::LocalGet(tag));
        if equal {
            self.e(I::I32Eqz);
        }
    }

    fn all_or_any(&mut self, parts: &'c [Expr], all: bool) {
        self.expr(&parts[0]);
        for p in &parts[1..] {
            self.e(I::If(BlockType::Result(ValType::I32)));
            if all {
                self.expr(p);
                self.e(I::Else);
                self.e(I::I32Const(0));
            } else {
                self.e(I::I32Const(1));
                self.e(I::Else);
                self.expr(p);
            }
            self.e(I::End);
        }
    }

    fn pick(&mut self, [test, yes, no]: &'c [Expr; 3], ty: &Ty) {
        self.expr(test);
        let bt = self.block_type(ty);
        self.e(I::If(bt));
        self.expr(yes);
        self.e(I::Else);
        self.expr(no);
        self.e(I::End);
    }

    fn or_else(&mut self, [left, right]: &'c [Expr; 2], ty: &Ty) {
        self.expr(left);
        let bt = self.block_type(ty);
        let val = self.new_local(ty);
        if ty.is_ptr() || matches!(ty, Ty::Null(t) if t.is_ptr()) {
            self.e(I::LocalTee(val));
        } else {
            let tag = self.tmp(ValType::I32);
            self.e(I::LocalSet(tag));
            self.e(I::LocalSet(val));
            self.e(I::LocalGet(tag));
        }
        self.e(I::If(bt));
        self.e(I::LocalGet(val));
        if matches!(ty, Ty::Null(t) if !t.is_ptr()) {
            self.e(I::I32Const(1));
        }
        self.e(I::Else);
        self.expr(right);
        self.e(I::End);
    }

    pub(crate) fn join_parts(&mut self, parts: &'c [Expr]) {
        self.expr(&parts[0]);
        if parts.len() < JOIN_FROM {
            for p in &parts[1..] {
                self.expr(p);
                self.e(I::Call(self.fb + F_CONCAT));
            }
            return;
        }
        let n = parts.len() as u32;
        let first = self.tmp(ValType::I32);
        let block = self.tmp(ValType::I32);
        for i in [
            I::LocalSet(first),
            I::I32Const((12 + 4 * n) as i32),
            I::I32Const(TID_RAW),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(block),
            I::I32Const(n as i32),
            I::I32Store(ma(0, 2)),
            I::LocalGet(block),
            I::I32Const(n as i32),
            I::I32Store(ma(4, 2)),
            I::LocalGet(block),
            I::LocalGet(block),
            I::I32Const(12),
            I::I32Add,
            I::I32Store(ma(8, 2)),
            I::LocalGet(block),
            I::LocalGet(first),
            I::I32Store(ma(12, 2)),
        ] {
            self.e(i);
        }
        for (at, p) in (4..).zip(&parts[1..]) {
            self.e(I::LocalGet(block));
            self.expr(p);
            self.e(I::I32Store(ma(4 * at, 2)));
        }
        let empty = self.intern("");
        self.e(I::LocalGet(block));
        self.e(I::I32Const(empty));
        self.e(I::Call(self.fb + F_SJOIN));
    }
}
