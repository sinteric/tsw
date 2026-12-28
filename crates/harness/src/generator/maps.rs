use std::fmt::Write as _;

use super::CELL;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    fresh: usize,
    walks: usize,
    key: Key,
    map: Vec<String>,
    set: Vec<String>,
    constant: bool,
}

#[derive(Clone, Copy)]
struct Key {
    ty: &'static str,
    made: &'static str,
    fixed: [&'static str; 4],
    held: Option<Held>,
}

#[derive(Clone, Copy)]
struct Held {
    pool: &'static str,
    shown: &'static str,
}

const HELD: &str = "\
type Row = { id: i64; name: string };
type Step = (n: i64) => i64;

const ONE: Row = { id: 1, name: \"one\" };
const TWIN: Row = { id: 1, name: \"one\" };
const TWO: Row = { id: 2, name: \"two\" };
const FEW: readonly i64[] = [1, 2];
const SAME: readonly i64[] = [1, 2];
const NONE: readonly i64[] = [];

function twice(n: i64): i64 {
  return n * 2;
}

function thrice(n: i64): i64 {
  return n * 3;
}

";

const ROWS: &str = "Array.from({ length: 40 }, (_, i): Row => ({ id: i % 7, name: \"r\" }))";

const RANK: &str = "1 | 2 | 3";
const RATE: &str = "-1.25 | 0.5 | 2";

const KEYS: [Key; 16] = [
    Key {
        ty: "i64",
        made: "(#) % 40",
        fixed: ["0", "1", "39", "-3"],
        held: None,
    },
    Key {
        ty: "i64",
        made: "((#) % 40) * 4294967296",
        fixed: ["0", "4294967296", "-8589934592", "7"],
        held: None,
    },
    Key {
        ty: "string",
        made: "`k${(#) % 30}`",
        fixed: ["\"\"", "\"k1\"", "\"k22\"", "\"a longer key than k7\""],
        held: None,
    },
    Key {
        ty: "string",
        made: "\"가나 abcdefgh\".slice(0, (#) % 12)",
        fixed: ["\"\"", "\"가나\"", "\"가나 abcdef\"", "\"가나 abcdefgh\""],
        held: None,
    },
    Key {
        ty: "number",
        made: "((#) % 21) / 4",
        fixed: ["0", "-0.0", "1.25", "0 / 0"],
        held: None,
    },
    Key {
        ty: "i64 | null",
        made: "((#) % 5 === 0 ? null : (#) % 25)",
        fixed: ["null", "0", "24", "-1"],
        held: None,
    },
    Key {
        ty: "string | null",
        made: "((#) % 5 === 0 ? null : `${(#) % 25}`)",
        fixed: ["null", "\"0\"", "\"24\"", "\"\""],
        held: None,
    },
    Key {
        ty: "Size",
        made: "((#) % 3 === 0 ? \"small\" : (#) % 3 === 1 ? \"large\" : \"huge\")",
        fixed: ["\"small\"", "\"large\"", "\"huge\"", "\"small\""],
        held: None,
    },
    Key {
        ty: RANK,
        made: "((#) % 3 === 0 ? 1 : (#) % 3 === 1 ? 2 : 3)",
        fixed: ["1", "3", "2", "1"],
        held: None,
    },
    Key {
        ty: RATE,
        made: "((#) % 3 === 0 ? 0.5 : (#) % 3 === 1 ? -1.25 : 2)",
        fixed: ["-1.25", "2", "0.5", "2"],
        held: None,
    },
    Key {
        ty: "boolean",
        made: "((#) % 2 === 0)",
        fixed: ["true", "false", "true", "false"],
        held: None,
    },
    Key {
        ty: "Readonly<Row>",
        made: "pool[Math.abs((#) % 40)]!",
        fixed: ["ONE", "TWIN", "TWO", "ONE"],
        held: Some(Held {
            pool: ROWS,
            shown: "${k.name}${k.id}",
        }),
    },
    Key {
        ty: "Readonly<Row> | null",
        made: "((#) % 5 === 0 ? null : pool[Math.abs((#) % 40)]!)",
        fixed: ["null", "ONE", "TWIN", "TWO"],
        held: Some(Held {
            pool: ROWS,
            shown: "${k?.id ?? -77}",
        }),
    },
    Key {
        ty: "string | Readonly<Row>",
        made: "((#) % 3 === 0 ? `${(#) % 20}` : pool[Math.abs((#) % 40)]!)",
        fixed: ["\"0\"", "ONE", "\"one\"", "TWIN"],
        held: Some(Held {
            pool: ROWS,
            shown: "${typeof k === \"string\" ? k : k.name}",
        }),
    },
    Key {
        ty: "Step",
        made: "pool[Math.abs((#) % 20)]!",
        fixed: ["twice", "thrice", "twice", "twice"],
        held: Some(Held {
            pool: "Array.from({ length: 20 }, (_, i): Step => i % 6 === 0 ? twice : (n) => n + i)",
            shown: "${k(10)}",
        }),
    },
    Key {
        ty: "readonly i64[]",
        made: "pool[Math.abs((#) % 20)]!",
        fixed: ["FEW", "SAME", "NONE", "FEW"],
        held: Some(Held {
            pool: "Array.from({ length: 20 }, (_, i): i64[] => i % 2 === 0 ? [] : [i])",
            shown: "[${k.join()}]",
        }),
    },
];

pub fn generate_maps(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: format!("type Size = \"small\" | \"large\" | \"huge\";\n{HELD}{CELL}"),
        fresh: 0,
        walks: 0,
        key: KEYS[0],
        map: vec![],
        set: vec![],
        constant: false,
    };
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

    fn constants(&mut self, k: usize) {
        let ty = self.key.ty;
        let mut keys = self.key.fixed.map(str::to_owned).to_vec();
        if ty == "i64" || ty == "string" {
            let quote = if ty == "string" { "\"" } else { "" };
            for i in 0..self.pick(30) {
                keys.push(format!("{quote}{}{quote}", i * 3));
            }
        }
        let pairs: Vec<String> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| format!("[{k}, {i}]"))
            .collect();
        let _ = write!(
            self.out,
            "const MAP{k} = new Map<{ty}, i64>([{}]);\nconst SET{k} = new Set<{ty}>([{}]);\n\n",
            pairs.join(", "),
            keys.join(", "),
        );
    }

    fn function(&mut self, k: usize) {
        self.key = KEYS[self.pick(KEYS.len())];
        let ty = self.key.ty;
        self.constant = self.pick(3) == 0;
        (self.map, self.set) = (vec!["m".to_owned()], vec!["s".to_owned()]);
        if self.constant {
            self.constants(k);
        }
        let _ = write!(
            self.out,
            "export function f{k}(i: i64, j: i64): string {{\n  let out = \"\";\n  \
             const m = new Map<{ty}, i64>();\n  const s = new Set<{ty}>();\n"
        );
        if let Some(held) = self.key.held {
            let _ = writeln!(self.out, "  const pool = {};", held.pool);
        }
        if self.constant {
            self.map.push(format!("MAP{k}"));
            self.set.push(format!("SET{k}"));
        }
        for _ in 0..3 + self.pick(8) {
            self.stmt("i", 1);
        }
        self.out.push_str(
            "  out += ` ${[...m].map(([k, v]) => `${K}:${v}`).join(\",\")}`;\n  \
             out += ` ${[...s].map((k) => `${K}`).join(\",\")}`;\n  return out;\n}\n\n",
        );
        let shown = match ty {
            _ if self.key.held.is_some() => self.key.held.map_or("", |held| held.shown),
            "i64 | null" => "${k ?? -77}",
            "string | null" => "${k ?? \"-\"}",
            _ => "${k}",
        };
        self.out = self.out.replace("${K}", shown);
    }

    fn key_of(&mut self, n: &str) -> String {
        if self.pick(4) == 0 {
            return self.key.fixed[self.pick(4)].to_owned();
        }
        let by = [
            n.to_owned(),
            format!("{n} % 1000 * 7 + j % 1000"),
            format!("{n} % 1000 + 11"),
        ];
        let n = &by[self.pick(3)];
        self.key.made.replace('#', n)
    }

    fn some(&mut self, map: bool) -> String {
        let all = if map { &self.map } else { &self.set };
        let all = all.clone();
        all[self.pick(all.len())].clone()
    }

    fn line(&mut self, depth: usize, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "  ".repeat(depth));
    }

    fn stmt(&mut self, n: &str, d: usize) {
        match self.pick(if d < 3 { 14 } else { 8 }) {
            0 | 1 => {
                let k = self.key_of(n);
                self.line(d, &format!("m.set({k}, {n});"));
            }
            2 => {
                let k = self.key_of(n);
                self.line(d, &format!("s.add({k});"));
            }
            3 => {
                let (on, k) = (["m", "s"][self.pick(2)], self.key_of(n));
                self.line(d, &format!("out += {on}.delete({k}) ? \"d\" : \".\";"));
            }
            4 | 5 => {
                let read = self.read(n);
                self.line(d, &format!("out += `|${{{read}}}`;"));
            }
            6 if self.pick(4) == 0 => {
                let on = ["m", "s"][self.pick(2)];
                self.line(d, &format!("{on}.clear();"));
            }
            6 if self.pick(2) == 0 => self.firsts(d),
            6 | 7 => self.made(n, d),
            8 | 9 => self.repeat(d),
            _ => self.walk(n, d),
        }
    }

    fn read(&mut self, n: &str) -> String {
        let k = self.key_of(n);
        match self.pick(9) {
            0 | 1 => format!("{}.get({k}) ?? -1", self.some(true)),
            2 => format!("{}.has({k})", self.some(true)),
            3 => format!("{}.has({k})", self.some(false)),
            4 => format!("{}.size", self.some(true)),
            5 => format!("{}.size", self.some(false)),
            6 if self.key.held.is_some() => {
                let list = format!("[...{}]", self.some(false));
                let m = ["indexOf", "lastIndexOf"][self.pick(2)];
                format!("{list}.{m}({k})")
            }
            6 => {
                let m = ["isSubsetOf", "isSupersetOf", "isDisjointFrom"][self.pick(3)];
                format!("{}.{m}({})", self.some(false), self.some(false))
            }
            7 => format!("Math.max(0, ...{}.values())", self.some(true)),
            _ => format!("Array.from({}.keys()).length", self.some(false)),
        }
    }

    fn way(&mut self, n: usize) -> usize {
        match self.pick(n) {
            3 | 4 if self.key.held.is_some() => 0,
            way => way,
        }
    }

    fn made(&mut self, n: &str, d: usize) {
        let ty = self.key.ty;
        if self.pick(2) == 0 {
            let (v, on) = (self.name("m"), self.some(true));
            let line = match self.way(5) {
                0 => format!("const {v} = new Map({on});"),
                3 => format!("const {v} = cell({on}).get();"),
                4 => format!("const {v} = new Map(cell<[{ty}, i64][]>([...{on}]).get());"),
                1 => format!("const {v} = new Map([...{on}, ...{on}.entries()]);"),
                _ => {
                    let k = self.key_of("x");
                    format!(
                        "const {v} = new Map<{ty}, i64>([{n}, j, 3].map((x, i) => [{k}, x + i]));"
                    )
                }
            };
            self.line(d, &line);
            self.line(
                d,
                &format!("out += ` ${{[...{v}.values()].join()}} ${{{v}.size}}`;"),
            );
            return;
        }
        let (v, on, by) = (self.name("s"), self.some(false), self.some(false));
        let line = match self.way(4) {
            0 => format!("const {v} = new Set({on});"),
            3 => format!("const {v} = new Set(cell({on}).get());"),
            1 => format!("const {v} = new Set({}.keys());", self.some(true)),
            _ => {
                let all = ["union", "intersection", "difference", "symmetricDifference"];
                let m = all[self.pick(4)];
                format!("const {v} = {on}.{m}({by});")
            }
        };
        self.line(d, &line);
        let k = self.key_of(n);
        self.line(d, &format!("{v}.delete({k});"));
        self.line(d, &format!("for (const k of {v}) out += ` ${{K}}`;"));
    }

    fn firsts(&mut self, d: usize) {
        let (a, b) = (self.name("a"), self.name("b"));
        let (map, set) = (self.some(true), self.some(false));
        let (line, shown) = match self.pick(5) {
            0 => (
                format!("const [{a}, , {b}] = {map};"),
                format!("${{{a}?.[1] ?? -1}} ${{{b}?.[1] ?? -1}}"),
            ),
            1 => (
                format!("const [{a} = -1, ...{b}] = {map}.values();"),
                format!("${{{a}}} ${{{b}.join()}}"),
            ),
            2 => (
                format!("const {a} = {map}.values().next().value;"),
                format!("${{{a} ?? -1}}"),
            ),
            3 => (
                format!(
                    "const {b} = {set}.entries();\n{}const [{a}] = {b};",
                    "  ".repeat(d)
                ),
                format!("${{{a} == null}} ${{[...{b}].length}}"),
            ),
            _ => {
                self.line(d, &format!("const [, ...{b}] = {set};"));
                self.line(d, &format!("for (const k of {b}) out += ` ${{K}}`;"));
                return;
            }
        };
        self.line(d, &line);
        self.line(d, &format!("out += ` {shown}`;"));
    }

    fn repeat(&mut self, d: usize) {
        let i = self.name("i");
        let times = [3, 9, 20, 45][self.pick(4)];
        self.line(d, &format!("for (let {i} = 0; {i} < {times}; {i}++) {{"));
        for _ in 0..1 + self.pick(2) {
            self.stmt(&i, d + 1);
        }
        self.line(d, "}");
    }

    fn walk(&mut self, n: &str, d: usize) {
        if self.walks > 1 {
            return;
        }
        self.walks += 1;
        let left = self.name("left");
        self.line(d, &format!("let {left} = 60;"));
        let map = self.pick(2) == 0;
        let (v, on) = (self.name("v"), self.some(map));
        let (head, shown) = match (map, self.pick(4)) {
            (true, 0) => (format!("const {v} of {on}.values()"), v.clone()),
            (true, 1) => (format!("const [, {v}] of {on}.entries()"), v.clone()),
            (true, _) => (format!("const [k, {v}] of {on}"), format!("K}}:${{{v}")),
            (false, 0) => (format!("const [k, _] of {on}.entries()"), "K".to_owned()),
            (false, _) => (format!("const k of {on}"), "K".to_owned()),
        };
        self.line(d, &format!("for ({head}) {{"));
        self.line(
            d + 1,
            &format!("{left} -= 1;\n{}if ({left} < 0) break;", "  ".repeat(d + 1)),
        );
        self.line(d + 1, &format!("out += ` ${{{shown}}}`;"));
        let by = if map { v } else { left };
        for _ in 0..self.pick(3) {
            let by = if self.pick(3) == 0 { n } else { &by };
            self.stmt(by, d + 1);
        }
        self.line(d, "}");
        self.walks -= 1;
    }
}
