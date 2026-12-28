use std::fmt::Write as _;

#[derive(Clone, Default)]
struct Scope {
    nums: Vec<String>,
    lets: Vec<String>,
    lists: Vec<String>,
    fns: Vec<String>,
    waits: Vec<String>,
    held: Vec<String>,
    many: Vec<String>,
    asy: bool,
    depth: usize,
    loops: usize,
}

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    names: usize,
    makers: usize,
}

const HEAD: &str = "declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;
type F = (x: i64) => i64;
type Many = (...all: i64[]) => i64;
type Row = { f: F; read: () => i64; n: i64 };

class Keep {
  sum: i64 = 0;
  readonly own: F;

  constructor(readonly by: i64, f: F) {
    this.own = f;
  }

  adder(): F {
    let calls = 0;
    return (x) => {
      calls += 1;
      this.sum = (this.sum + this.own(x) * this.by) % 1000;
      return this.sum + calls;
    };
  }
}

function row(f: F): Row {
  let last = 0;
  return { f: (x) => (last = f(x)), read: () => last, n: 1 };
}

function cached(f: F): F {
  const seen = new Map<i64, i64>();
  return (x) => {
    const had = seen.get(x);
    if (had !== null) return had;
    const value = f(x);
    seen.set(x, value);
    return value;
  };
}

function both(f: F, g: F): F {
  let turn = true;
  return (x) => {
    turn = !turn;
    return turn ? f(x) : g(x);
  };
}

";

pub fn generate_keepers(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: HEAD.to_owned(),
        names: 0,
        makers: 0,
    };
    for k in 0..=g.pick(3) {
        let _ = writeln!(g.out, "function make{k}(a: i64): F {{");
        g.body(&params(&["a"]), 4, 1);
        g.makers = k + 1;
    }
    for k in 0..=g.pick(2) {
        let _ = writeln!(g.out, "export function run{k}(a: i64, b: i64): string {{");
        g.user(false);
    }
    g.out
        .push_str("export async function waits(a: i64, b: i64): Promise<string> {\n");
    g.user(true);
    g.out
}

fn params(names: &[&str]) -> Scope {
    let all: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    Scope {
        nums: all.clone(),
        lets: all,
        ..Scope::default()
    }
}

impl Scope {
    fn inside(&self, asy: bool) -> Scope {
        Scope {
            held: vec![],
            asy,
            depth: self.depth + 1,
            loops: 0,
            waits: if asy { self.waits.clone() } else { vec![] },
            ..self.clone()
        }
    }
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn one_of(&mut self, all: &[String]) -> Option<String> {
        let i = self.pick(all.len());
        all.get(i).cloned()
    }

    fn name(&mut self, start: &str) -> String {
        self.names += 1;
        format!("{start}{}", self.names)
    }

    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn number(&mut self, s: &Scope, depth: usize) -> String {
        if depth == 0 || self.pick(3) == 0 {
            return match self.pick(6) {
                0 => self.pick(30).to_string(),
                1 if !s.lists.is_empty() => {
                    let xs = self.one_of(&s.lists).unwrap_or_default();
                    format!("{xs}.length")
                }
                _ => self.one_of(&s.nums).unwrap_or_else(|| "2".to_owned()),
            };
        }
        let a = self.number(s, depth - 1);
        let b = self.number(s, depth - 1);
        match self.pick(5) {
            0 => format!("(({a}) % 100 * (({b}) % 100))"),
            1 => format!("(({a}) % 1000 - ({b}) % 1000)"),
            2 => format!("(({a}) < ({b}) ? ({a}) : ({b}))"),
            _ => format!("(({a}) % 1000 + ({b}) % 1000)"),
        }
    }

    fn change(&mut self, s: &Scope) {
        let Some(v) = self.one_of(&s.lets) else {
            return;
        };
        let by = self.number(s, 1);
        let text = match self.pick(4) {
            0 => format!("{v}++;"),
            1 => format!("{v} += ({by}) % 50;"),
            2 => format!("{v} -= ({by}) % 50;"),
            _ => format!("{v} = ({by}) % 1000;"),
        };
        self.line(&text);
    }

    fn arrow(&mut self, s: &Scope) {
        let x = self.name("x");
        let mut own = s.inside(false);
        own.nums.push(x.clone());
        if self.pick(3) == 0 {
            let value = self.number(&own, 1);
            let _ = write!(self.out, "({x}) => {value}");
            return;
        }
        if self.pick(2) == 0 {
            own.lets.push(x.clone());
        }
        let _ = writeln!(self.out, "({x}) => {{");
        let n = 1 + self.pick(3);
        self.steps(&mut own, n);
        let value = self.number(&own, 1);
        let _ = write!(self.out, "return {value};\n}}");
    }

