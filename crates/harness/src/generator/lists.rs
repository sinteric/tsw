use std::fmt::Write as _;

use super::{Gen, Ty, Var};

impl Gen<'_> {
    pub(super) fn list_change(&mut self) {
        let k = self.pick(self.arrays.len());
        let a = self.arrays[k].clone();
        match self.pick(6) {
            k @ 0..=1 => {
                let m = ["pop", "shift"][k];
                let v = self.name("v");
                let _ = write!(self.out, "const {v} = {a}.{m}() ?? ");
                self.leaf(Ty::I64);
                self.w(";\n");
                self.vars.push(Var {
                    name: v,
                    ty: Ty::I64,
                    mutable: false,
                });
            }
            k @ 2..=3 => {
                let m = ["push", "unshift"][k - 2];
                let _ = write!(self.out, "{a}.{m}(");
                self.items(true);
                self.w(");\n");
            }
            4 => {
                let _ = write!(self.out, "{a}.splice(");
                self.cut();
                self.w(");\n");
            }
            _ => {
                let _ = write!(self.out, "{a}.fill(");
                self.expr(Ty::I64, 1);
                self.w(", ");
                self.small_index();
                self.w(");\n");
            }
        }
    }

    fn items(&mut self, first: bool) {
        if self.loops == 0 {
            self.more_args(first, 1);
        } else {
            self.w(if first { "" } else { ", " });
            self.expr(Ty::I64, 1);
        }
    }

    fn cut(&mut self) {
        self.small_index();
        if self.chance(80) {
            self.w(", ");
            self.small_index();
            if self.chance(60) {
                self.items(false);
            }
        }
    }

    pub(super) fn list_made(&mut self) {
        if self.chance(25) {
            self.list_from_places();
            return;
        }
        let name = self.name("a");
        let _ = write!(self.out, "const {name} = ");
        if self.readable() == 0 || self.chance(30) {
            self.list_from_length();
        } else {
            self.list_from_list();
        }
        self.w(";\n");
        self.arrays.push(name);
    }

    fn list_from_places(&mut self) {
        let places = self.name("p");
        if self.chance(50) {
            let _ = write!(self.out, "const {places} = new Array<i64>(");
        } else {
            let held = ["(i64 | null)[]", "Array<i64 | null>"][self.pick(2)];
            let _ = write!(self.out, "const {places}: {held} = new Array(");
        }
        self.expr(Ty::I64, 2);
        self.w(" % 5);\n");
        if self.chance(70) {
            let (i, by) = (self.name("i"), 1 + self.pick(2));
            let _ = write!(
                self.out,
                "for (let {i} = 0; {i} < {places}.length; {i} += {by}) {places}[{i}] = "
            );
            self.expr_at_once(Ty::I64, 1);
            self.w(";\n");
        }
        if self.chance(40) {
            let _ = write!(self.out, "if ({places}.length > 1) {places}[1] ??= ");
            self.expr(Ty::I64, 1);
            self.w(";\n");
        }
        let name = self.name("a");
        let _ = write!(self.out, "const {name} = {places}");
        if self.chance(50) {
            self.w(".filter((x) => x !== null);\n");
        } else {
            self.w(".map((x) => x ?? ");
            self.leaf(Ty::I64);
            self.w(");\n");
        }
        self.arrays.push(name);
    }

    fn list_from_length(&mut self) {
        if self.chance(50) {
            self.w("new Array<i64>(");
            self.expr(Ty::I64, 2);
            self.w(" % 5).fill(");
            self.expr(Ty::I64, 1);
            self.w(")");
        } else {
            self.w("Array.from({ length: ");
            self.expr(Ty::I64, 2);
            let i = self.name("i");
            let _ = write!(self.out, " % 5 }}, (_, {i}) => ");
            let mark = self.vars.len();
            self.vars.push(Var {
                name: i,
                ty: Ty::I64,
                mutable: false,
            });
            self.expr_at_once(Ty::I64, 1);
            self.vars.truncate(mark);
            self.w(")");
        }
    }

    fn list_from_list(&mut self) {
        let a = self.some_array();
        match self.pick(6) {
            0 => {
                let b = self.some_array();
                let _ = write!(self.out, "{a}.concat({b}, [");
                self.expr(Ty::I64, 1);
                self.w("])");
            }
            1 => {
                let _ = write!(self.out, "{a}.toSpliced(");
                self.cut();
                self.w(")");
            }
            2 => {
                let _ = write!(self.out, "{a}.with(");
                self.small_index();
                self.w(", ");
                self.expr(Ty::I64, 1);
                self.w(")");
            }
            3 => {
                let b = self.some_array();
                let x = self.name("x");
                let _ = write!(self.out, "{a}.flatMap(({x}, i) => [{x}, i, ...{b}])");
            }
            4 => {
                let x = self.name("x");
                let _ = write!(
                    self.out,
                    "{a}.flatMap(({x}, i) => ({x} % 3 === 0 ? [{x}, i] : "
                );
                self.leaf(Ty::I64);
                self.w("))");
            }
            _ => {
                let b = self.some_array();
                let _ = write!(self.out, "[{a}, {b}].flat()");
            }
        }
    }

    pub(super) fn list_read(&mut self, d: u32) {
        let a = self.some_array();
        match self.pick(6) {
            5 => {
                let f = ["abs", "round", "sign", "ceil", "trunc"][self.pick(5)];
                let _ = write!(
                    self.out,
                    "toI64({a}.map((x) => (x % 100) / 4).map(Math.{f}).reduce((s, x) => s + x, 0))"
                );
            }
            0 => {
                let _ = write!(self.out, "({a}.at(");
                self.small_index();
                self.w(") ?? ");
                self.leaf(Ty::I64);
                self.w(")");
            }
            1 => {
                let _ = write!(self.out, "({a}.findLast(");
                self.lambda(&[Ty::I64], Ty::Bool, d);
                self.w(") ?? ");
                self.leaf(Ty::I64);
                self.w(")");
            }
            2 => {
                let _ = write!(self.out, "{a}.findLastIndex(");
                self.lambda(&[Ty::I64, Ty::I64], Ty::Bool, d);
                self.w(")");
            }
            3 => {
                let m = ["indexOf", "lastIndexOf"][self.pick(2)];
                let _ = write!(self.out, "{a}.{m}(");
                self.leaf(Ty::I64);
                self.w(", ");
                self.small_index();
                self.w(")");
            }
            _ => {
                let _ = write!(self.out, "{a}.reduceRight<i64>(");
                self.lambda(&[Ty::I64, Ty::I64], Ty::I64, d);
                self.w(", ");
                self.leaf(Ty::I64);
                self.w(")");
            }
        }
    }
}
