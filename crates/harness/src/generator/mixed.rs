use std::fmt::Write as _;

use super::{Gen, Ty, Var};

impl Gen<'_> {
    pub(super) fn mixed_expr(&mut self, d: u32) {
        match self.pick(8) {
            k @ 0..=2 => {
                let op = ["+", "-", "*"][k];
                let whole_first = self.chance(50);
                self.w("(");
                self.expr(if whole_first { Ty::I64 } else { Ty::F64 }, d + 1);
                let _ = write!(self.out, " {op} ");
                self.expr(if whole_first { Ty::F64 } else { Ty::I64 }, d + 1);
                self.w(")");
            }
            3 => self.binary(Ty::I64, "/", d),
            4 => {
                self.w("(");
                self.expr(Ty::F64, d + 1);
                self.w(" % ");
                let t = self.number();
                self.expr(t, d + 1);
                self.w(")");
            }
            5 => {
                let m = ["max", "min"][self.pick(2)];
                let _ = write!(self.out, "Math.{m}(");
                let t = self.number();
                self.expr(t, d + 1);
                self.w(", ");
                self.expr(Ty::F64, d + 1);
                self.w(")");
            }
            6 => {
                let m = ["floor", "round", "ceil", "sqrt"][self.pick(4)];
                let _ = write!(self.out, "Math.{m}(");
                let t = self.number();
                self.expr(t, d + 1);
                self.w(")");
            }
            _ => {
                self.w("(");
                self.expr(Ty::Bool, d + 1);
                self.w(" ? ");
                self.expr(Ty::I64, d + 1);
                self.w(" : ");
                self.expr(Ty::F64, d + 1);
                self.w(")");
            }
        }
    }

    pub(super) fn number(&mut self) -> Ty {
        if self.chance(50) { Ty::I64 } else { Ty::F64 }
    }

    fn whole(&mut self) -> usize {
        self.pick(20)
    }

    pub(super) fn untyped_number(&mut self) {
        let name = self.name("v");
        let (a, b) = (self.whole(), self.whole());
        match self.pick(3) {
            0 => {
                let _ = write!(self.out, "let {name} = {a};\n{name} += ");
                self.expr(Ty::F64, 1);
                self.w(";\n");
            }
            1 => {
                let list = self.name("n");
                let _ = write!(self.out, "const {list} = [{a}, {b}];\n{list}.push(");
                self.expr(Ty::F64, 1);
                let _ = write!(
                    self.out,
                    ");\nlet {name} = {list}.reduce((a, b) => a + b, 0) / {list}.length;\n"
                );
            }
            _ => {
                let o = self.name("n");
                let _ = write!(
                    self.out,
                    "const {o} = {{ a: {a}, b: [{{ c: {b} }}] }};\n{o}.a -= "
                );
                self.expr_at_once(Ty::F64, 1);
                let _ = write!(self.out, ";\n{o}.b.push({{ c: ");
                self.expr(Ty::F64, 1);
                let _ = write!(
                    self.out,
                    " }});\nlet {name} = {o}.b.reduce((a, b) => a + b.c, {o}.a);\n"
                );
            }
        }
        self.vars.push(Var {
            name,
            ty: Ty::F64,
            mutable: true,
        });
    }
}
