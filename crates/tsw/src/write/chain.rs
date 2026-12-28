use oxc_ast::ast::BinaryOperator as B;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Expr, Kind, Safe, Short};
use crate::layout::{F_ALLOC, F_CONCAT, F_SCMP, F_SJOIN, F_STREQ, TID_RAW, ma};
use crate::mixes::unfolded;
use crate::types::Ty;

use super::Out;
use super::shape::is_text;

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
            Kind::Compare(op, l, r) if is_mix(&l.ty) != is_mix(&r.ty) => {
                self.same_as_part(l, r, *op == B::StrictEquality);
            }
            Kind::Compare(op, l, r) => {
                self.look_before(l, r);
                self.look_at(r);
                self.compare(*op, &unfolded(&l.ty));
            }
            Kind::IsNull(a, equal) => {
                self.expr(a);
                self.is_null(&a.ty, *equal);
            }
            Kind::NotNull(a) => {
                self.expr(a);
                self.there(&a.ty);
            }
            Kind::Sure(a) => {
                self.expr(a);
                self.drop_vals(&a.ty);
                self.e(I::I32Const(1));
            }
            Kind::Truthy(a) => {
                self.look_at(a);
                self.truthy(&a.ty);
            }
            Kind::Short(s) => self.short(s, &x.ty),
            Kind::Safe(s) => self.safe(s, &x.ty),
            Kind::Keyed(k) => self.keyed(k, &x.ty),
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
            Ty::Null(t, _) => self.same_maybe(t, equal),
            Ty::Mix(..) => {
                self.same_mix(t, false);
                if !equal {
                    self.e(I::I32Eqz);
                }
            }
            Ty::Num(n) if same => self.num_eq(*n, equal),
            Ty::Num(n) => self.num_order(*n, op),
            Ty::Str | Ty::Forms(_) if same => {
                self.e(I::Call(self.fb + F_STREQ));
                if !equal {
                    self.e(I::I32Eqz);
                }
            }
            Ty::Str | Ty::Forms(_) => {
                self.e(I::Call(self.fb + F_SCMP));
                self.e(I::I32Const(0));
                self.e(match op {
                    B::LessThan => I::I32LtS,
                    B::LessEqualThan => I::I32LeS,
                    B::GreaterThan => I::I32GtS,
                    _ => I::I32GeS,
                });
            }
            Ty::Fn(_) => {
                self.same_place(t);
                if !equal {
                    self.e(I::I32Eqz);
                }
            }
            _ => self.e(if equal { I::I32Eq } else { I::I32Ne }),
        }
    }

    fn is_null(&mut self, t: &Ty, equal: bool) {
        let Ty::Null(inner, _) = &unfolded(t) else {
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

    fn same_maybe(&mut self, t: &Ty, equal: bool) {
        let (l, r) = (self.new_local(t), self.new_local(t));
        let (at_l, at_r) = if t.is_ptr() {
            (l, r)
        } else {
            (self.tmp(ValType::I32), self.tmp(ValType::I32))
        };
        for (val, at) in [(r, at_r), (l, at_l)] {
            self.e(I::LocalSet(at));
            if val != at {
                self.e(I::LocalSet(val));
            }
        }
        self.e(I::LocalGet(at_l));
        self.e(I::I32Eqz);
        self.e(I::LocalGet(at_r));
        self.e(I::I32Eqz);
        self.e(I::I32Or);
        self.e(I::If(BlockType::Result(ValType::I32)));
        self.e(I::LocalGet(at_l));
        self.e(I::I32Eqz);
        self.e(I::LocalGet(at_r));
        self.e(I::I32Eqz);
        self.e(I::I32Eq);
        self.e(I::Else);
        self.e(I::LocalGet(l));
        self.e(I::LocalGet(r));
        self.compare(B::StrictEquality, t);
        self.e(I::End);
        if !equal {
            self.e(I::I32Eqz);
        }
    }

    fn truthy(&mut self, t: &Ty) {
        match t {
            Ty::Null(t, _) if t.is_ptr() => {
                let p = self.tmp(ValType::I32);
                self.e(I::LocalTee(p));
                if is_text(t) {
                    self.e(I::If(BlockType::Result(ValType::I32)));
                    self.e(I::LocalGet(p));
                    self.truthy(t);
                    self.e(I::Else);
                    self.e(I::I32Const(0));
                    self.e(I::End);
                } else {
                    self.e(I::I32Const(0));
                    self.e(I::I32Ne);
                }
            }
            Ty::Null(t, _) => {
                let tag = self.tmp(ValType::I32);
                self.e(I::LocalSet(tag));
                self.truthy(t);
                self.e(I::I32Const(0));
                self.e(I::LocalGet(tag));
                self.e(I::Select);
            }
            Ty::Num(n) => self.num_truthy(*n),
            Ty::Str | Ty::Forms(_) => {
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            }
            Ty::Lits(set) => match self.t.lit_index(*set, "") {
                Some(_) => {
                    let none = self.lit_id("");
                    self.e(I::I32Const(none));
                    self.e(I::I32Ne);
                }
                None => self.always(t),
            },
            Ty::NullLit => self.e(I::I32Const(0)),
            Ty::Never => self.e(I::Unreachable),
            Ty::Bool | Ty::Is(_) => {}
            t => self.always(t),
        }
    }

    fn always(&mut self, t: &Ty) {
        self.drop_vals(t);
        self.e(I::I32Const(1));
    }

    fn short(&mut self, s: &'c Short, ty: &Ty) {
        let bt = self.block_type(ty);
        self.e(I::Block(bt));
        for p in &s.parts {
            self.expr(&p.value);
            let at = self.var(p.at);
            self.set_vals(at, &p.value.ty);
            self.get_vals(at, &p.value.ty);
            self.truthy(&p.value.ty);
            if s.and {
                self.e(I::I32Eqz);
            }
            self.e(I::If(BlockType::Empty));
            self.expr(&p.kept);
            self.e(I::Br(1));
            self.e(I::End);
        }
        self.expr(&s.last);
        self.e(I::End);
    }

    fn safe(&mut self, s: &'c Safe, ty: &Ty) {
        self.expr(&s.on);
        let Ty::Null(there, _) = &s.on.ty else {
            unreachable!("only a nullable value is cut short")
        };
        let at = self.var(s.at);
        if there.is_ptr() {
            self.set_vals(at, there);
            self.get_vals(at, there);
        } else {
            let tag = self.tmp(ValType::I32);
            self.e(I::LocalSet(tag));
            self.set_vals(at, there);
            self.e(I::LocalGet(tag));
        }
        let bt = self.block_type(ty);
        self.e(I::If(bt));
        self.expr(&s.rest);
        if *ty != Ty::Void {
            self.e(I::Else);
            for v in ty.vals() {
                self.zero(v);
            }
        }
        self.e(I::End);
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
        if ty.is_ptr() || matches!(ty, Ty::Null(t, _) if t.is_ptr()) {
            self.e(I::LocalTee(val));
        } else {
            let tag = self.tmp(ValType::I32);
            self.e(I::LocalSet(tag));
            self.e(I::LocalSet(val));
            self.e(I::LocalGet(tag));
        }
        self.e(I::If(bt));
        self.e(I::LocalGet(val));
        if matches!(ty, Ty::Null(t, _) if !t.is_ptr()) {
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

fn is_mix(t: &Ty) -> bool {
    matches!(t.there(), Ty::Mix(..))
}
