use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gives {
    Num,
    Text,
    Row,
    Maybe,
    Pair,
}

const GIVES: [Gives; 5] = [
    Gives::Num,
    Gives::Text,
    Gives::Row,
    Gives::Maybe,
    Gives::Pair,
];

struct Steps {
    name: String,
    gives: Gives,
}

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    made: Vec<Steps>,
    names: usize,
    gives: Gives,
    nums: Vec<String>,
    lets: Vec<String>,
    labels: Vec<String>,
}

const HEAD: &str = "declare function loadNum(k: i64): Promise<i64>;
type Row = { name: string; n: i64 };

class Tree {
  kids: Tree[] = [];
  readonly n: i64;

  constructor(n: i64) {
    this.n = n;
  }

  grow(by: i64): Tree {
    if (by > 0) {
      this.kids.push(new Tree(this.n + by).grow(by - 1), new Tree(this.n - by).grow(by - 2));
    }
    return this;
  }

  *walk(): Generator<i64> {
    yield this.n;
    for (const k of this.kids) {
      yield* k.walk();
    }
  }
}

";

pub fn generate_steps(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: HEAD.to_owned(),
        made: vec![],
        names: 0,
        gives: Gives::Num,
        nums: vec![],
        lets: vec![],
        labels: vec![],
    };
    for k in 0..=g.pick(4) + 1 {
        g.steps(k);
    }
    for k in 0..=g.pick(3) {
        g.user(k);
    }
    g.waits();
    g.out
}

