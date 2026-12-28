use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gives {
    Num,
    Text,
    Row,
    Maybe,
    Nothing,
}

const GIVES: [Gives; 6] = [
    Gives::Num,
    Gives::Text,
    Gives::Row,
    Gives::Maybe,
    Gives::Nothing,
    Gives::Num,
];

struct Made {
    name: String,
    gives: Gives,
    cost: usize,
}

struct Call {
    text: String,
    shown: Option<String>,
}

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    made: Vec<Made>,
    names: usize,
    nums: Vec<String>,
    lets: Vec<String>,
    cost: usize,
    times: usize,
}

const MOST: usize = 260;

const HEAD: &str = "declare function loadNum(k: i64): Promise<i64>;
declare function askLater(k: i64): Promise<i64>;

type Row = { name: string; n: i64 };

class Said {
  #lines: string[] = [];
  count = 0;

  add(text: string): void {
    this.#lines.push(text);
    this.count += 1;
    if (this.count % 5 === 0) {
      console.log(text);
    }
  }

  async later(n: i64): Promise<i64> {
    const before = this.count;
    const x = await loadNum(n);
    this.add(`later${n}`);
    return x % 100 + before;
  }

  text(): string {
    return this.#lines.join(\" \");
  }
}

function strict(n: i64, said: Said): i64 {
  if (n % 7 === 6) {
    throw new Error(`strict ${n}`);
  }
  said.add(`s${n}`);
  return n;
}