    fn function(&mut self, s: &Scope) {
        let known = self.one_of(&s.fns);
        match (self.pick(9), known) {
            (0 | 1, Some(f)) => self.out.push_str(&f),
            (2, Some(f)) => {
                let _ = write!(self.out, "cached({f})");
            }
            (3, Some(f)) => {
                let _ = write!(self.out, "both({f}, ");
                self.function(s);
                self.out.push(')');
            }
            (4, Some(f)) => {
                let by = self.pick(5);
                let _ = write!(self.out, "new Keep({by}, {f}).adder()");
            }
            (5, _) if self.makers > 0 => {
                let k = self.pick(self.makers);
                let by = self.number(s, 0);
                let _ = write!(self.out, "make{k}({by})");
            }
            _ => self.arrow(s),
        }
    }

    fn call(&mut self, s: &Scope) -> Option<String> {
        let f = self.one_of(&s.fns)?;
        let with = self.number(s, 1);
        Some(format!("{f}(({with}) % 20)"))
    }

    fn steps(&mut self, s: &mut Scope, n: usize) {
        for _ in 0..n {
            self.step(s);
        }
    }

    fn step(&mut self, s: &mut Scope) {
        let deep = s.depth > 2;
        match self.pick(17) {
            0 | 1 => {
                let v = self.name("v");
                let from = self.number(s, 1);
                self.line(&format!("let {v} = ({from}) % 1000;"));
                s.nums.push(v.clone());
                s.lets.push(v);
            }
            2 if s.lists.len() < 3 => {
                let xs = self.name("xs");
                let first = self.number(s, 0);
                self.line(&format!("const {xs}: i64[] = [{first}];"));
                s.lists.push(xs);
            }
            3 if !s.lists.is_empty() => {
                let xs = self.one_of(&s.lists).unwrap_or_default();
                let x = self.number(s, 1);
                self.line(&format!("if ({xs}.length < 40) {xs}.push({x});"));
            }
            4 | 5 if !deep => {
                let f = self.name("f");
                let _ = write!(self.out, "const {f}: F = ");
                self.function(s);
                self.line(";");
                s.fns.push(f);
            }
            6 if !deep => self.declared(s),
            7 | 8 if s.loops == 0 => {
                let Some(call) = self.call(s) else {
                    return self.change(s);
                };
                let v = self.one_of(&s.lets).unwrap_or_default();
                self.line(&format!("{v} = {call} % 1000;"));
            }
            9 if s.depth < 2 && s.loops == 0 => self.round(s),
            10 if !deep => {
                let test = self.number(s, 1);
                self.line(&format!("if (({test}) % 2 === 0) {{"));
                let mut own = s.clone();
                let n = 1 + self.pick(2);
                self.steps(&mut own, n);
                self.line("}");
            }
            11 if s.asy => self.wait(s),
            13 if !deep => self.circle(s),
            14 if !deep => self.before(s),
            15 if !deep => self.any_count(s),
            16 if s.loops == 0 && !s.many.is_empty() => self.call_many(s),
            _ => self.change(s),
        }
    }

    fn declared(&mut self, s: &mut Scope) {
        let (f, x) = (self.name("f"), self.name("x"));
        self.line(&format!("function {f}({x}: i64): i64 {{"));
        let mut own = s.inside(false);
        own.nums.push(x.clone());
        own.lets.push(x);
        let n = 1 + self.pick(3);
        self.steps(&mut own, n);
        let value = self.number(&own, 1);
        self.line(&format!("return {value};\n}}"));
        s.fns.push(f);
    }

    fn circle(&mut self, s: &mut Scope) {
        let n = 2 + self.pick(2);
        let fs: Vec<String> = (0..n).map(|_| self.name("f")).collect();
        for (i, f) in fs.iter().enumerate() {
            let x = self.name("x");
            let hoisted = self.pick(2) == 0;
            self.line(&if hoisted {
                format!("function {f}({x}: i64): i64 {{")
            } else {
                format!("const {f} = ({x}: i64): i64 => {{")
            });
            let mut own = s.inside(false);
            own.nums.push(x.clone());
            let steps = self.pick(3);
            self.steps(&mut own, steps);
            let (end, more) = (self.number(&own, 1), self.number(&own, 1));
            let next = &fs[(i + 1) % n];
            self.line(&format!(
                "if ({x} <= 0) return {end};\nreturn ({next}({x} - 1) + ({more})) % 1000;"
            ));
            self.line(if hoisted { "}" } else { "};" });
        }
        s.fns.extend(fs);
    }

    fn before(&mut self, s: &mut Scope) {
        let (f, x, v) = (self.name("f"), self.name("x"), self.name("v"));
        let word = ["let", "const"][self.pick(2)];
        self.line(&format!("const {f} = ({x}: i64) => ({v} + {x}) % 1000;"));
        let from = self.number(s, 1);
        self.line(&format!("{word} {v} = ({from}) % 1000;"));
        s.nums.push(v.clone());
        if word == "let" {
            s.lets.push(v);
        }
        s.fns.push(f);
    }