impl Gives {
    fn ty(self) -> &'static str {
        match self {
            Gives::Num => "i64",
            Gives::Text => "string",
            Gives::Row => "Row",
            Gives::Maybe => "i64 | null",
            Gives::Pair => "[i64, string]",
        }
    }

    fn shown(self, x: &str) -> String {
        match self {
            Gives::Num | Gives::Text => format!("`${{{x}}}`"),
            Gives::Row => format!("`${{{x}.name}}:${{{x}.n}}`"),
            Gives::Maybe => format!("`${{{x} ?? \"none\"}}`"),
            Gives::Pair => format!("`${{{x}[0]}}/${{{x}[1]}}`"),
        }
    }

    fn number(self, x: &str) -> String {
        match self {
            Gives::Num => x.to_owned(),
            Gives::Text => format!("{x}.length"),
            Gives::Row => format!("{x}.n"),
            Gives::Maybe => format!("({x} ?? 5)"),
            Gives::Pair => format!("{x}[0]"),
        }
    }
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn name(&mut self, start: &str) -> String {
        self.names += 1;
        format!("{start}{}", self.names)
    }

    fn line(&mut self, depth: usize, text: &str) {
        let _ = writeln!(self.out, "{:width$}{text}", "", width = depth * 2);
    }

    fn num(&mut self) -> String {
        let all = self.nums.len();
        let at = |g: &mut Self| {
            let i = g.pick(all);
            g.nums[i].clone()
        };
        match self.pick(6) {
            0 => self.pick(20).to_string(),
            1 => format!("({} + {}) % 1000", at(self), at(self)),
            2 => format!("({} * {}) % 97", at(self), self.pick(9)),
            3 => format!("({} + n > {} ? {} : 3)", at(self), at(self), at(self)),
            _ => at(self),
        }
    }

    fn test(&mut self) -> String {
        let (a, b) = (self.num(), self.num());
        match self.pick(3) {
            0 => format!("{a} + n < {b}"),
            1 => format!("({a} + n) % 3 === 0"),
            _ => format!("{a} + n !== {b}"),
        }
    }

    fn value(&mut self) -> String {
        let n = self.num();
        let gives = self.gives;
        match gives {
            Gives::Num => n,
            Gives::Text => format!("`<${{{n}}}>`"),
            Gives::Row => format!("{{ name: `r${{{n}}}`, n: {} }}", self.num()),
            Gives::Maybe if self.pick(3) == 0 => "null".to_owned(),
            Gives::Maybe => n,
            Gives::Pair => format!("[{n}, `${{{}}}`]", self.num()),
        }
    }

    fn call(&mut self, i: usize) -> String {
        let n = self.num();
        format!("{}(({n}) % 7, said)", self.made[i].name)
    }

    fn steps(&mut self, k: usize) {
        self.gives = GIVES[self.pick(GIVES.len())];
        self.nums = vec!["n".to_owned()];
        self.lets.clear();
        let ret = match self.pick(3) {
            0 if self.gives == Gives::Num => String::new(),
            _ => format!(": Generator<{}>", self.gives.ty()),
        };
        let name = format!("g{k}");
        let _ = writeln!(self.out, "function* {name}(n: i64, said: string[]){ret} {{");
        if ret.is_empty() {
            self.line(1, "yield n;");
        }
        let first = self.name("v");
        let start = self.num();
        self.line(1, &format!("let {first} = {start};"));
        self.nums.push(first.clone());
        self.lets.push(first);
        self.block(1);
        self.out.push_str("}\n\n");
        self.made.push(Steps {
            name,
            gives: self.gives,
        });
    }

    fn block(&mut self, depth: usize) {
        let (nums, lets) = (self.nums.len(), self.lets.len());
        for _ in 0..=self.pick(4) {
            self.stmt(depth);
        }
        self.nums.truncate(nums);
        self.lets.truncate(lets);
    }

    fn stmt(&mut self, depth: usize) {
        let ways = if depth > 4 { 5 } else { 13 };
        match self.pick(ways) {
            0..=2 => {
                let x = self.value();
                self.line(depth, &format!("yield {x};"));
            }
            3 => self.change(depth),
            4 => {
                let x = self.num();
                self.line(depth, &format!("said.push(`s${{{x}}}`);"));
            }
            5 => {
                let (name, x) = (self.name("c"), self.num());
                self.line(depth, &format!("const {name} = {x};"));
                self.nums.push(name);
            }
            6 => {
                let test = self.test();
                self.line(depth, &format!("if ({test}) {{"));
                self.block(depth + 1);
                if self.pick(2) == 0 {
                    self.line(depth, "} else {");
                    self.block(depth + 1);
                }
                self.line(depth, "}");
            }
            7 => self.turns(depth),
            8 => self.tried(depth),
            9 => self.all_of(depth),
            10 => self.over(depth),
            11 => self.leave(depth),
            _ => self.picked(depth),
        }
    }

    fn change(&mut self, depth: usize) {
        let i = self.pick(self.lets.len());
        let (to, x) = (self.lets[i].clone(), self.num());
        self.line(depth, &format!("{to} = ({x} + 1) % 500;"));
    }

    fn label(&mut self) -> String {
        let name = self.name("at");
        self.labels.push(name.clone());
        name
    }

    fn turns(&mut self, depth: usize) {
        let i = self.name("i");
        let to = self.pick(4) + 1;
        let label = self.label();
        self.line(
            depth,
            &format!("{label}: for (let {i} = 0; {i} < {to}; {i}++) {{"),
        );
        self.nums.push(i);
        let test = self.test();
        self.line(depth + 1, &format!("if ({test}) {{ continue {label}; }}"));
        self.block(depth + 1);
        self.nums.pop();
        self.labels.pop();
        self.line(depth, "}");
    }

    fn tried(&mut self, depth: usize) {
        self.line(depth, "try {");
        self.block(depth + 1);
        if self.pick(2) == 0 {
            let test = self.test();
            self.line(
                depth + 1,
                &format!("if ({test}) {{ throw new Error(\"e{depth}\"); }}"),
            );
        }
        let ways = self.pick(3);
        if ways != 0 {
            self.line(depth, "} catch (e) {");
            self.line(
                depth + 1,
                "said.push(e instanceof Error ? e.message : \"?\");",
            );
            self.block(depth + 1);
        }
        if ways != 1 {
            let labels = std::mem::take(&mut self.labels);
            self.line(depth, "} finally {");
            self.line(depth + 1, "said.push(\"f\");");
            self.change(depth + 1);
            self.labels = labels;
        }
        self.line(depth, "}");
    }

    fn all_of(&mut self, depth: usize) {
        let gives = self.gives;
        let same: Vec<usize> = (0..self.made.len())
            .filter(|i| self.made[*i].gives == gives)
            .collect();
        if same.is_empty() {
            let (a, b) = (self.value(), self.value());
            let ty = gives.ty();
            let name = self.name("xs");
            self.line(depth, &format!("const {name}: ({ty})[] = [{a}, {b}];"));
            return self.line(depth, &format!("yield* {name};"));
        }
        let i = same[self.pick(same.len())];
        let call = self.call(i);
        self.line(depth, &format!("yield* {call};"));
    }

    fn over(&mut self, depth: usize) {
        let x = self.name("x");
        let label = self.label();
        if self.made.is_empty() || self.pick(4) == 0 {
            let n = self.num();
            let head = format!("{label}: for (const {x} of new Tree({n}).grow(2).walk()) {{");
            self.line(depth, &head);
            self.nums.push(x);
        } else {
            let i = self.pick(self.made.len());
            let gives = self.made[i].gives;
            let call = self.call(i);
            self.line(depth, &format!("{label}: for (const {x} of {call}) {{"));
            let n = self.name("c");
            let number = gives.number(&x);
            self.line(depth + 1, &format!("const {n} = {number};"));
            self.nums.push(n);
        }
        let test = self.test();
        let way = if self.pick(2) == 0 {
            "break"
        } else {
            "continue"
        };
        self.line(depth + 1, &format!("if ({test}) {{ {way} {label}; }}"));
        self.block(depth + 1);
        self.nums.pop();
        self.labels.pop();
        self.line(depth, "}");
    }

    fn leave(&mut self, depth: usize) {
        let test = self.test();
        let label = self.pick(self.labels.len());
        let label = self.labels.get(label).cloned();
        let way = match (self.pick(4), label) {
            (0, _) | (2.., None) => "return;".to_owned(),
            (1, _) => format!("throw new Error(\"t{depth}\");"),
            (2, Some(label)) => format!("break {label};"),
            (_, Some(label)) => format!("continue {label};"),
        };
        self.line(depth, &format!("if ({test}) {{ {way} }}"));
    }

    fn picked(&mut self, depth: usize) {
        let n = self.num();
        self.line(depth, &format!("switch (({n}) % 3) {{"));
        for case in ["case 0", "case 1", "default"] {
            self.line(depth, &format!("  {case}: {{"));
            self.block(depth + 2);
            self.line(depth, "    break;");
            self.line(depth, "  }");
        }
        self.line(depth, "}");
    }

    fn user(&mut self, k: usize) {
        let _ = writeln!(
            self.out,
            "export function run{k}(n: i64, m: i64): string {{"
        );
        self.line(1, "const said: string[] = [];");
        self.line(1, "const start = (n % 10 + 10) % 10;");
        self.line(1, "try {");
        let i = self.pick(self.made.len());
        let (name, gives) = (self.made[i].name.clone(), self.made[i].gives);
        self.line(2, &format!("const it = {name}(start, said);"));
        for _ in 0..self.pick(3) {
            let r = self.name("r");
            let shown = gives.shown(&format!("{r}.value"));
            self.line(2, &format!("const {r} = it.next();"));
            self.line(2, &format!("said.push({r}.done ? \"over\" : {shown});"));
        }
        let shown = gives.shown("x");
        match self.pick(5) {
            4 => {
                let (a, b) = (self.name("a"), self.name("b"));
                let (rest, had) = if self.pick(2) == 0 {
                    ("...", format!("{b}.length"))
                } else {
                    ("", format!("{b} == null"))
                };
                self.line(2, &format!("const [{a}, {rest}{b}] = it;"));
                self.line(2, &format!("said.push(`${{{a} == null}} ${{{had}}}`);"));
                self.line(2, "said.push(it.next().done ? \"end\" : \"more\");");
            }
            0 => self.line(
                2,
                &format!("said.push([...it].map((x) => {shown}).join(\"|\"));"),
            ),
            1 => {
                self.line(2, "let left = (m % 5 + 5) % 5;");
                self.line(2, "for (const x of it) {");
                self.line(3, &format!("said.push({shown});"));
                self.line(3, "left -= 1;");
                let way = [
                    "break;",
                    "return said.join(\" \");",
                    "throw new Error(\"out\");",
                ];
                let way = way[self.pick(way.len())];
                self.line(3, &format!("if (left < 0) {{ {way} }}"));
                self.line(2, "}");
                self.line(2, "said.push(it.next().done ? \"end\" : \"more\");");
            }
            2 => self.line(
                2,
                &format!("said.push(Array.from(it, (x) => {shown}).join(\"|\"));"),
            ),
            _ => {
                self.line(2, &format!("const other = {name}(m % 3, said);"));
                self.line(2, "for (const x of it) {");
                self.line(3, &format!("said.push({shown});"));
                self.line(3, "if (other.next().done) { break; }");
                self.line(2, "}");
                self.line(2, "said.push(`${[...other].length}`);");
            }
        }
        self.line(1, "} catch (e) {");
        self.line(
            2,
            "said.push(e instanceof Error ? `!${e.message}` : \"?\");",
        );
        self.line(1, "}");
        self.line(1, "return said.join(\" \");");
        self.out.push_str("}\n\n");
    }

    fn waits(&mut self) {
        let i = self.pick(self.made.len());
        let j = self.pick(self.made.len());
        let (a, b) = (&self.made[i], &self.made[j]);
        let (sa, nb) = (a.gives.shown("x"), b.gives.number("y"));
        let (a, b) = (a.name.clone(), b.name.clone());
        let _ = write!(
            self.out,
            "export async function wait(n: i64): Promise<string> {{
  const said: string[] = [];
  try {{
    for (const x of {a}(n % 6, said)) {{
      let sum = 0;
      for (const y of {b}(2, said)) {{
        sum += (await loadNum({nb})) % 100;
        if (sum > 150) {{
          break;
        }}
      }}
      said.push(`${{{sa}}}=${{sum}}`);
      if (said.length > 40) {{
        break;
      }}
    }}
  }} catch (e) {{
    said.push(e instanceof Error ? `!${{e.message}}` : \"?\");
  }}
  return said.join(\" \");
}}
"
        );
    }
}
