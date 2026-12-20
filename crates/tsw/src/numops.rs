use oxc_ast::ast::{BinaryOperator as B, CallExpression, Expression};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::sites::TrapKind;
use crate::syntax::{flexible, float_lit};
use crate::types::{Num, Ty};
use crate::{R, err, err_rule};

fn small(n: Num) -> bool {
    !n.wide() && !n.is_float()
}

impl Cx<'_> {
    pub(crate) fn num_const_int(&mut self, n: Num, v: i128) {
        match n {
            Num::F32 => self.e(I::F32Const((v as f32).into())),
            Num::F64 => self.e(I::F64Const((v as f64).into())),
            n if n.wide() => self.e(I::I64Const(v as u64 as i64)),
            _ => self.e(I::I32Const(v as u32 as i32)),
        }
    }

    pub(crate) fn num_eq(&mut self, n: Num, equal: bool) {
        self.e(match (n.val(), equal) {
            (ValType::I64, true) => I::I64Eq,
            (ValType::I64, false) => I::I64Ne,
            (ValType::F64, true) => I::F64Eq,
            (ValType::F64, false) => I::F64Ne,
            (ValType::F32, true) => I::F32Eq,
            (ValType::F32, false) => I::F32Ne,
            (_, true) => I::I32Eq,
            (_, false) => I::I32Ne,
        });
    }

    pub(crate) fn num_order(&mut self, n: Num, op: B) {
        let s = n.signed();
        self.e(match (n.val(), op) {
            (ValType::F64, B::LessThan) => I::F64Lt,
            (ValType::F64, B::LessEqualThan) => I::F64Le,
            (ValType::F64, B::GreaterThan) => I::F64Gt,
            (ValType::F64, _) => I::F64Ge,
            (ValType::F32, B::LessThan) => I::F32Lt,
            (ValType::F32, B::LessEqualThan) => I::F32Le,
            (ValType::F32, B::GreaterThan) => I::F32Gt,
            (ValType::F32, _) => I::F32Ge,
            (ValType::I64, B::LessThan) if s => I::I64LtS,
            (ValType::I64, B::LessEqualThan) if s => I::I64LeS,
            (ValType::I64, B::GreaterThan) if s => I::I64GtS,
            (ValType::I64, _) if s => I::I64GeS,
            (ValType::I64, B::LessThan) => I::I64LtU,
            (ValType::I64, B::LessEqualThan) => I::I64LeU,
            (ValType::I64, B::GreaterThan) => I::I64GtU,
            (ValType::I64, _) => I::I64GeU,
            (_, B::LessThan) if s => I::I32LtS,
            (_, B::LessEqualThan) if s => I::I32LeS,
            (_, B::GreaterThan) if s => I::I32GtS,
            (_, _) if s => I::I32GeS,
            (_, B::LessThan) => I::I32LtU,
            (_, B::LessEqualThan) => I::I32LeU,
            (_, B::GreaterThan) => I::I32GtU,
            (_, _) => I::I32GeU,
        });
    }

    fn widen_small(&mut self, n: Num) {
        self.e(if n.signed() {
            I::I64ExtendI32S
        } else {
            I::I64ExtendI32U
        });
    }

    fn trap_outside(&mut self, n: Num, v: u32, kind: TrapKind) {
        self.e(I::LocalGet(v));
        self.e(I::I64Const(n.min() as i64));
        self.e(I::I64Sub);
        self.e(I::I64Const((n.max() - n.min()) as i64));
        self.e(I::I64GtU);
        self.e(I::If(BlockType::Empty));
        self.trap(kind);
        self.e(I::End);
    }

    fn small_op(&mut self, n: Num, op: I<'static>, kind: Option<TrapKind>) {
        let b = self.tmp(ValType::I32);
        let r = self.tmp(ValType::I64);
        self.e(I::LocalSet(b));
        self.widen_small(n);
        self.e(I::LocalGet(b));
        self.widen_small(n);
        match kind {
            Some(k) => self.marked(k, op),
            None => self.e(op),
        }
        self.e(I::LocalSet(r));
        self.trap_outside(n, r, TrapKind::Overflow);
        self.e(I::LocalGet(r));
        self.e(I::I32WrapI64);
    }

    fn u64_checked(&mut self, op: B) {
        let a = self.tmp(ValType::I64);
        let b = self.tmp(ValType::I64);
        let r = self.tmp(ValType::I64);
        self.e(I::LocalSet(b));
        self.e(I::LocalSet(a));
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        match op {
            B::Addition => {
                self.e(I::I64Add);
                self.e(I::LocalTee(r));
                self.e(I::LocalGet(a));
                self.e(I::I64LtU);
            }
            B::Subtraction => {
                self.e(I::I64Sub);
                self.e(I::LocalSet(r));
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(b));
                self.e(I::I64LtU);
            }
            _ => {
                self.e(I::I64Mul);
                self.e(I::LocalSet(r));
                self.e(I::LocalGet(a));
                self.e(I::I64Const(0));
                self.e(I::I64Ne);
                self.e(I::If(BlockType::Result(ValType::I32)));
                self.e(I::LocalGet(r));
                self.e(I::LocalGet(a));
                self.e(I::I64DivU);
                self.e(I::LocalGet(b));
                self.e(I::I64Ne);
                self.e(I::Else);
                self.e(I::I32Const(0));
                self.e(I::End);
            }
        }
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(r));
    }

    fn shift_count_ok(&mut self, n: Num) {
        let k = self.tmp(n.val());
        self.e(I::LocalTee(k));
        if n.wide() {
            self.e(I::I64Const(i64::from(n.bits() - 1)));
            self.e(I::I64GtU);
        } else {
            self.e(I::I32Const((n.bits() - 1) as i32));
            self.e(I::I32GtU);
        }
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Shift);
        self.e(I::End);
        self.e(I::LocalGet(k));
    }

    fn int_shift(&mut self, n: Num, op: B) {
        if n == Num::I64 {
            self.shift(op);
            return;
        }
        self.shift_count_ok(n);
        if op == B::ShiftRight {
            self.e(match (n.wide(), n.signed()) {
                (true, true) => I::I64ShrS,
                (true, false) => I::I64ShrU,
                (false, true) => I::I32ShrS,
                (false, false) => I::I32ShrU,
            });
            return;
        }
        if small(n) {
            self.small_op(n, I::I64Shl, None);
            return;
        }
        let a = self.tmp(ValType::I64);
        let k = self.tmp(ValType::I64);
        let r = self.tmp(ValType::I64);
        self.e(I::LocalSet(k));
        self.e(I::LocalTee(a));
        self.e(I::LocalGet(k));
        self.e(I::I64Shl);
        self.e(I::LocalTee(r));
        self.e(I::LocalGet(k));
        self.e(I::I64ShrU);
        self.e(I::LocalGet(a));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(r));
    }

    pub(crate) fn int_divide(&mut self, n: Num) {
        match n {
            Num::I64 => self.idiv(),
            Num::U64 => self.marked(TrapKind::Divide, I::I64DivU),
            n if n.signed() => self.small_op(n, I::I64DivS, Some(TrapKind::Divide)),
            n => self.small_op(n, I::I64DivU, Some(TrapKind::Divide)),
        }
    }

    pub(crate) fn num_neg(&mut self, n: Num) {
        match n {
            Num::F64 => self.e(I::F64Neg),
            Num::F32 => self.e(I::F32Neg),
            n => {
                let x = self.tmp(n.val());
                self.e(I::LocalSet(x));
                self.num_const_int(n, 0);
                self.e(I::LocalGet(x));
                self.int_arith(B::Subtraction, n);
            }
        }
    }

    fn int_arith(&mut self, op: B, n: Num) {
        match (op, n) {
            (B::Addition | B::Subtraction | B::Multiplication, Num::I64) => self.checked(op),
            (B::Addition | B::Subtraction | B::Multiplication, Num::U64) => self.u64_checked(op),
            (B::Addition, n) => self.small_op(n, I::I64Add, None),
            (B::Subtraction, n) => self.small_op(n, I::I64Sub, None),
            (B::Multiplication, n) => self.small_op(n, I::I64Mul, None),
            (B::Remainder, n) => {
                let i = match (n.wide(), n.signed()) {
                    (true, true) => I::I64RemS,
                    (true, false) => I::I64RemU,
                    (false, true) => I::I32RemS,
                    (false, false) => I::I32RemU,
                };
                self.marked(TrapKind::Divide, i);
            }
            (B::BitwiseAnd, n) => self.e(if n.wide() { I::I64And } else { I::I32And }),
            (B::BitwiseOR, n) => self.e(if n.wide() { I::I64Or } else { I::I32Or }),
            (B::BitwiseXOR, n) => self.e(if n.wide() { I::I64Xor } else { I::I32Xor }),
            (_, n) => self.int_shift(n, op),
        }
    }

    pub(crate) fn num_arith(&mut self, op: B, n: Num, span: Span) -> R<()> {
        let float = n.is_float();
        match op {
            B::Division if !float => err_rule(
                span,
                "int-division",
                format!("`/` is for f64 and f32; for {} use idiv(a, b)", n.name()),
            ),
            B::Remainder if float => err_rule(
                span,
                "f64-remainder",
                format!("`%` is for integer types, not {}", n.name()),
            ),
            B::Addition | B::Subtraction | B::Multiplication | B::Division if float => {
                let f64 = n == Num::F64;
                self.e(match op {
                    B::Addition if f64 => I::F64Add,
                    B::Subtraction if f64 => I::F64Sub,
                    B::Multiplication if f64 => I::F64Mul,
                    _ if f64 => I::F64Div,
                    B::Addition => I::F32Add,
                    B::Subtraction => I::F32Sub,
                    B::Multiplication => I::F32Mul,
                    _ => I::F32Div,
                });
                Ok(())
            }
            B::Addition
            | B::Subtraction
            | B::Multiplication
            | B::Remainder
            | B::BitwiseAnd
            | B::BitwiseOR
            | B::BitwiseXOR
            | B::ShiftLeft
            | B::ShiftRight
                if !float =>
            {
                self.int_arith(op, n);
                Ok(())
            }
            _ => err(
                span,
                format!("operator not defined for {}", self.ty_name(&Ty::Num(n))),
            ),
        }
    }

    fn check_into(&mut self, v: u32, to: Num) {
        if to == Num::U64 {
            self.e(I::LocalGet(v));
            self.e(I::I64Const(0));
            self.e(I::I64LtS);
            self.e(I::If(BlockType::Empty));
            self.trap(TrapKind::Convert);
            self.e(I::End);
        } else if to != Num::I64 {
            self.trap_outside(to, v, TrapKind::Convert);
        }
    }

    pub(crate) fn num_convert(&mut self, from: Num, to: Num) {
        if from == to {
            return;
        }
        match (from.is_float(), to.is_float()) {
            (true, true) => self.e(if to == Num::F32 {
                I::F32DemoteF64
            } else {
                I::F64PromoteF32
            }),
            (false, true) => self.e(match (from.wide(), from.signed(), to) {
                (true, true, Num::F64) => I::F64ConvertI64S,
                (true, false, Num::F64) => I::F64ConvertI64U,
                (false, true, Num::F64) => I::F64ConvertI32S,
                (false, false, Num::F64) => I::F64ConvertI32U,
                (true, true, _) => I::F32ConvertI64S,
                (true, false, _) => I::F32ConvertI64U,
                (false, true, _) => I::F32ConvertI32S,
                (false, false, _) => I::F32ConvertI32U,
            }),
            (true, false) => {
                if from == Num::F32 {
                    self.e(I::F64PromoteF32);
                }
                if to == Num::U64 {
                    self.marked(TrapKind::Convert, I::I64TruncF64U);
                    return;
                }
                self.marked(TrapKind::Convert, I::I64TruncF64S);
                if to != Num::I64 {
                    let v = self.tmp(ValType::I64);
                    self.e(I::LocalSet(v));
                    self.check_into(v, to);
                    self.e(I::LocalGet(v));
                    self.e(I::I32WrapI64);
                }
            }
            (false, false) => self.int_convert(from, to),
        }
    }

    fn int_convert(&mut self, from: Num, to: Num) {
        if from.min() >= to.min() && from.max() <= to.max() {
            if !from.wide() && to.wide() {
                self.widen_small(from);
            }
            return;
        }
        if !from.wide() {
            self.widen_small(from);
        }
        let v = self.tmp(ValType::I64);
        self.e(I::LocalSet(v));
        if from == Num::U64 {
            self.e(I::LocalGet(v));
            self.e(I::I64Const(to.max() as i64));
            self.e(I::I64GtU);
            self.e(I::If(BlockType::Empty));
            self.trap(TrapKind::Convert);
            self.e(I::End);
        } else {
            self.check_into(v, to);
        }
        self.e(I::LocalGet(v));
        if !to.wide() {
            self.e(I::I32WrapI64);
        }
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn convert_call(
        &mut self,
        c: &'s CallExpression<'s>,
        to: Num,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let name = to.conv();
        let [a] = args else {
            return err(c.span, format!("`{name}` takes 1 argument(s)"));
        };
        let t = self.expr(a, None)?;
        let Ty::Num(from) = t else {
            return err(
                a.span(),
                format!("`{name}` converts a number, not {}", self.ty_name(&t)),
            );
        };
        self.num_convert(from, to);
        Ok(Ty::Num(to))
    }

    fn place_of(
        &mut self,
        args: &[&'s Expression<'s>],
        exp: Option<&Ty>,
        fits: fn(Num) -> bool,
    ) -> R<Option<Ty>> {
        for a in args {
            if !flexible(self.src, a) && !float_lit(self.src, a) {
                return Ok(Some(self.expr_type_of_code(a)?));
            }
        }
        Ok(match exp {
            Some(Ty::Num(n)) if fits(*n) => Some(Ty::Num(*n)),
            _ => None,
        })
    }

    pub(crate) fn idiv_call(
        &mut self,
        c: &'s CallExpression<'s>,
        args: &[&'s Expression<'s>],
        exp: Option<&Ty>,
    ) -> R<Ty> {
        let [a, b] = args else {
            return err(c.span, "`idiv` takes 2 argument(s)");
        };
        let t = self
            .place_of(args, exp, |n| !n.is_float())?
            .unwrap_or(Ty::I64);
        let Some(n) = t.int() else {
            return err(
                c.span,
                format!(
                    "`idiv` divides integers, not {}: for f64 and f32 use `/`",
                    self.ty_name(&t)
                ),
            );
        };
        self.expr_as(a, &t)?;
        self.expr_as(b, &t)?;
        self.int_divide(n);
        Ok(t)
    }

    pub(crate) fn math_call(
        &mut self,
        c: &'s CallExpression<'s>,
        method: &str,
        span: Span,
        args: &[&'s Expression<'s>],
        exp: Option<&Ty>,
    ) -> R<Ty> {
        let n = match method {
            "sqrt" | "floor" | "ceil" | "abs" | "trunc" | "round" => 1,
            "min" | "max" => 2,
            _ => return err(span, format!("Math.{method} is not supported")),
        };
        if args.len() != n {
            return err(c.span, format!("Math.{method} takes {n} argument(s)"));
        }
        let t = self.place_of(args, exp, Num::is_float)?.unwrap_or(Ty::F64);
        let Some(k @ (Num::F32 | Num::F64)) = t.num() else {
            return err(
                c.span,
                format!(
                    "Math.{method} takes f64 or f32, not {}: convert with `toF64(...)`",
                    self.ty_name(&t)
                ),
            );
        };
        for a in args {
            self.expr_as(a, &t)?;
        }
        let f32 = k == Num::F32;
        match method {
            "round" => {
                if f32 {
                    self.e(I::F64PromoteF32);
                }
                self.js_round();
                if f32 {
                    self.e(I::F32DemoteF64);
                }
            }
            "sqrt" => self.e(if f32 { I::F32Sqrt } else { I::F64Sqrt }),
            "floor" => self.e(if f32 { I::F32Floor } else { I::F64Floor }),
            "ceil" => self.e(if f32 { I::F32Ceil } else { I::F64Ceil }),
            "abs" => self.e(if f32 { I::F32Abs } else { I::F64Abs }),
            "trunc" => self.e(if f32 { I::F32Trunc } else { I::F64Trunc }),
            "min" => self.e(if f32 { I::F32Min } else { I::F64Min }),
            _ => self.e(if f32 { I::F32Max } else { I::F64Max }),
        }
        Ok(t)
    }
}
