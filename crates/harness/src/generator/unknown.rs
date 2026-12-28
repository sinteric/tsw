use std::fmt::Write as _;

const HEAD: &str = "declare function loadNum(id: i64): Promise<i64>;
declare function laterText(f: () => string): void;

type Data = Readonly<Record<string, unknown>>;
type Mode = \"red\" | \"blue\" | 1 | 2;

class Spot {
  constructor(readonly n: i64) {}
}

class Named {
  readonly tags: unknown;

  constructor(tags: unknown) {
    this.tags = tags;
  }

  toString(): string {
    return `named ${this.tags}`;
  }
}

const FIXED: Data = { a: 1, b: [\"x\", null, { c: true }], d: -2.5 };
const LIST: readonly unknown[] = [\"red\", 2, null, [1, [2]], { a: \"in\" }];

function json(x: unknown): string {
  try {
    return JSON.stringify(x);
  } catch (e) {
    return e instanceof TypeError ? e.message : \"another\";
  }
}

function read(text: string): unknown {
  const got = parseJson<unknown>(text);
  return got.ok ? got.value : new Error(\"unread\");
}

function isData(x: unknown): x is Data {
  if (x === null || typeof x !== \"object\" || Array.isArray(x)) return false;
  return !(x instanceof Spot || x instanceof Named || x instanceof Error || x instanceof Temporal.PlainDate);
}

function isMode(x: unknown): x is Mode {
  return x === \"red\" || x === \"blue\" || x === 1 || x === 2;
}

function same<T>(x: T): T {
  return x;
}

const isText = (x: unknown): x is string => typeof x === \"string\";
const isNumber = (x: unknown): x is number => typeof x === \"number\";
const isTexts = (x: unknown): x is readonly string[] => Array.isArray(x) && x.every(isText);

function isNumbers(x: unknown): x is readonly number[] {
  return Array.isArray(x) && x.every(isNumber);
}

function isModes(x: unknown): x is readonly Mode[] {
  if (!Array.isArray(x)) return false;
  for (const y of x) if (!isMode(y)) return false;
  return true;
}

function isRows(x: unknown): x is readonly (readonly number[])[] {
  return Array.isArray(x) && x.every(isNumbers);
}

function isGaps(x: unknown): x is readonly (string | null)[] | null {
  return x === null || (Array.isArray(x) && x.every((y) => y === null || isText(y)));
}

";

const LISTS: [Kind; 5] = [
    Kind {
        test: "isTexts(@)",
        ty: "readonly string[]",
        shown: "@.map((y) => y.toUpperCase()).join(\"+\")",
    },
    Kind {
        test: "isNumbers(@)",
        ty: "readonly number[]",
        shown: "`${@.reduce((sum, y) => sum + y / 2, 0).toFixed(2)}`",
    },
    Kind {
        test: "isModes(@)",
        ty: "readonly Mode[]",
        shown: "@.map((y) => (y === \"red\" ? \"R\" : `${y}`)).join()",
    },
    Kind {
        test: "isRows(@)",
        ty: "readonly (readonly number[])[]",
        shown: "@.map((y) => `${y.length}:${(y[0] ?? 0) * 2}`).join()",
    },
    Kind {
        test: "isGaps(@)",
        ty: "readonly (string | null)[] | null",
        shown: "`${@?.length ?? -1}${@?.map((y) => y ?? \"?\").join() ?? \"none\"}`",
    },
];

#[derive(Clone, Copy)]
struct Kind {
    test: &'static str,
    ty: &'static str,
    shown: &'static str,
}

const NOTHING: usize = 0;
const DATA: usize = 9;

const KINDS: [Kind; 10] = [
    Kind {
        test: "@ === null",
        ty: "null",
        shown: "\"nothing\"",
    },
    Kind {
        test: "typeof @ === \"string\"",
        ty: "string",
        shown: "@.toUpperCase()",
    },
    Kind {
        test: "typeof @ === \"number\"",
        ty: "number",
        shown: "(@ / 2).toFixed(2)",
    },
    Kind {
        test: "typeof @ === \"boolean\"",
        ty: "boolean",
        shown: "(@ ? \"yes\" : \"no\")",
    },
    Kind {
        test: "Array.isArray(@)",
        ty: "readonly unknown[]",
        shown: "`[${@.map(shown).join()}] ${@.length}`",
    },
    Kind {
        test: "@ instanceof Spot",
        ty: "Spot",
        shown: "`spot ${@.n + 1}`",
    },
    Kind {
        test: "@ instanceof Named",
        ty: "Named",
        shown: "`tags ${shown(@.tags)}`",
    },
    Kind {
        test: "@ instanceof Error",
        ty: "Error",
        shown: "`${@.name}: ${@.message}`",
    },
    Kind {
        test: "@ instanceof Temporal.PlainDate",
        ty: "Temporal.PlainDate",
        shown: "`day ${@.dayOfYear}`",
    },
    Kind {
        test: "isData(@)",
        ty: "Data",
        shown: "`{${Object.entries(@).map(([k, y]) => `${k}=${shown(y)}`).join()}}`",
    },
];

const TEXTS: [&str; 6] = [
    r#"{"a": 1, "b": [1.5, "x"], "2": null}"#,
    r#"[{"a": {"a": true}}, []]"#,
    r#""red""#,
    "2",
    "null",
    "[1, 2",
];

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    fresh: usize,
}

pub fn generate_unknown(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: HEAD.to_owned(),
        fresh: 0,
    };
    g.shows();
    for k in 0..=g.pick(2) {
        g.function(k);
    }
    g.out
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn line(&mut self, depth: usize, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "  ".repeat(depth));
    }

    fn shows(&mut self) {
        self.line(0, "function shown(x: unknown): string {");
        let mut left: Vec<Kind> = KINDS.to_vec();
        if self.pick(3) == 0 {
            self.line(1, "switch (typeof x) {");
            for (word, at) in [("string", 1), ("number", 2), ("boolean", 3)] {
                self.line(2, &format!("case \"{word}\":"));
                self.line(3, &format!("return {};", KINDS[at].shown.replace('@', "x")));
            }
            self.line(2, "default:");
            self.line(3, "break;");
            self.line(1, "}");
            left.drain(1..4);
        }
        while !left.is_empty() {
            let kind = left.remove(self.pick(left.len()));
            let (test, shown) = (kind.test.replace('@', "x"), kind.shown.replace('@', "x"));
            if self.pick(4) == 0 {
                self.line(1, &format!("if ({test}) {{"));
                self.line(2, &format!("return {shown};"));
                self.line(1, "}");
            } else {
                self.line(1, &format!("if ({test}) return {shown};"));
            }
        }
        self.line(1, "return `other ${x}`;");
        self.out.push_str("}\n\n");
    }

    fn value(&mut self, n: &str, depth: usize) -> String {
        match self.pick(if depth < 3 { 21 } else { 9 }) {
            0 => "null".to_owned(),
            1 => format!("`t${{{n} % 9}}`"),
            2 => format!("{n} % 50"),
            3 => format!("({n} % 21) / 4"),
            4 => format!("{n} % 2 === 0"),
            5 => ["\"red\"", "\"blue\"", "\"가나\""][self.pick(3)].to_owned(),
            6 => ["1", "2", "-0.5", "1e21"][self.pick(4)].to_owned(),
            7 => format!("new Spot({n} % 9)"),
            8 => ["FIXED", "LIST", "LIST[1] ?? null"][self.pick(3)].to_owned(),
            9 | 10 => {
                let parts: Vec<String> = (0..self.pick(4))
                    .map(|_| self.value(n, depth + 1))
                    .collect();
                format!("[{}]", parts.join(", "))
            }
            11 | 12 => self.data(n, depth),
            13 => format!("new Named({})", self.value(n, depth + 1)),
            14 => ["new Error(\"plain\")", "new RangeError(\"far\")"][self.pick(2)].to_owned(),
            15 => format!(
                "Temporal.PlainDate.from(\"2026-01-02\").add({{ days: ({n} % 100 + 100) % 100 }})"
            ),
            16 => format!("read({:?})", TEXTS[self.pick(TEXTS.len())]),
            17 => ["[...words]", "{ ...counts }", "[...mixed]"][self.pick(3)].to_owned(),
            18 => [
                "[...words]",
                "[1, 2.5]",
                "[\"red\", 2, 1]",
                "[[1], [], [2, 0.5]]",
                "[\"x\", null]",
                "[]",
                "[[1], [\"a\"]]",
            ][self.pick(7)]
            .to_owned(),
            19 => format!("[`t${{{n} % 9}}`, \"blue\", \"red\"]"),
            _ => format!("same<unknown>({})", self.value(n, depth + 1)),
        }
    }

    fn data(&mut self, n: &str, depth: usize) -> String {
        let mut keys = vec!["a", "b", "2", "deep"];
        let mut parts = vec![];
        if self.pick(4) == 0 {
            parts.push(["...FIXED", "...counts"][self.pick(2)].to_owned());
        }
        for _ in 0..self.pick(4) {
            let key = keys.remove(self.pick(keys.len()));
            let key = if key == "2" { "\"2\"" } else { key };
            parts.push(format!("{key}: {}", self.value(n, depth + 1)));
        }
        if parts.is_empty() {
            return "{}".to_owned();
        }
        format!("{{ {} }}", parts.join(", "))
    }

    fn key(&mut self) -> &'static str {
        ["a", "b", "2", "deep", "constructor"][self.pick(5)]
    }

    fn function(&mut self, k: usize) {
        let waits = self.pick(3) == 0;
        let (word, ret) = if waits {
            ("async ", "Promise<string>")
        } else {
            ("", "string")
        };
        let _ = writeln!(
            self.out,
            "export {word}function f{k}(i: i64, j: i64): {ret} {{\n  let out = \"\";"
        );
        self.line(1, "const words: string[] = [`w${j % 5}`, \"red\"];");
        self.line(1, "const counts: Record<string, i64> = { a: i % 9, z: 3 };");
        self.line(
            1,
            "const mixed: (string | i64 | null)[] = [i % 7, \"m\", null];",
        );
        let (first, second) = (self.value("i", 0), self.value("j", 0));
        self.line(1, &format!("let v: unknown = {first};"));
        self.line(1, &format!("const all: unknown[] = [{second}, ...LIST];"));
        let data = self.data("j", 0);
        self.line(1, &format!("const data: Record<string, unknown> = {data};"));
        for _ in 0..3 + self.pick(6) {
            self.stmt("i", 1);
            if waits && self.pick(2) == 0 {
                let got = self.name("got");
                self.line(1, &format!("const {got}: unknown = await loadNum(j % 50);"));
                self.line(1, &format!("out += `~${{shown({got})}}`;"));
            }
        }
        if !waits {
            let kept = self.name("kept");
            self.line(1, &format!("const {kept} = v;"));
            self.line(
                1,
                &format!(
                    "laterText(() => shown({kept}) + all.map(shown).join(\";\") + json(data));"
                ),
            );
        }
        self.line(
            1,
            "return `${out} ${shown(v)} ${all.map(shown).join()} ${shown(data)}`;",
        );
        self.out.push_str("}\n\n");
    }

    fn stmt(&mut self, n: &str, d: usize) {
        match self.pick(if d < 3 { 21 } else { 12 }) {
            0 | 1 => {
                let v = self.value(n, 0);
                self.line(d, &format!("v = {v};"));
            }
            2 => {
                let v = self.value(n, 1);
                self.line(d, &format!("all.push({v});"));
            }
            3 => {
                let (key, v) = (self.key(), self.value(n, 1));
                self.line(d, &format!("data[\"{key}\"] = {v};"));
            }
            4 => {
                let key = self.key();
                self.line(d, &format!("delete data[\"{key}\"];"));
            }
            5 => {
                let how = ["shown(v)", "json(v)", "String(v)", "`${v}`", "typeof v"][self.pick(5)];
                self.line(d, &format!("out += `|${{{how}}}`;"));
            }
            6 => {
                let from = ["all[2]", "data[\"a\"]", "LIST[3]", "data[\"b\"]"][self.pick(4)];
                self.line(d, &format!("v = {from} ?? v;"));
            }
            7 => self.compared(d),
            8 => self.line(
                d,
                "out += isMode(v) ? (typeof v === \"string\" ? v + \"!\" : `${v * 2}`) : \"-\";",
            ),
            9 => self.line(d, "v = { v, n: out.length };"),
            10 => self.inside(d),
            11 => self.told(n, d),
            12 | 13 => self.tested(n, d),
            14 | 15 => self.gathered(d),
            16 => self.thrown(n, d),
            17..=18 => self.told(n, d),
            _ => {
                let i = self.name("i");
                self.line(d, &format!("for (let {i} = 0; {i} < 3; {i}++) {{"));
                for _ in 0..1 + self.pick(3) {
                    self.stmt(&i, d + 1);
                }
                self.line(d, "}");
            }
        }
    }

    fn compared(&mut self, d: usize) {
        let to = ["\"red\"", "2", "null", "true", "0.5"][self.pick(5)];
        let test = ["===", "!=="][self.pick(2)];
        self.line(d, &format!("out += v {test} {to} ? \"=\" : \"!\";"));
    }

    fn inside(&mut self, d: usize) {
        let key = self.key();
        self.line(
            d,
            &format!("if (isData(v)) out += shown(v[\"{key}\"] ?? \"none\");"),
        );
        self.line(d, "if (Array.isArray(v)) out += shown(v[1] ?? null);");
    }

    fn tested(&mut self, n: &str, d: usize) {
        let kind = KINDS[self.pick(KINDS.len())];
        let v = self.value(n, 1);
        let test = kind.test.replace('@', "v");
        self.line(d, &format!("if ({test}) {{"));
        if kind.ty != KINDS[NOTHING].ty && self.pick(2) == 0 {
            let part = self.name("part");
            self.line(d + 1, "const whole: unknown = v;");
            self.line(d + 1, &format!("const {part} = whole as {};", kind.ty));
            self.line(
                d + 1,
                &format!("out += {};", kind.shown.replace('@', &part)),
            );
        } else {
            self.line(d + 1, &format!("out += {};", kind.shown.replace('@', "v")));
        }
        self.line(d + 1, &format!("v = {v};"));
        if self.pick(2) == 0 {
            self.line(d, "} else {");
            self.line(d + 1, "out += shown(v);");
        }
        self.line(d, "}");
    }

    fn told(&mut self, n: &str, d: usize) {
        let kind = LISTS[self.pick(LISTS.len())];
        let (test, m) = (kind.test.replace('@', "v"), self.name("m"));
        let guard = kind.test.trim_end_matches("(@)");
        let shown = |on: &str| kind.shown.replace('@', on);
        let how = self.pick(6);
        let gaps = kind.ty.ends_with("null");
        match how {
            0 => {
                self.line(d, &format!("if ({test}) {{"));
                self.line(d + 1, &format!("out += {};", shown("v")));
                self.line(d + 1, &format!("const {m} = v;"));
                let v = self.value(n, 1);
                self.line(d + 1, &format!("v = {v};"));
                self.line(d + 1, &format!("out += {} + json(v);", shown(&m)));
                self.line(d, "}");
            }
            1 => self.line(
                d,
                &format!(
                    "for (const {m} of all.filter({guard})) out += {};",
                    shown(&m)
                ),
            ),
            2 if !gaps => {
                self.line(d, &format!("const {m} = all.find({guard}) ?? null;"));
                self.line(d, &format!("if ({m} !== null) {{ out += {}; }}", shown(&m)));
            }
            3 => {
                self.line(d, &format!("if ({test}) {{"));
                self.line(d + 1, "const whole: unknown = v;");
                self.line(d + 1, &format!("const {m} = whole as {};", kind.ty));
                self.line(
                    d + 1,
                    &format!("out += {} + (v === whole ? \"=\" : \"!\");", shown(&m)),
                );
                self.line(d, "}");
            }
            4 => {
                self.line(
                    d,
                    &format!(
                        "const {m} = [v, ...all].map((x) => ({guard}(x) ? {} : \"-\"));",
                        shown("x")
                    ),
                );
                self.line(d, &format!("out += {m}.join(\";\");"));
            }
            _ => {
                self.line(d, &format!("const {m}: unknown = {test} ? v : [\"else\"];"));
                self.line(
                    d,
                    &format!("out += {test} && {m} === v ? json(v) : shown({m});"),
                );
            }
        }
    }

    fn gathered(&mut self, d: usize) {
        let kind = KINDS[1 + self.pick(DATA)];
        let test = kind.test.replace('@', "x");
        let m = self.name("m");
        match self.pick(4) {
            0 => self.line(
                d,
                &format!("out += all.filter((x) => {test}).map(shown).join(\"&\");"),
            ),
            1 => self.line(
                d,
                &format!(
                    "out += all.filter((x): x is {} => {test}).map((x) => {}).join(\"&\");",
                    kind.ty,
                    kind.shown.replace('@', "x")
                ),
            ),
            2 => {
                self.line(
                    d,
                    &format!("const {m} = new Map<string, unknown>([[\"v\", v]]);"),
                );
                self.line(d, &format!("{m}.set(\"all\", [...all]);"));
                self.line(
                    d,
                    &format!("for (const [key, x] of {m}) out += `${{key}}:${{shown(x)}}`;"),
                );
            }
            _ => {
                self.line(d, &format!("const {m} = json(data);"));
                self.line(
                    d,
                    &format!(
                        "out += shown(read({m})) + (json(read({m})) === {m} ? \"=\" : \"!\");"
                    ),
                );
            }
        }
    }

    fn thrown(&mut self, n: &str, d: usize) {
        let v = self.value(n, 1);
        self.line(d, "try {");
        self.line(
            d + 1,
            &format!("if ({n} % 3 === 0) throw new RangeError(`at ${{{n}}}`);"),
        );
        self.line(d + 1, &format!("v = {v};"));
        self.line(d, "} catch (e) {");
        if self.pick(3) == 0 {
            self.line(d + 1, "all.push(e);");
        }
        self.line(d + 1, "v = e;");
        self.line(d, "}");
    }
}
