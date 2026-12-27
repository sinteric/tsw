use std::fmt::Write as _;

use super::{Func, Gen, Ty, Var};

pub(super) type Inside = ([bool; 3], Vec<(String, bool)>);

impl Gen<'_> {
    pub(super) fn form(&mut self, ret: Ty) {
        let nested = self.depth < 3;
        match self.pick(13) {
            0 if nested && self.loops < 2 => self.do_while(ret),
            1 if nested => self.switch(ret),
            2 | 3 if nested && self.inside < 2 => self.local(),
            4 if self.in_async && nested && self.inside < 2 => self.async_local(),
            5 => self.fields(ret),
            6 => self.swap(),
            8 | 9 if nested => self.try_stmt(ret),
            10 => self.throw_when(),
            11 => self.jump(),
            12 if self.inside < 2 => self.taken(),
            _ => self.elements(),
        }
    }

    pub(super) fn enter(&mut self) -> Inside {
        let ways = [self.in_loop, self.in_switch, self.in_finally];
        let was = (ways, std::mem::take(&mut self.labels));
        self.leave(([false; 3], vec![]));
        was
    }

    pub(super) fn leave(&mut self, was: Inside) {
        ([self.in_loop, self.in_switch, self.in_finally], self.labels) = was;
    }

    fn named(&mut self, prefix: &str, ty: Ty, mutable: bool) -> String {
        let name = self.name(prefix);
        self.vars.push(Var {
            name: name.clone(),
            ty,
            mutable,
        });
        name
    }

    fn do_while(&mut self, ret: Ty) {
        let i = self.name("i");
        let bound = 1 + self.pick(5);
        let _ = writeln!(self.out, "let {i} = 0;");
        self.indent();
        self.labelled(|g| g.turns(ret, &i, bound));
    }

    fn turns(&mut self, ret: Ty, i: &str, bound: usize) {
        self.w("do {\n");
        self.depth += 1;
        self.indent();
        let _ = writeln!(self.out, "{i}++;");
        let mark = (self.vars.len(), self.arrays.len(), self.funcs.len());
        self.vars.push(Var {
            name: i.to_owned(),
            ty: Ty::I64,
            mutable: false,
        });
        let outer = (self.in_loop, self.in_switch);
        (self.in_loop, self.in_switch) = (true, false);
        self.loops += 1;
        for _ in 0..=self.pick(3) {
            self.stmt(ret);
        }
        if self.chance(30) {
            self.indent();
            self.w("if (");
            self.expr(Ty::Bool, 1);
            let jump = if self.chance(50) { "continue" } else { "break" };
            let _ = writeln!(self.out, ") {jump};");
            self.stmt(ret);
        }
        self.loops -= 1;
        (self.in_loop, self.in_switch) = outer;
        self.vars.truncate(mark.0);
        self.arrays.truncate(mark.1);
        self.funcs.truncate(mark.2);
        self.depth -= 1;
        self.indent();
        let _ = write!(self.out, "}} while ({i} < {bound}");
        if self.chance(40) {
            self.w(" && ");
            self.expr(Ty::Bool, 1);
        }
        self.w(");\n");
    }

    pub(super) fn fresh_value(&mut self, t: Ty) {
        let _ = write!(self.out, "pick<{}>(true, ", t.name());
        self.expr(t, 1);
        self.w(", ");
        self.leaf(t);
        self.w(")");
    }

    fn switch(&mut self, ret: Ty) {
        let truth = self.chance(30);
        let t = if truth { Ty::Bool } else { self.ty() };
        self.w("switch (");
        if truth {
            self.w("true");
        } else {
            self.fresh_value(t);
        }
        self.w(") {\n");
        self.depth += 1;
        for _ in 0..=self.pick(3) {
            for _ in 0..=self.pick(2) {
                self.indent();
                self.w("case ");
                self.fresh_value(t);
                self.w(":\n");
            }
            self.arm(ret);
        }
        if self.chance(50) {
            self.indent();
            self.w("default:\n");
            self.arm(ret);
        }
        self.depth -= 1;
        self.indent();
        self.w("}\n");
    }

    fn arm(&mut self, ret: Ty) {
        self.depth += 1;
        self.indent();
        let was = std::mem::replace(&mut self.in_switch, true);
        self.block(ret);
        self.in_switch = was;
        self.w("\n");
        self.indent();
        self.w("break;\n");
        self.depth -= 1;
    }

    fn local(&mut self) {
        let name = self.name("l");
        let ret = self.ty();
        let rec = self.chance(30);
        let arrow = self.chance(40);
        let mut params: Vec<Ty> = (0..self.pick(3)).map(|_| self.ty()).collect();
        if rec {
            params.insert(0, Ty::I64);
        }
        let outer = (self.vars.clone(), std::mem::take(&mut self.arrays));
        let was = (self.depth, self.loops, self.in_async, self.funcs.len());
        let flags = self.enter();
        self.in_async = false;
        if arrow {
            let _ = write!(self.out, "const {name} = (");
        } else {
            let _ = write!(self.out, "function {name}(");
        }
        let least = self.local_params(&params);
        let rest = self.chance(25);
        if rest {
            self.rest_param(params.is_empty());
        }
        self.w(")");
        if rec || ret == Ty::F64 || self.chance(50) {
            let tn = self.tname(ret);
            let _ = write!(self.out, ": {tn}");
        }
        self.w(if arrow { " => {\n" } else { " {\n" });
        self.inside += 1;
        self.depth += 1;
        if rec {
            self.indent();
            let _ = write!(self.out, "if ({} <= 0) return ", self.first);
            self.expr(ret, 1);
            self.w(";\n");
        }
        let first = self.first.clone();
        for _ in 0..self.pick(3) {
            self.stmt(ret);
        }
        self.indent();
        self.w("return ");
        if rec {
            self.again(&name, &first, (&params, ret));
        } else {
            self.expr(ret, 1);
        }
        self.w(";\n");
        self.inside -= 1;
        (self.depth, self.loops, self.in_async) = (was.0, was.1, was.2);
        self.leave(flags);
        self.funcs.truncate(was.3);
        (self.vars, self.arrays) = outer;
        self.indent();
        self.w(if arrow { "};\n" } else { "}\n" });
        self.funcs.push(Func {
            name,
            params,
            ret,
            least,
            rec,
            local: true,
            rest,
        });
    }

    pub(super) fn rest_param(&mut self, first: bool) {
        let name = self.name("a");
        self.w(if first { "..." } else { ", ..." });
        let _ = write!(self.out, "{name}: i64[]");
        self.arrays.push(name);
    }

    pub(super) fn more_args(&mut self, mut first: bool, d: u32) {
        for _ in 0..self.pick(4) {
            self.w(if first { "" } else { ", " });
            first = false;
            if self.readable() > 0 && self.chance(50) {
                let a = self.some_array();
                let _ = write!(self.out, "...{a}");
            } else {
                self.expr(Ty::I64, d + 1);
            }
        }
    }

    fn local_params(&mut self, params: &[Ty]) -> usize {
        let mut least = params.len();
        for (k, t) in params.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            let p = self.named("p", *t, false);
            if k == 0 {
                self.first.clone_from(&p);
            }
            self.w(&p);
            let given = k > 0 && (least < params.len() || self.chance(30));
            if given && *t != Ty::F64 && self.chance(50) {
                self.w(if *t == Ty::I64 { " = 3" } else { " = true" });
                least = least.min(k);
                continue;
            }
            let tn = self.tname(*t);
            let _ = write!(self.out, ": {tn}");
            if given {
                self.w(if *t == Ty::Bool { " = false" } else { " = 2" });
                least = least.min(k);
            }
        }
        least
    }

    fn again(&mut self, name: &str, first: &str, (params, ret): (&[Ty], Ty)) {
        let op = match ret {
            Ty::I64 => " - ",
            Ty::F64 => " + ",
            Ty::Bool => " !== ",
        };
        self.w("(");
        self.expr(ret, 2);
        let _ = write!(self.out, "{op}{name}({first} - 1");
        for t in &params[1..] {
            self.w(", ");
            self.expr(*t, 2);
        }
        self.w("))");
    }

    fn async_local(&mut self) {
        let name = self.name("g");
        let arrow = self.chance(50);
        let k = self.name("p");
        if arrow {
            let _ = writeln!(
                self.out,
                "const {name} = async ({k}: i64): Promise<i64> => {{"
            );
        } else {
            let _ = writeln!(self.out, "async function {name}({k}: i64) {{");
        }
        let outer = (self.vars.clone(), std::mem::take(&mut self.arrays));
        let was = (self.depth, self.loops, self.funcs.len());
        let flags = self.enter();
        self.vars.push(Var {
            name: k,
            ty: Ty::I64,
            mutable: false,
        });
        self.inside += 1;
        self.depth += 1;
        for _ in 0..=self.pick(3) {
            self.stmt(Ty::I64);
        }
        self.indent();
        self.w("return ");
        self.expr(Ty::I64, 1);
        self.w(";\n");
        self.inside -= 1;
        (self.depth, self.loops) = (was.0, was.1);
        self.leave(flags);
        self.funcs.truncate(was.2);
        (self.vars, self.arrays) = outer;
        self.indent();
        self.w(if arrow { "};\n" } else { "}\n" });
        for _ in 0..=self.pick(2) {
            self.indent();
            let w = self.name("w");
            let _ = write!(self.out, "const {w} = await {name}(");
            self.expr(Ty::I64, 1);
            self.w(");\n");
            self.vars.push(Var {
                name: w,
                ty: Ty::I64,
                mutable: false,
            });
        }
    }

    fn fields(&mut self, ret: Ty) {
        let mutable = self.chance(40);
        let kw = if mutable { "let" } else { "const" };
        if self.loops < 2 && self.depth < 3 && self.chance(30) {
            let mark = self.vars.len();
            let (id, done) = (self.name("v"), self.name("v"));
            let _ = write!(self.out, "for ({kw} {{ id: {id}, done: {done} }} of rows(");
            let n = self.pick(4);
            let _ = write!(self.out, "{n})) ");
            for (name, ty) in [(id, Ty::I64), (done, Ty::Bool)] {
                self.vars.push(Var { name, ty, mutable });
            }
            self.loops += 1;
            self.block(ret);
            self.loops -= 1;
            self.vars.truncate(mark);
            self.w("\n");
            return;
        }
        let (x, y) = (self.name("v"), self.name("v"));
        let _ = write!(self.out, "{kw} {{ x: {x}, y: {y} }} = point(");
        self.small_index();
        self.w(");\n");
        for name in [x, y] {
            self.vars.push(Var {
                name,
                ty: Ty::I64,
                mutable,
            });
        }
    }

    fn swap(&mut self) {
        let (Some(a), Some(b)) = (self.mutable_var(), self.mutable_var()) else {
            let (a, b) = (self.ty(), self.ty());
            let (x, y) = (self.name("v"), self.name("v"));
            let _ = write!(self.out, "let [{x}, {y}] = [");
            self.fresh_value(a);
            self.w(", ");
            self.fresh_value(b);
            self.w("];\n");
            for (name, ty) in [(x, a), (y, b)] {
                self.vars.push(Var {
                    name,
                    ty,
                    mutable: true,
                });
            }
            return;
        };
        let _ = write!(self.out, "[{}, {}] = [", a.0, b.0);
        self.fresh_value(a.1);
        self.w(", ");
        self.fresh_value(b.1);
        self.w("];\n");
    }

    fn taken(&mut self) {
        let list = match self.readable() {
            0 => "3, 0, 101".to_owned(),
            _ => format!("...{}", self.some_array()),
        };
        let (f, q, x) = (self.name("t"), self.name("q"), self.name("x"));
        let take = if self.chance(50) { "pop" } else { "shift" };
        let most = self.pick(5);
        let _ = writeln!(self.out, "const {f} = ({q}: i64[]): i64 => {{");
        self.depth += 1;
        self.indent();
        let _ = writeln!(self.out, "let {x}: i64 | null;");
        self.indent();
        self.w("let sum = 0;\n");
        self.indent();
        let _ = writeln!(
            self.out,
            "while (({x} = {q}.{take}()) !== null && sum++ < {most}) sum += {x} % 100;"
        );
        self.indent();
        let _ = write!(self.out, "return sum + ({x} ??= ");
        self.expr_at_once(Ty::I64, 2);
        let _ = writeln!(self.out, ") % 100 + {x} % 10;");
        self.depth -= 1;
        self.indent();
        self.w("};\n");
        self.indent();
        let n = self.name("n");
        let _ = writeln!(self.out, "let {n} = {f}([{list}]);");
        self.vars.push(Var {
            name: n,
            ty: Ty::I64,
            mutable: true,
        });
    }

    fn elements(&mut self) {
        if self.readable() == 0 {
            return self.w(";\n");
        }
        let a = self.some_array();
        let (x, y) = (self.name("n"), self.name("v"));
        let or = self.pick(9);
        let _ = write!(self.out, "const [{x}, {y} = {or}");
        let rest = self.chance(50).then(|| self.name("a"));
        if let Some(r) = &rest {
            let _ = write!(self.out, ", ...{r}");
        }
        let _ = writeln!(self.out, "] = {a};");
        self.indent();
        let v = self.name("v");
        let _ = writeln!(
            self.out,
            "const {v}: i64 = pick<i64 | null>(true, {x}, null) ?? {y};"
        );
        for name in [y, v] {
            self.vars.push(Var {
                name,
                ty: Ty::I64,
                mutable: false,
            });
        }
        self.arrays.extend(rest);
    }
}