async function run<T>(f: () => Promise<T>, said: Said): Promise<T> {
  said.add(\"run\");
  const x = await f();
  said.add(\"ran\");
  return x;
}

async function each<T, R>(xs: readonly T[], f: (x: T) => Promise<R>): Promise<R[]> {
  return await Promise.all(xs.map((x) => f(x)));
}

";

pub fn generate_together(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: HEAD.to_owned(),
        made: vec![],
        names: 0,
        nums: vec![],
        lets: vec![],
        cost: 0,
        times: 1,
    };
    for k in 0..=g.pick(4) + 1 {
        g.function(k);
    }
    for k in 0..=g.pick(3) {
        g.user(k);
    }
    g.out
}

impl Gives {
    fn ty(self) -> &'static str {
        match self {
            Gives::Num => "i64",
            Gives::Text => "string",
            Gives::Row => "Row",
            Gives::Maybe => "i64 | null",
            Gives::Nothing => "void",
        }
    }

    fn shown(self, x: &str) -> Option<String> {
        match self {
            Gives::Num | Gives::Text => Some(format!("${{{x}}}")),
            Gives::Row => Some(format!("${{{x}.name}}:${{{x}.n}}")),
            Gives::Maybe => Some(format!("${{{x} ?? \"none\"}}")),
            Gives::Nothing => None,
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
        let i = self.pick(self.nums.len());
        let x = self.nums[i].clone();
        match self.pick(5) {
            0 => self.pick(30).to_string(),
            1 => format!("({x} + {}) % 50", self.pick(9)),
            2 => format!("({x} * {}) % 40", self.pick(9)),
            _ => x,
        }
    }

    fn arg(&mut self) -> String {
        let n = self.num();
        if self.pick(12) == 0 {
            format!("strict({n}, said)")
        } else {
            n
        }
    }

    fn test(&mut self) -> String {
        let (a, b) = (self.num(), self.num());
        match self.pick(3) {
            0 => format!("{a} + said.count < {b}"),
            1 => format!("({a} + said.count) % 3 === 0"),
            _ => format!("{a} + said.count !== {b}"),
        }
    }

    fn costs(&mut self, calls: usize) -> bool {
        let more = calls * self.times;
        let fits = self.cost + more <= MOST;
        if fits {
            self.cost += more;
        }
        fits
    }

    fn host(&mut self) -> Call {
        self.cost += self.times;
        let name = if self.pick(3) == 0 {
            "askLater"
        } else {
            "loadNum"
        };
        let text = format!("{name}({})", self.arg());
        Call {
            text,
            shown: Gives::Num.shown("x"),
        }
    }

    fn call(&mut self, depth: usize) -> Call {
        let at = self.pick(self.made.len());
        let made = self.made.get(at).map(|m| (m.name.clone(), m.gives, m.cost));
        let own = made.filter(|m| self.costs(m.2));
        match (self.pick(9), own) {
            (0..=3, Some((name, gives, _))) => Call {
                text: format!("{name}({}, said)", self.arg()),
                shown: gives.shown("x"),
            },
            (4, Some((name, gives, _))) if gives != Gives::Nothing => Call {
                text: format!("run(async () => await {name}({}, said), said)", self.num()),
                shown: gives.shown("x"),
            },
            (5, _) => Call {
                text: format!("said.later({})", self.arg()),
                shown: Gives::Num.shown("x"),
            },
            (6 | 7, _) if depth < 2 => self.group(depth + 1),
            _ => self.host(),
        }
    }

    fn calls(&mut self, depth: usize, least: usize) -> Vec<Call> {
        let n = self.pick(4) + least;
        (0..n).map(|_| self.call(depth)).collect()
    }

    fn group(&mut self, depth: usize) -> Call {
        if self.pick(3) == 0 {
            return self.mapped(depth);
        }
        let mut calls = self.calls(depth, 1);
        if calls.iter().all(|c| c.shown.is_none()) {
            let texts: Vec<&str> = calls.iter().map(|c| c.text.as_str()).collect();
            return Call {
                text: format!("Promise.all([{}])", texts.join(", ")),
                shown: None,
            };
        }
        for c in &mut calls {
            if c.shown.is_none() {
                *c = self.host();
            }
        }
        let texts: Vec<&str> = calls.iter().map(|c| c.text.as_str()).collect();
        let shown: Vec<String> = calls
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some(inside(c.shown.as_ref()?, &format!("x[{i}]"))))
            .collect();
        Call {
            text: format!("Promise.all([{}])", texts.join(", ")),
            shown: Some(format!("[{}]", shown.join(" "))),
        }
    }

    fn mapped(&mut self, depth: usize) -> Call {
        let n = self.pick(5);
        let xs: Vec<String> = (0..n).map(|_| self.num()).collect();
        let times = self.times;
        self.times *= n.max(1);
        let v = self.name("v");
        let (nums, lets) = (self.nums.len(), std::mem::take(&mut self.lets));
        self.nums.push(v.clone());
        let list = if n == 0 {
            "[1].slice(1)".to_owned()
        } else {
            format!("[{}]", xs.join(", "))
        };
        let inner = self.call(depth);
        let text = match self.pick(5) {
            4 => format!("Promise.all(Array.from({list}, ({v}) => {}))", inner.text),
            0 if inner.shown.is_some() => format!(
                "Promise.all({list}.map(async ({v}) => {{ said.add(`in${{{v}}}`); const y = await {}; said.add(`out${{{v}}}`); return y; }}))",
                inner.text
            ),
            1 if inner.shown.is_some() => {
                format!("each({list}, async ({v}) => await {})", inner.text)
            }
            _ => format!("Promise.all({list}.map(({v}) => {}))", inner.text),
        };
        self.nums.truncate(nums);
        self.lets = lets;
        self.times = times;
        let shown = inner.shown.map(|s| {
            let each = inside(&s, "y");
            format!("${{x.map((y) => `{each}`).join(\"|\")}}")
        });
        Call { text, shown }
    }

    fn function(&mut self, k: usize) {
        let gives = GIVES[self.pick(GIVES.len())];
        self.nums = vec!["n".to_owned()];
        self.lets.clear();
        self.cost = 1;
        self.times = 1;
        let name = format!("f{k}");
        let ty = gives.ty();
        let _ = writeln!(
            self.out,
            "async function {name}(n: i64, said: Said): Promise<{ty}> {{"
        );
        let first = self.name("v");
        let start = self.num();
        self.line(1, &format!("let {first} = {start};"));
        self.nums.push(first.clone());
        self.lets.push(first);
        self.block(1);
        let x = self.num();
        match gives {
            Gives::Num => self.line(1, &format!("return {x};")),
            Gives::Text => self.line(1, &format!("return `<${{{x}}}>`;")),
            Gives::Row => self.line(1, &format!("return {{ name: `r${{n}}`, n: {x} }};")),
            Gives::Maybe => self.line(1, &format!("return {x} % 2 === 0 ? null : n;")),
            Gives::Nothing => self.line(1, &format!("said.add(`end${{{x}}}`);")),
        }
        self.out.push_str("}\n\n");
        let cost = self.cost;
        self.made.push(Made { name, gives, cost });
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
        let ways = if depth > 3 { 7 } else { 11 };
        match self.pick(ways) {
            0 | 1 => {
                let c = self.host();
                let name = self.name("c");
                self.line(depth, &format!("const {name} = (await {}) % 60;", c.text));
                self.nums.push(name);
            }
            2 | 3 => self.awaited(depth),
            4 => {
                let x = self.num();
                self.line(depth, &format!("said.add(`a${{{x}}}`);"));
            }
            5 => {
                let i = self.pick(self.lets.len());
                let (to, x) = (self.lets[i].clone(), self.num());
                self.line(depth, &format!("{to} = ({x} + said.count) % 50;"));
            }
            6 => {
                let test = self.test();
                let then = if self.pick(12) == 0 {
                    "assert(n < 20);".to_owned()
                } else {
                    format!("throw new Error(`t{depth} ${{n}}`);")
                };
                self.line(depth, &format!("if ({test}) {{ {then} }}"));
            }
            7 => {
                let test = self.test();
                self.line(depth, &format!("if ({test}) {{"));
                self.block(depth + 1);
                self.line(depth, "}");
            }
            8 => self.turns(depth),
            _ => self.tried(depth),
        }
    }

    fn awaited(&mut self, depth: usize) {
        if self.pick(2) == 0 {
            return self.apart(depth);
        }
        let c = self.group(0);
        let Some(shown) = c.shown.filter(|_| self.pick(4) != 0) else {
            return self.line(depth, &format!("await {};", c.text));
        };
        let name = self.name("g");
        self.line(depth, &format!("const {name} = await {};", c.text));
        self.line(depth, &format!("said.add(`{}`);", inside(&shown, &name)));
    }

    fn apart(&mut self, depth: usize) {
        let calls = self.calls(0, 0);
        let texts: Vec<&str> = calls.iter().map(|c| c.text.as_str()).collect();
        let text = format!("await Promise.all([{}]);", texts.join(", "));
        let (mut names, mut shown) = (vec![], vec![]);
        for c in &calls {
            let name = match &c.shown {
                Some(s) if self.pick(6) != 0 => {
                    let name = self.name("p");
                    shown.push(inside(s, &name));
                    name
                }
                _ => String::new(),
            };
            names.push(name);
        }
        if shown.is_empty() {
            return self.line(depth, &text);
        }
        self.line(depth, &format!("const [{}] = {text}", names.join(", ")));
        self.line(depth, &format!("said.add(`{}`);", shown.join(" ")));
    }

    fn turns(&mut self, depth: usize) {
        let i = self.name("i");
        let to = self.pick(3) + 1;
        let times = self.times;
        self.times *= to;
        self.line(depth, &format!("for (let {i} = 0; {i} < {to}; {i}++) {{"));
        self.nums.push(i);
        self.block(depth + 1);
        self.nums.pop();
        self.times = times;
        self.line(depth, "}");
    }

    fn tried(&mut self, depth: usize) {
        self.line(depth, "try {");
        self.block(depth + 1);
        let ways = self.pick(3);
        if ways != 0 {
            self.line(depth, "} catch (e) {");
            self.line(
                depth + 1,
                "said.add(e instanceof Error ? `!${e.message}` : \"?\");",
            );
            self.block(depth + 1);
        }
        if ways != 1 {
            self.line(depth, "} finally {");
            self.line(depth + 1, "said.add(\"f\");");
            self.block(depth + 1);
        }
        self.line(depth, "}");
    }

    fn user(&mut self, k: usize) {
        self.nums = vec!["n".to_owned()];
        self.lets = vec!["at".to_owned()];
        self.cost = 0;
        self.times = 1;
        let _ = writeln!(
            self.out,
            "export async function run{k}(from: i64): Promise<string> {{"
        );
        self.line(1, "const said = new Said();");
        self.line(1, "const n = (from % 40 + 40) % 40;");
        self.line(1, "let at = n;");
        self.line(1, "try {");
        self.block(2);
        self.awaited(2);
        self.line(2, "said.add(`${at}`);");
        self.line(1, "} catch (e) {");
        self.line(
            2,
            "said.add(e instanceof Error ? `!${e.name} ${e.message}` : \"?\");",
        );
        self.line(1, "}");
        self.line(1, "return said.text();");
        self.out.push_str("}\n\n");
    }
}

fn inside(shown: &str, x: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    let mut rest = shown.chars().peekable();
    while let Some(c) = rest.next() {
        let next = rest.peek().copied().unwrap_or(' ');
        let word = |c: char| c.is_alphanumeric();
        if c == 'x' && !word(last) && !word(next) {
            out.push_str(x);
        } else {
            out.push(c);
        }
        last = c;
    }
    out
}
