use std::fmt::Write as _;

mod dates;
mod errors;
mod forms;
mod json;
mod keepers;
mod kinds;
mod lists;
mod maps;
mod members;
mod mixed;
mod objects;
mod patterns;
mod records;
mod steps;
mod text_types;
mod texts;
mod together;
mod unknown;

pub use dates::generate_dates;
pub use json::generate_json;
pub use keepers::generate_keepers;
pub use kinds::generate_kinds;
pub use maps::generate_maps;
pub use members::generate_members;
pub use objects::generate_objects;
pub use patterns::generate_patterns;
pub use records::generate_records;
pub use steps::generate_steps;
pub use text_types::generate_text_types;
pub use texts::generate_texts;
pub use together::generate_together;
pub use unknown::generate_unknown;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    I64,
    F64,
    Bool,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::I64 => "i64",
            Ty::F64 => "f64",
            Ty::Bool => "boolean",
        }
    }
}

#[derive(Clone)]
struct Var {
    name: String,
    ty: Ty,
    mutable: bool,
}

#[derive(Clone)]
struct Func {
    name: String,
    params: Vec<Ty>,
    ret: Ty,
    least: usize,
    rec: bool,
    local: bool,
    rest: bool,
}

struct Gen<'b> {
    bytes: &'b [u8],
    at: usize,
    out: String,
    vars: Vec<Var>,
    arrays: Vec<String>,
    const_arrays: Vec<String>,
    consts: Vec<Var>,
    funcs: Vec<Func>,
    fresh: u32,
    depth: u32,
    loops: u32,
    in_loop: bool,
    in_switch: bool,
    in_finally: bool,
    labels: Vec<(String, bool)>,
    in_async: bool,
    in_kept: bool,
    hands: bool,
    inside: u32,
    first: String,
}

const INTS: [&str; 14] = [
    "0",
    "1",
    "2",
    "3",
    "7",
    "-5",
    "10",
    "-1",
    "100",
    "64",
    "1000003",
    "9223372036854775807",
    "-9223372036854775807",
    "4611686018427387904",
];
const FLOATS: [&str; 11] = [
    "0.0", "1.5", "-2.25", "10.0", "0.1", "1e300", "3.0", "-0.5", "0", "2", "100",
];

const SINGLES: [&str; 11] = [
    "0.0", "1.5", "-2.25", "10.0", "0.1", "3e38", "3.0", "-0.5", "0", "2", "1e-40",
];

const WIDE_INTS: [(&str, u32, &str, &str); 7] = [
    ("i8", 8, "-128", "127"),
    ("i16", 16, "-32768", "32767"),
    ("i32", 32, "-2147483648", "2147483647"),
    ("u8", 8, "0", "255"),
    ("u16", 16, "0", "65535"),
    ("u32", 32, "0", "4294967295"),
    ("u64", 64, "0", "18446744073709551615"),
];

const CELL: &str = "declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

";

const SIZES: &str = "type Size = \"s\" | \"m\" | \"l\";

function sizeOf(n: i64): Size {
  if (n < 0) {
    return \"s\";
  }
  if (n < 100) {
    return \"m\";
  }
  return \"l\";
}

function rank(s: Size): i64 {
  switch (s) {
    case \"s\":
      return 1;
    case \"m\":
      return 2;
    case \"l\":
      return 3;
  }
}

function grow(s: Size): Size {
  switch (s) {
    case \"s\":
      return \"m\";
    default:
      return \"l\";
  }
}

";

pub fn generate(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: String::new(),
        vars: Vec::new(),
        arrays: Vec::new(),
        const_arrays: Vec::new(),
        consts: Vec::new(),
        funcs: Vec::new(),
        fresh: 0,
        depth: 0,
        loops: 0,
        in_loop: false,
        in_switch: false,
        in_finally: false,
        labels: vec![],
        in_async: false,
        in_kept: false,
        hands: false,
        inside: 0,
        first: String::new(),
    };
    g.program();
    g.out
}