    fn any_count(&mut self, s: &mut Scope) {
        let (f, first, rest) = (self.name("m"), self.name("x"), self.name("r"));
        let from = self.pick(9);
        let mut own = s.inside(false);
        let head = match self.pick(5) {
            0 => format!("const {f}: Many = (...{rest}) => {{"),
            1 => format!("const {f}: Many = ({first} = {from}, ...{rest}) => {{"),
            2 => format!("const {f}: Many = ({first} = {from}) => {{"),
            3 => format!("const {f} = ({first} = {from}, ...{rest}: i64[]) => {{"),
            _ => format!("function {f}({first}: i64 = {from}, ...{rest}: i64[]): i64 {{"),
        };
        if head.contains(&first) {
            own.nums.push(first.clone());
            own.lets.push(first);
        }
        if head.contains(&rest) {
            own.lists.push(rest);
        }
        self.line(&head);
        let n = self.pick(3);
        self.steps(&mut own, n);
        let value = self.number(&own, 1);
        self.line(&format!("return {value};"));
        self.line(if head.starts_with("function") {
            "}"
        } else {
            "};"
        });
        if self.pick(3) == 0 {
            let g = self.name("m");
            self.line(&format!("const {g}: Many = {f};"));
            s.many.push(g);
        }
        s.many.push(f.clone());
        s.fns.push(f);
    }

    fn call_many(&mut self, s: &Scope) {
        let f = self.one_of(&s.many).unwrap_or_default();
        let given: Vec<String> = (0..self.pick(4)).map(|_| self.number(s, 1)).collect();
        let v = self.one_of(&s.lets).unwrap_or_default();
        let test = self.number(s, 0);
        let list = self.one_of(&s.lists).filter(|_| !given.is_empty());
        let list = list.map(|xs| format!("...{xs}"));
        let given = given.into_iter().chain(list).collect::<Vec<_>>().join(", ");
        self.line(&format!("{v} = ({f}({given}) + ({test}) % 2) % 1000;"));
    }

    fn round(&mut self, s: &Scope) {
        let i = self.name("i");
        let to = 1 + self.pick(4);
        self.line(&format!("for (let {i} = 0; {i} < {to}; {i}++) {{"));
        let mut own = s.clone();
        own.loops += 1;
        own.nums.push(i.clone());
        let n = 1 + self.pick(3);
        self.steps(&mut own, n);
        if let Some(fs) = self.one_of(&s.held) {
            own.nums.push(i.clone());
            let _ = write!(self.out, "if ({fs}.length < 12) {fs}.push(");
            self.function(&own);
            self.line(");");
            if self.pick(4) == 0 {
                self.line(&format!("if ({i} === 1) continue;"));
            }
            let x = self.name("x");
            self.line(&format!(
                "{fs}.push(({x}) => {{ {i} += {x} % 3; return {i}; }});"
            ));
        }
        self.line("}");
    }

    fn wait(&mut self, s: &mut Scope) {
        let with = self.number(s, 0);
        let v = self.one_of(&s.lets).unwrap_or_default();
        if s.waits.is_empty() || self.pick(3) == 0 {
            self.line(&format!("{v} = (await loadNum(({with}) % 50)) % 1000;"));
            if s.depth > 1 {
                return;
            }
            let (g, x) = (self.name("g"), self.name("x"));
            self.line(&format!("const {g} = async ({x}: i64): Promise<i64> => {{"));
            let mut own = s.inside(true);
            own.nums.push(x);
            let n = 1 + self.pick(3);
            self.steps(&mut own, n);
            let value = self.number(&own, 1);
            self.line(&format!("return {value};\n}};"));
            s.waits.push(g);
            return;
        }
        let g = self.one_of(&s.waits).unwrap_or_default();
        self.line(&format!("{v} = (await {g}(({with}) % 20)) % 1000;"));
    }

    fn body(&mut self, s: &Scope, most: usize, depth: usize) {
        let mut own = s.clone();
        let n = 1 + self.pick(most);
        self.steps(&mut own, n);
        own.depth = depth;
        self.out.push_str("return ");
        self.function(&own);
        self.line(";\n}\n");
    }

    fn user(&mut self, asy: bool) {
        let mut s = Scope {
            asy,
            ..params(&["a", "b"])
        };
        self.line("const said: string[] = [];\nconst fs: F[] = [];");
        self.line("a = a % 1000;\nb = b % 1000;");
        s.held.push("fs".to_owned());
        let n = 3 + self.pick(5);
        self.steps(&mut s, n);
        for _ in 0..=self.pick(3) {
            self.out.push_str("fs.push(");
            self.function(&s);
            self.line(");");
        }
        self.out.push_str("const all = fs.map(row);\n");
        self.line("for (let k = 0; k < 2; k++) {");
        self.line("for (const r of all) said.push(`${r.f(k + 3)} ${r.read()}`);");
        if asy {
            self.line("said.push(`${await loadNum(k)}`);");
        }
        let mut own = s.clone();
        own.loops = 1;
        self.steps(&mut own, 2);
        self.line("}");
        let shown = s.nums.iter().map(|n| format!("${{{n}}}"));
        let shown = shown.collect::<Vec<_>>().join(" ");
        self.line("const got = all[0]?.read() ?? 0;\nlater(() => got + 1);");
        self.line(&format!("return `${{said.join()}} {shown}`;\n}}\n"));
    }
}
