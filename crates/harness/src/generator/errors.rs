use std::fmt::Write as _;

use super::{Gen, Ty, Var};

pub(super) const CLASSES: &str = "class Fault extends Error {
  name = \"Fault\";
  readonly code: i64;
  constructor(code: i64, message: string = \"fault\") {
    super(message);
    this.code = code;
  }
  half(): i64 {
    return idiv(this.code, 2);
  }
}

class Near extends Fault {
  constructor(code: i64) {
    super(code, `near ${code}`);
  }
}

class Bare extends Error {}

function codeOf(e: unknown): i64 {
  if (e instanceof Near) {
    return e.half();
  }
  if (e instanceof Fault) {
    return e.code;
  }
  return e instanceof Error ? e.message.length : -1;
}

function fault(code: i64): never {
  if (code > 3) {
    throw new Near(code);
  }
  throw new Fault(code);
}

";

impl Gen<'_> {
    pub(super) fn throw(&mut self) {
        match self.pick(7) {
            0 | 1 => {
                self.w("throw new Error(");
                self.template(2);
                self.w(");\n");
            }
            2 => {
                self.w("throw new Bare(");
                if self.chance(50) {
                    self.template(2);
                }
                self.w(");\n");
            }
            k => {
                let throws = [
                    "throw new Fault(",
                    "throw new Near(",
                    "fault(",
                    "refuseNum(",
                ];
                self.w(throws[k - 3]);
                self.expr(Ty::I64, 1);
                self.w(");\n");
            }
        }
    }

    fn when(&mut self, then: impl FnOnce(&mut Self)) {
        self.w("if (");
        self.fresh_value(Ty::Bool);
        self.w(") {\n");
        self.depth += 1;
        self.indent();
        then(self);
        self.depth -= 1;
        self.indent();
        self.w("}\n");
    }

    pub(super) fn throw_when(&mut self) {
        self.when(Self::throw);
    }

    pub(super) fn jump_out(&mut self) {
        let k = self.pick(self.labels.len());
        let word = ["continue", "break"][self.pick(2)];
        self.when(|g| {
            let way = &mut g.labels[k];
            way.1 = true;
            let _ = writeln!(g.out, "{word} {};", way.0);
        });
    }

    pub(super) fn jump(&mut self) {
        if !self.labels.is_empty() && self.chance(50) {
            return self.jump_out();
        }
        let words: &[&str] = match (self.in_loop, self.in_switch) {
            (true, true) => &["continue"],
            (true, false) => &["continue", "break"],
            _ => return self.w(";\n"),
        };
        let word = words[self.pick(words.len())];
        self.when(|g| {
            let _ = writeln!(g.out, "{word};");
        });
    }

    pub(super) fn try_stmt(&mut self, ret: Ty) {
        let (catches, last) = [(true, false), (true, true), (false, true)][self.pick(3)];
        self.w("try ");
        self.block_then(ret, |g| {
            if g.chance(50) {
                g.throw_when();
            } else {
                g.w(";\n");
            }
        });
        if catches {
            self.catch(ret);
        }
        if last {
            self.w(" finally ");
            let was = self.enter();
            self.in_finally = true;
            self.block(ret);
            self.leave(was);
        }
        self.w("\n");
    }

    fn catch(&mut self, ret: Ty) {
        if self.chance(15) {
            self.w(" catch ");
            return self.block(ret);
        }
        let e = self.name("e");
        let code = self.name("v");
        let _ = writeln!(self.out, " catch ({e}) {{");
        self.depth += 1;
        self.indent();
        let _ = writeln!(self.out, "const {code} = codeOf({e});");
        self.vars.push(Var {
            name: code,
            ty: Ty::I64,
            mutable: false,
        });
        self.indent();
        self.block_then(ret, |g| match g.pick(4) {
            0 => {
                let _ = writeln!(g.out, "throw {e};");
            }
            1 => {
                let v = g.name("v");
                let _ = writeln!(g.out, "const {v} = `${{{e}}}`.length;");
            }
            _ => g.w(";\n"),
        });
        self.vars.pop();
        self.w("\n");
        self.depth -= 1;
        self.indent();
        self.w("}");
    }
}