impl Gen<'_> {
    fn byte(&mut self) -> u8 {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        b
    }

    fn pick(&mut self, n: usize) -> usize {
        usize::from(self.byte()) % n.max(1)
    }

    fn chance(&mut self, percent: u8) -> bool {
        self.byte() % 100 < percent
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn ty(&mut self) -> Ty {
        match self.pick(5) {
            0..=2 => Ty::I64,
            3 => Ty::F64,
            _ => Ty::Bool,
        }
    }

    fn tname(&mut self, t: Ty) -> &'static str {
        if t == Ty::F64 && self.chance(50) {
            "number"
        } else {
            t.name()
        }
    }

    fn w(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn indent(&mut self) {
        for _ in 0..=self.depth {
            self.w("  ");
        }
    }

    fn program(&mut self) {
        self.w("declare function getNum(k: i64): i64;\n");
        self.w("declare function loadNum(k: i64): Promise<i64>;\n");
        self.w("declare function askNum(k: i64): i64;\n");
        self.w("declare function askLater(k: i64): Promise<i64>;\n");
        self.w("declare function refuseNum(k: i64): never;\n");
        self.w("declare function refuseLater(k: i64): Promise<never>;\n");
        self.w("declare function applyNow(f: (x: i64) => i64): i64;\n");
        self.w("declare function later(f: () => i64): void;\n");
        self.w("type Row = { id: i64; name: string; done: boolean };\n");
        self.w("type Point = { x: i64; y: i64 };\n");
        self.w("declare function rows(n: i64): Row[];\n");
        self.w("declare function total(rs: Row[]): i64;\n");
        self.w("declare function echoRows(rs: Row[]): Row[];\n");
        self.w("declare function point(k: i64): Point;\n");
        self.w("declare function half(k: i64): i64 | null;\n\n");
        self.w("type Box<T> = { v: T };\n\n");
        self.w("function unbox<T>(b: Box<T>): T {\n  return b.v;\n}\n\n");
        self.w("function pick<T>(c: boolean, a: T, b: T): T {\n  return c ? a : b;\n}\n\n");
        self.w(SIZES);
        self.w(errors::CLASSES);
        for _ in 0..self.pick(4) {
            self.module_const();
        }
        let helpers = self.pick(3);
        for _ in 0..helpers {
            self.function(false, false);
        }
        let exports = 1 + self.pick(3);
        for _ in 0..exports {
            let asy = self.chance(30);
            self.function(true, asy);
        }
    }

    fn const_array(&mut self) {
        let name = self.name("KA");
        let _ = write!(self.out, "const {name}: i64[] = [");
        let ints: Vec<String> = self
            .consts
            .iter()
            .filter(|c| c.ty == Ty::I64)
            .map(|c| c.name.clone())
            .collect();
        let n = 1 + self.pick(4);
        for k in 0..n {
            if k > 0 {
                self.w(", ");
            }
            match ints.last() {
                Some(c) if self.chance(30) => self.w(c),
                _ => {
                    let lit = INTS[self.pick(10)];
                    self.w(lit);
                }
            }
        }
        if let Some(a) = self.const_arrays.last().cloned()
            && self.chance(40)
        {
            let _ = write!(self.out, ", ...{a}");
        }
        self.w("];\n");
        self.const_arrays.push(name);
    }

    fn module_const(&mut self) {
        if self.chance(25) {
            self.const_array();
            return;
        }
        let t = self.ty();
        let name = self.name("K");
        let tn = self.tname(t);
        let _ = write!(self.out, "const {name}: {tn} = ");
        let earlier: Vec<String> = self
            .consts
            .iter()
            .filter(|c| c.ty == t)
            .map(|c| c.name.clone())
            .collect();
        match t {
            Ty::Bool => {
                let v = if self.chance(50) { "true" } else { "false" };
                match earlier.last() {
                    Some(k) if self.chance(50) => {
                        let _ = write!(self.out, "!{k} || {v}");
                    }
                    _ => self.w(v),
                }
            }
            Ty::I64 | Ty::F64 => {
                let lit = if t == Ty::I64 {
                    INTS[self.pick(10)]
                } else {
                    FLOATS[self.pick(FLOATS.len())]
                };
                match earlier.last() {
                    Some(k) if self.chance(60) => {
                        let op = if self.chance(50) { "+" } else { "-" };
                        let _ = write!(self.out, "{k} {op} {lit}");
                    }
                    _ => self.w(lit),
                }
            }
        }
        self.w(";\n");
        self.consts.push(Var {
            name,
            ty: t,
            mutable: false,
        });
    }

    fn function(&mut self, export: bool, asy: bool) {
        let name = self.name(if export { "e" } else { "f" });
        let ret = self.ty();
        let n = if export {
            1 + self.pick(2)
        } else {
            self.pick(3)
        };
        let params: Vec<Ty> = (0..n)
            .map(|_| {
                if export && self.chance(70) {
                    Ty::I64
                } else {
                    self.ty()
                }
            })
            .collect();
        self.vars.clone_from(&self.consts);
        self.arrays.clear();
        self.in_async = asy;
        self.hands = export && !asy;
        if export {
            self.w("export ");
        }
        if asy {
            self.w("async ");
        }
        let _ = write!(self.out, "function {name}(");
        for (k, t) in params.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            let p = format!("p{k}");
            let tn = self.tname(*t);
            let _ = write!(self.out, "{p}: {tn}");
            let mutable = self.chance(40);
            self.vars.push(Var {
                name: p,
                ty: *t,
                mutable,
            });
        }
        let rest = !export && self.chance(25);
        if rest {
            self.rest_param(params.is_empty());
        }
        if asy {
            let tn = self.tname(ret);
            let _ = writeln!(self.out, "): Promise<{tn}> {{");
        } else {
            let tn = self.tname(ret);
            let _ = writeln!(self.out, "): {tn} {{");
        }
        self.depth = 0;
        self.loops = 0;
        let count = 1 + self.pick(6);
        let shared = self.funcs.len();
        for _ in 0..count {
            self.stmt(ret);
        }
        self.indent();
        self.w("return ");
        self.expr(ret, 0);
        self.w(";\n}\n\n");
        self.funcs.truncate(shared);
        if !export {
            self.funcs.push(Func {
                name,
                least: params.len(),
                params,
                ret,
                rec: false,
                local: false,
                rest,
            });
        }
    }

    fn block(&mut self, ret: Ty) {
        self.block_then(ret, |_| ());
    }

    fn looped(&mut self, ret: Ty) {
        let was = (self.in_loop, self.in_switch);
        (self.in_loop, self.in_switch) = (true, false);
        self.loops += 1;
        let jumps = self.chance(40);
        self.block_then(ret, |g| {
            if jumps {
                g.jump_out();
            }
        });
        self.loops -= 1;
        (self.in_loop, self.in_switch) = was;
    }

    fn for_count(&mut self, ret: Ty) {
        let i = self.name("i");
        let bound = 1 + self.pick(6);
        let _ = write!(self.out, "for (let {i} = 0; {i} < {bound}; {i}++) ");
        self.vars.push(Var {
            name: i,
            ty: Ty::I64,
            mutable: false,
        });
        self.looped(ret);
        self.vars.pop();
        self.w("\n");
    }

    fn labelled(&mut self, make: impl FnOnce(&mut Self)) {
        let at = self.out.len();
        let name = self.name("way");
        self.labels.push((name, false));
        make(self);
        if let Some((name, true)) = self.labels.pop() {
            self.out.insert_str(at, &format!("{name}: "));
        }
    }

    fn block_then(&mut self, ret: Ty, last: impl FnOnce(&mut Self)) {
        self.w("{\n");
        self.depth += 1;
        let saved = self.vars.len();
        let saved_arrays = self.arrays.len();
        let saved_funcs = self.funcs.len();
        let count = 1 + self.pick(3);
        for _ in 0..count {
            self.stmt(ret);
        }
        let from = self.out.len();
        self.indent();
        let indented = self.out.len();
        last(self);
        if self.out.len() == indented {
            self.out.truncate(from);
        }
        self.vars.truncate(saved);
        self.arrays.truncate(saved_arrays);
        self.funcs.truncate(saved_funcs);
        self.depth -= 1;
        self.indent();
        self.w("}");
    }

    fn mutable_var(&mut self) -> Option<(String, Ty)> {
        let ms: Vec<usize> = (0..self.vars.len())
            .filter(|&i| self.vars[i].mutable)
            .collect();
        if ms.is_empty() {
            return None;
        }
        let k = self.pick(ms.len());
        let v = &self.vars[ms[k]];
        Some((v.name.clone(), v.ty))
    }

    fn stmt(&mut self, ret: Ty) {
        self.indent();
        let nested = self.depth < 3;
        match self.pick(16) {
            12..=15 => self.form(ret),
            0..=2 => {
                let t = self.ty();
                let name = self.name("v");
                let mutable = self.chance(70);
                if mutable && nested && self.chance(25) {
                    return self.set_later(ret, t, name);
                }
                let tn = self.tname(t);
                let kw = if mutable { "let" } else { "const" };
                let _ = write!(self.out, "{kw} {name}: {tn} = ");
                self.expr(t, 0);
                self.w(";\n");
                self.vars.push(Var {
                    name,
                    ty: t,
                    mutable,
                });
            }
            3 | 4 => match self.mutable_var() {
                Some((name, t)) => {
                    let op = match (t, self.pick(4)) {
                        (Ty::I64, 0) | (Ty::F64, 0) => " += ",
                        (Ty::I64, 1) => " -= ",
                        (Ty::I64, 2) | (Ty::F64, 1) => " *= ",
                        _ => " = ",
                    };
                    let _ = write!(self.out, "{name}{op}");
                    let t = if t == Ty::F64 { self.number() } else { t };
                    self.expr(t, 0);
                    self.w(";\n");
                }
                None => {
                    self.w("console.log(");
                    for i in 0..self.pick(3) {
                        self.w(if i > 0 { ", " } else { "" });
                        let t = self.ty();
                        self.expr(t, 0);
                    }
                    self.w(");\n");
                }
            },
            5 if nested => {
                self.w("if (");
                self.expr(Ty::Bool, 0);
                self.w(") ");
                self.block(ret);
                if self.chance(50) {
                    self.w(" else ");
                    self.block(ret);
                }
                self.w("\n");
            }
            6 if nested && self.loops < 2 => {
                if self.chance(40) {
                    self.labelled(|g| g.for_of(ret));
                } else {
                    self.labelled(|g| g.for_count(ret));
                }
            }
            7 if self.chance(30) => self.list_made(),
            7 => self.array_decl(),
            8 if !self.arrays.is_empty() => self.array_stmt(),
            10 if nested && self.chance(30) => self.early_return(ret),
            9 if self.in_async => self.load(),
            11 if self.chance(40) => self.untyped_number(),
            11 if self.hands && self.chance(15) => {
                self.w("later(");
                self.kept(&[], 1);
                self.w(");\n");
            }
            11 if self.chance(20) => {
                self.w("assert(pick<boolean>(true, ");
                self.expr(Ty::Bool, 1);
                self.w(", true));\n");
            }
            _ => {
                let t = self.ty();
                let name = self.name("v");
                let tn = self.tname(t);
                let _ = write!(self.out, "let {name}: {tn} = ");
                self.expr(t, 0);
                self.w(";\n");
                self.vars.push(Var {
                    name,
                    ty: t,
                    mutable: true,
                });
            }
        }
    }

    fn set_later(&mut self, ret: Ty, ty: Ty, name: String) {
        let tn = self.tname(ty);
        let _ = writeln!(self.out, "let {name}: {tn};");
        self.indent();
        match self.pick(4) {
            0 => {
                self.w("switch (getNum(");
                self.expr(Ty::I64, 1);
                self.w(") % 3) { case 0: case 2: ");
                self.set(&name, ty);
                self.w(" break; case 1: ");
                self.set(&name, ty);
                self.w(" break; default: ");
                self.set(&name, ty);
                self.w(" }\n");
            }
            1 => {
                self.w("try { ");
                self.set(&name, ty);
                self.w(" } catch { ");
                self.set(&name, ty);
                self.w(" }\n");
            }
            _ => {
                self.w("if (");
                self.expr(Ty::Bool, 1);
                self.w(") ");
                self.block_then(ret, |g| {
                    g.indent();
                    g.set(&name, ty);
                    g.w("\n");
                });
                self.w(" else { ");
                self.set(&name, ty);
                self.w(" }\n");
            }
        }
        let mutable = true;
        self.vars.push(Var { name, ty, mutable });
    }

    fn set(&mut self, name: &str, ty: Ty) {
        let _ = write!(self.out, "{name} = ");
        self.expr(ty, 1);
        self.w(";");
    }

    fn load(&mut self) {
        let name = self.name("w");
        let asks = self.chance(25);
        let load = if asks { "askLater" } else { "loadNum" };
        let _ = write!(self.out, "const {name}: i64 = await {load}(");
        self.expr(Ty::I64, 1);
        self.w(");\n");
        self.vars.push(Var {
            name,
            ty: Ty::I64,
            mutable: false,
        });
    }

    fn for_of(&mut self, ret: Ty) {
        let x = self.name("x");
        let kw = if self.chance(30) { "let" } else { "const" };
        let _ = write!(self.out, "for ({kw} {x} of ");
        let hidden = if !self.arrays.is_empty() && self.chance(60) {
            let k = self.pick(self.arrays.len());
            let a = self.arrays.remove(k);
            self.w(&a);
            Some((k, a))
        } else {
            self.w("[");
            for k in 0..=self.pick(3) {
                if k > 0 {
                    self.w(", ");
                }
                self.expr(Ty::I64, 1);
            }
            self.w("]");
            None
        };
        self.w(") ");
        self.vars.push(Var {
            name: x,
            ty: Ty::I64,
            mutable: kw == "let",
        });
        self.looped(ret);
        self.vars.pop();
        if let Some((k, a)) = hidden {
            self.arrays.insert(k, a);
        }
        self.w("\n");
    }

    fn array_decl(&mut self) {
        let name = self.name("a");
        let n = self.pick(4);
        let _ = write!(self.out, "const {name}: i64[] = [");
        let copy = self.readable() > 0 && self.chance(30);
        if copy {
            let a = self.some_array();
            let _ = write!(self.out, "...{a}");
        }
        for k in 0..n {
            if copy || k > 0 {
                self.w(", ");
            }
            self.expr(Ty::I64, 1);
        }
        self.w("];\n");
        self.arrays.push(name);
    }

    fn array_stmt(&mut self) {
        match self.mutable_var() {
            Some((v, Ty::I64)) if self.chance(30) => {
                let a = self.some_array();
                let _ = write!(self.out, "{a}.forEach(");
                let mark = self.vars.len();
                let x = self.name("x");
                self.vars.push(Var {
                    name: x.clone(),
                    ty: Ty::I64,
                    mutable: false,
                });
                let _ = write!(self.out, "{x} => {{ {v} += ");
                self.expr_at_once(Ty::I64, 1);
                self.w("; });\n");
                self.vars.truncate(mark);
            }
            _ => self.array_op(),
        }
    }

    fn array_op(&mut self) {
        if self.chance(40) {
            return self.list_change();
        }
        let k = self.pick(self.arrays.len());
        let a = self.arrays[k].clone();
        if self.chance(60) {
            let _ = write!(self.out, "{a}.push(");
            self.expr(Ty::I64, 1);
            self.w(");\n");
        } else {
            let _ = write!(self.out, "{a}[");
            self.small_index();
            self.w("] = ");
            self.expr(Ty::I64, 1);
            self.w(";\n");
        }
    }

    fn early_return(&mut self, ret: Ty) {
        if self.in_finally {
            return self.w(";\n");
        }
        self.w("if (");
        self.expr(Ty::Bool, 1);
        self.w(") {\n");
        self.depth += 1;
        self.indent();
        self.w("return ");
        self.expr(ret, 0);
        self.w(";\n");
        self.depth -= 1;
        self.indent();
        self.w("}\n");
    }

    fn small_index(&mut self) {
        if self.chance(60) {
            let k = self.pick(4);
            let _ = write!(self.out, "{k}");
        } else {
            self.expr(Ty::I64, 2);
        }
    }

    fn var_of(&mut self, t: Ty) -> Option<String> {
        let vs: Vec<usize> = (0..self.vars.len())
            .filter(|&i| self.vars[i].ty == t)
            .collect();
        if vs.is_empty() {
            return None;
        }
        let k = self.pick(vs.len());
        Some(self.vars[vs[k]].name.clone())
    }

    fn expr(&mut self, t: Ty, d: u32) {
        let leaf = d >= 3 || self.chance(25);
        if leaf {
            return self.leaf(t);
        }
        if self.chance(6) {
            return self.generic(t, d);
        }
        if self.in_async && self.chance(12) {
            return self.awaited(t, d);
        }
        if self.chance(10) && self.changed(t, d) {
            return;
        }
        match t {
            Ty::I64 => self.int_expr(d),
            Ty::F64 => self.float_expr(d),
            Ty::Bool => self.bool_expr(d),
        }
    }

    fn place(&mut self, t: Ty) -> Option<String> {
        let mine = |v: &&Var| v.mutable && v.ty == t;
        let vars: Vec<String> = self
            .vars
            .iter()
            .filter(mine)
            .map(|v| v.name.clone())
            .collect();
        if t == Ty::I64 && !self.in_kept && !self.arrays.is_empty() && self.chance(30) {
            let k = self.pick(self.arrays.len());
            let at = self.pick(3);
            return Some(format!("{}[{at}]", self.arrays[k]));
        }
        (!vars.is_empty()).then(|| vars[self.pick(vars.len())].clone())
    }

    fn changed(&mut self, t: Ty, d: u32) -> bool {
        let Some(place) = self.place(t) else {
            return false;
        };
        let there = if self.chance(20) { "!" } else { "" };
        let op = match (t, self.pick(8)) {
            (Ty::Bool, _) | (_, 0..=2) => "=",
            (_, 3) => "+=",
            (_, 4) => "-=",
            (_, 5) => "*=",
            (_, 6) => {
                let step = if self.chance(50) { "++" } else { "--" };
                let _ = write!(self.out, "{step}{place}{there}");
                return true;
            }
            _ => {
                let step = if self.chance(50) { "++" } else { "--" };
                let _ = write!(self.out, "{place}{there}{step}");
                return true;
            }
        };
        let there = if op == "=" { "" } else { there };
        let _ = write!(self.out, "({place}{there} {op} ");
        if self.chance(20)
            && let Some(next) = self.place(t)
        {
            let _ = write!(self.out, "{next} = ");
        }
        match op {
            "=" => self.expr(t, d + 1),
            _ => self.expr_at_once(t, d + 1),
        }
        self.w(")");
        true
    }

    fn expr_at_once(&mut self, t: Ty, d: u32) {
        let asy = std::mem::replace(&mut self.in_async, false);
        self.expr(t, d);
        self.in_async = asy;
    }

    fn awaited(&mut self, t: Ty, d: u32) {
        let load = match self.chance(15) {
            true => "askLater",
            false => "loadNum",
        };
        let (before, after) = match t {
            Ty::I64 => ("(await ", ")"),
            Ty::F64 => ("toF64(await ", ")"),
            Ty::Bool => ("((await ", ") % 2 === 0)"),
        };
        let _ = write!(self.out, "{before}{load}(");
        self.expr(Ty::I64, d + 1);
        let _ = write!(self.out, "){after}");
    }

    fn generic(&mut self, t: Ty, d: u32) {
        let name = t.name();
        if self.chance(40) {
            let _ = write!(self.out, "unbox<{name}>({{ v: ");
            self.expr(t, d + 1);
            self.w(" })");
            return;
        }
        if t != Ty::I64 || self.chance(50) {
            let _ = write!(self.out, "pick<{name}>(");
        } else {
            self.w("pick(");
        }
        self.expr(Ty::Bool, d + 1);
        self.w(", ");
        self.expr(t, d + 1);
        self.w(", ");
        self.expr(t, d + 1);
        self.w(")");
    }

    fn leaf(&mut self, t: Ty) {
        if self.chance(60)
            && let Some(v) = self.var_of(t)
        {
            self.w(&v);
            return;
        }
        match t {
            Ty::I64 => {
                let k = if self.chance(80) {
                    self.pick(10)
                } else {
                    self.pick(INTS.len())
                };
                self.w(INTS[k]);
            }
            Ty::F64 => {
                let k = self.pick(FLOATS.len());
                self.w(FLOATS[k]);
            }
            Ty::Bool => {
                let b = if self.chance(50) { "true" } else { "false" };
                self.w(b);
            }
        }
    }

    fn binary(&mut self, t: Ty, op: &str, d: u32) {
        self.w("(");
        self.expr(t, d + 1);
        let _ = write!(self.out, " {op} ");
        self.expr(t, d + 1);
        self.w(")");
    }

    fn equal(&mut self, t: Ty, same: bool, d: u32) {
        let _ = write!(self.out, "(pick<{}>(true, ", t.name());
        self.expr(t, d + 1);
        self.w(", ");
        self.leaf(t);
        self.w(if same { ") === " } else { ") !== " });
        self.expr(t, d + 1);
        self.w(")");
    }

    fn call(&mut self, ret: Ty, d: u32) -> bool {
        let fs: Vec<usize> = (0..self.funcs.len())
            .filter(|&i| self.funcs[i].ret == ret)
            .collect();
        if fs.is_empty() {
            return false;
        }
        let f = fs[self.pick(fs.len())];
        let name = self.funcs[f].name.clone();
        let params = self.funcs[f].params.clone();
        let _ = write!(self.out, "{name}(");
        let (least, rec) = (self.funcs[f].least, self.funcs[f].rec);
        let given = least + self.pick(params.len() - least + 1);
        for (k, p) in params.iter().take(given).enumerate() {
            if k > 0 {
                self.w(", ");
            }
            let start = rec && k == 0;
            self.w(if start { "(" } else { "" });
            self.expr(*p, d + 1);
            self.w(if start { ") % 6" } else { "" });
        }
        if self.funcs[f].rest && given == params.len() {
            self.more_args(given == 0, d);
        }
        self.w(")");
        true
    }

    fn on_bits(&mut self, op: &str, d: u32) {
        self.w("(toI64(");
        self.expr(Ty::I64, d + 1);
        let _ = write!(self.out, ") {op} ");
        if op.len() == 2 && self.pick(4) > 0 {
            let k = self.pick(9);
            let _ = write!(self.out, "{k}");
        } else {
            self.expr(Ty::I64, d + 1);
        }
        self.w(")");
    }

    fn int_expr(&mut self, d: u32) {
        match self.pick(21) {
            0 => self.binary(Ty::I64, "+", d),
            1 => self.binary(Ty::I64, "-", d),
            2 => self.binary(Ty::I64, "*", d),
            3 => self.binary(Ty::I64, "%", d),
            4 => {
                let op = ["&", "|", "^", "<<", ">>"][self.pick(5)];
                self.on_bits(op, d);
            }
            5 => {
                self.w("-(");
                self.expr(Ty::I64, d + 1);
                self.w(")");
            }
            6 => {
                self.w("idiv(");
                self.expr(Ty::I64, d + 1);
                self.w(", ");
                self.expr(Ty::I64, d + 1);
                self.w(")");
            }
            7 => {
                self.w("toI64(");
                self.expr(Ty::F64, d + 1);
                self.w(")");
            }
            8 => {
                if !self.call(Ty::I64, d) {
                    self.leaf(Ty::I64);
                }
            }
            9 if self.readable() > 0 => {
                let a = self.some_array();
                if self.chance(40) {
                    let _ = write!(self.out, "{a}.length");
                } else {
                    let _ = write!(self.out, "({a}[");
                    self.small_index();
                    self.w("] ?? ");
                    self.leaf(Ty::I64);
                    self.w(")");
                }
            }
            10 => {
                let ask = if self.chance(25) {
                    "askNum("
                } else {
                    "getNum("
                };
                self.w(ask);
                self.expr(Ty::I64, d + 1);
                self.w(")");
            }
            11 => self.cond(Ty::I64, d),
            12 => {
                self.template(d);
                self.w(".length");
            }
            13 if self.readable() > 0 => self.array_method(d),
            14 if self.hands => {
                self.w("applyNow(");
                self.kept(&[Ty::I64], d);
                self.w(")");
            }
            16 => {
                self.w("total(rows(");
                self.expr(Ty::I64, d + 1);
                self.w("))");
            }
            17 => {
                self.w("point(");
                self.expr(Ty::I64, d + 1);
                let field = if self.chance(50) { ").x" } else { ").y" };
                self.w(field);
            }
            18 => {
                self.w("(half(");
                self.expr(Ty::I64, d + 1);
                self.w(") ?? ");
                self.leaf(Ty::I64);
                self.w(")");
            }
            15 => {
                self.w("rank(");
                self.size_expr(d + 1);
                self.w(")");
            }
            20 => self.sized_int(d),
            19 => {
                self.w("total(echoRows([{ id: ");
                self.expr(Ty::I64, d + 1);
                self.w(", name: \"가b\", done: ");
                self.expr(Ty::Bool, d + 1);
                self.w(" }]))");
            }
            _ => self.leaf(Ty::I64),
        }
    }

    fn float_expr(&mut self, d: u32) {
        match self.pick(13) {
            10..=12 => self.mixed_expr(d),
            0 => self.binary(Ty::F64, "+", d),
            1 => self.binary(Ty::F64, "-", d),
            2 => self.binary(Ty::F64, "*", d),
            3 => self.binary(Ty::F64, "/", d),
            4 => {
                self.w("-(");
                self.expr(Ty::F64, d + 1);
                self.w(")");
            }
            5 => {
                self.w("toF64(");
                self.expr(Ty::I64, d + 1);
                self.w(")");
            }
            6 => {
                if !self.call(Ty::F64, d) {
                    self.leaf(Ty::F64);
                }
            }
            7 => self.cond(Ty::F64, d),
            8 => {
                self.w("toF64(");
                self.single(d + 1);
                self.w(")");
            }
            _ => self.leaf(Ty::F64),
        }
    }

    fn single(&mut self, d: u32) {
        if d >= 4 || self.chance(30) {
            match self.pick(4) {
                0 => {
                    let k = self.pick(SINGLES.len());
                    let _ = write!(self.out, "unbox<f32>({{ v: {} }})", SINGLES[k]);
                }
                1 => {
                    self.w("toF32(");
                    self.expr(Ty::I64, d + 1);
                    self.w(")");
                }
                _ => {
                    self.w("toF32(");
                    self.expr(Ty::F64, d + 1);
                    self.w(")");
                }
            }
            return;
        }
        match self.pick(7) {
            k @ 0..=3 => {
                self.w("(");
                self.single(d + 1);
                let _ = write!(self.out, " {} ", ["+", "-", "*", "/"][k]);
                self.single(d + 1);
                self.w(")");
            }
            4 => {
                let m = ["sqrt", "floor", "abs", "round", "trunc"][self.pick(5)];
                let _ = write!(self.out, "Math.{m}(");
                self.single(d + 1);
                self.w(")");
            }
            5 => {
                self.w("-(");
                self.single(d + 1);
                self.w(")");
            }
            _ => {
                self.w("(");
                self.single(d + 1);
                let k = self.pick(SINGLES.len());
                let _ = write!(self.out, " * {})", SINGLES[k]);
            }
        }
    }

    fn sized_int(&mut self, d: u32) {
        let t = self.pick(WIDE_INTS.len());
        self.w("toI64(");
        self.sized(t, d + 1);
        self.w(")");
    }

    fn sized(&mut self, t: usize, d: u32) {
        let (name, bits, lo, hi) = WIDE_INTS[t];
        if d >= 4 || self.chance(30) {
            match self.pick(4) {
                0 => {
                    let lit = [lo, hi, "0", "1", "7", "100"][self.pick(6)];
                    let _ = write!(self.out, "unbox<{name}>({{ v: {lit} }})");
                }
                1 => {
                    let _ = write!(self.out, "to{}(", name.to_uppercase());
                    self.expr(Ty::F64, d + 1);
                    self.w(")");
                }
                _ => {
                    let _ = write!(self.out, "to{}(", name.to_uppercase());
                    self.expr(Ty::I64, d + 1);
                    self.w(")");
                }
            }
            return;
        }
        match self.pick(9) {
            k @ 0..=5 => {
                self.w("(");
                self.sized(t, d + 1);
                let _ = write!(self.out, " {} ", ["+", "-", "*", "&", "|", "^"][k]);
                self.sized(t, d + 1);
                self.w(")");
            }
            6 => {
                self.w("(");
                self.sized(t, d + 1);
                let op = if self.chance(50) { "<<" } else { ">>" };
                let k = self.pick(bits as usize + 2);
                let _ = write!(self.out, " {op} {k})");
            }
            7 => {
                if self.chance(50) {
                    self.w("idiv(");
                    self.sized(t, d + 1);
                    self.w(", ");
                    self.sized(t, d + 1);
                    self.w(")");
                } else {
                    self.w("(");
                    self.sized(t, d + 1);
                    self.w(" % ");
                    self.sized(t, d + 1);
                    self.w(")");
                }
            }
            _ => {
                let op = if lo.starts_with('-') && self.chance(50) {
                    "-"
                } else {
                    "~"
                };
                let _ = write!(self.out, "{op}(");
                self.sized(t, d + 1);
                self.w(")");
            }
        }
    }

    fn bool_expr(&mut self, d: u32) {
        match self.pick(10) {
            0 | 1 => {
                let t = if self.chance(70) { Ty::I64 } else { Ty::F64 };
                match self.pick(6) {
                    k @ 0..4 => self.binary(t, ["<", "<=", ">", ">="][k], d),
                    k => self.equal(t, k == 4, d),
                }
            }
            2 => self.binary(Ty::Bool, "&&", d),
            3 => self.binary(Ty::Bool, "||", d),
            4 => {
                self.w("!(");
                self.expr(Ty::Bool, d + 1);
                self.w(")");
            }
            5 => {
                if !self.call(Ty::Bool, d) {
                    self.leaf(Ty::Bool);
                }
            }
            6 => self.equal(Ty::Bool, true, d),
            7 => {
                self.w("(pick<string>(true, ");
                self.template(d);
                self.w(", \"\")");
                let op = if self.chance(50) { " === " } else { " !== " };
                self.w(op);
                self.template(d);
                self.w(")");
            }
            8 if self.readable() > 0 => {
                let a = self.some_array();
                let m = ["some", "every"][self.pick(2)];
                let _ = write!(self.out, "{a}.{m}(");
                self.lambda(&[Ty::I64], Ty::Bool, d);
                self.w(")");
            }
            9 => {
                self.w("(sizeOf(");
                self.expr(Ty::I64, d + 1);
                let op = if self.chance(50) { ") === " } else { ") !== " };
                self.w(op);
                if self.chance(70) {
                    let lit = ["\"s\"", "\"m\"", "\"l\""][self.pick(3)];
                    self.w(lit);
                } else {
                    self.size_expr(d + 1);
                }
                self.w(")");
            }
            _ => self.leaf(Ty::Bool),
        }
    }

    fn readable(&self) -> usize {
        self.arrays.len() + self.const_arrays.len()
    }

    fn some_array(&mut self) -> String {
        let k = self.pick(self.readable());
        match self.arrays.get(k) {
            Some(a) => a.clone(),
            None => self.const_arrays[k - self.arrays.len()].clone(),
        }
    }

    fn kept(&mut self, params: &[Ty], d: u32) {
        let saved = self.vars.clone();
        let funcs = self.funcs.clone();
        self.funcs.retain(|f| !f.local);
        self.vars.retain(|v| !v.mutable && !v.name.starts_with('i'));
        let within = std::mem::replace(&mut self.in_kept, true);
        self.lambda(params, Ty::I64, d);
        self.in_kept = within;
        self.vars = saved;
        self.funcs = funcs;
    }

    fn lambda(&mut self, params: &[Ty], ret: Ty, d: u32) {
        let mark = self.vars.len();
        self.w("(");
        for (k, t) in params.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            let name = self.name("x");
            self.w(&name);
            self.vars.push(Var {
                name,
                ty: *t,
                mutable: false,
            });
        }
        self.w(") => ");
        self.expr_at_once(ret, d + 1);
        self.vars.truncate(mark);
    }

    fn array_method(&mut self, d: u32) {
        if self.chance(35) {
            return self.list_read(d);
        }
        let a = self.some_array();
        match self.pick(5) {
            0 => {
                let _ = write!(self.out, "{a}.filter(");
                self.lambda(&[Ty::I64], Ty::Bool, d);
                self.w(").length");
            }
            1 => {
                let _ = write!(self.out, "{a}.findIndex(");
                self.lambda(&[Ty::I64, Ty::I64], Ty::Bool, d);
                self.w(")");
            }
            2 => {
                let _ = write!(self.out, "({a}.find(");
                self.lambda(&[Ty::I64], Ty::Bool, d);
                self.w(") ?? ");
                self.leaf(Ty::I64);
                self.w(")");
            }
            _ => {
                let _ = write!(self.out, "{a}");
                if self.chance(50) {
                    self.w(".map(");
                    self.lambda(&[Ty::I64, Ty::I64], Ty::I64, d);
                    self.w(")");
                }
                if self.chance(25) {
                    self.w(".concat([1]).reduce(");
                    self.lambda(&[Ty::I64, Ty::I64], Ty::I64, d);
                    self.w(")");
                    return;
                }
                self.w(".reduce(");
                self.lambda(&[Ty::I64, Ty::I64], Ty::I64, d);
                self.w(", ");
                self.leaf(Ty::I64);
                self.w(")");
            }
        }
    }

    fn template(&mut self, d: u32) {
        self.w("`");
        let parts = 1 + self.pick(3);
        for _ in 0..parts {
            if self.chance(50) {
                let text = ["", "a", "-", " = ", "é", "😀"][self.pick(6)];
                self.w(text);
            }
            self.w("${");
            if self.chance(15) {
                self.w("sizeOf(");
                self.expr(Ty::I64, d + 1);
                self.w(")");
            } else if self.chance(10) {
                self.single(d + 1);
            } else if self.chance(10) {
                let t = self.pick(WIDE_INTS.len());
                self.sized(t, d + 1);
            } else {
                let t = self.ty();
                self.expr(t, d + 1);
            }
            self.w("}");
        }
        self.w("`");
    }

    fn size_expr(&mut self, d: u32) {
        match self.pick(if d > 4 { 2 } else { 4 }) {
            0 => {
                let lit = ["\"s\"", "\"m\"", "\"l\""][self.pick(3)];
                self.w(lit);
            }
            1 => {
                self.w("sizeOf(");
                self.expr(Ty::I64, d + 1);
                self.w(")");
            }
            2 => {
                self.w("grow(");
                self.size_expr(d + 1);
                self.w(")");
            }
            _ => {
                self.w("(");
                self.expr(Ty::Bool, d + 1);
                self.w(" ? ");
                self.size_expr(d + 1);
                self.w(" : ");
                self.size_expr(d + 1);
                self.w(")");
            }
        }
    }

    fn cond(&mut self, t: Ty, d: u32) {
        self.w("(");
        self.expr(Ty::Bool, d + 1);
        self.w(" ? ");
        self.expr(t, d + 1);
        self.w(" : ");
        self.unless_refused(t, d + 1);
        self.w(")");
    }

    fn unless_refused(&mut self, t: Ty, d: u32) {
        if !self.chance(8) {
            return self.expr(t, d);
        }
        let refuse = match self.in_async {
            true => "await refuseLater(",
            false => "refuseNum(",
        };
        self.w(refuse);
        self.expr(Ty::I64, d);
        self.w(")");
    }
}
