use std::fmt::Write as _;

use super::CELL;

const HEAD: &str = "declare function loadNum(id: i64): Promise<i64>;
declare function laterText(f: () => string): void;

class Box {
  readonly n: i64;

  constructor(n: i64) {
    this.n = n;
  }
}

class Tag {
  readonly name: string = \"tag\";
}

";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Text,
    Number,
    Flag,
    List,
    Call,
    Money,
    Plain,
    Made,
    Nothing,
}

#[derive(Clone, Copy)]
struct Kind {
    sort: Sort,
    ty: &'static str,
    test: &'static str,
    made: [&'static str; 2],
    fixed: &'static str,
    shown: &'static str,
    json: bool,
}

impl Kind {
    fn told(&self) -> bool {
        !matches!(self.sort, Sort::Plain | Sort::Money)
    }

    fn crosses(&self) -> bool {
        self.sort != Sort::Call && !["Box", "Tag"].contains(&self.ty)
    }
}

const KINDS: [Kind; 21] = [
    Kind {
        sort: Sort::Text,
        ty: "`v${i64}`",
        test: "typeof @ === \"string\"",
        made: ["`v${(#) % 9}`", "\"v12\""],
        fixed: "\"v7\"",
        shown: "@.slice(1)",
        json: true,
    },
    Kind {
        sort: Sort::Text,
        ty: "string",
        test: "typeof @ === \"string\"",
        made: ["`t${(#) % 9}`", "\"가나 abc\".slice(0, (#) % 6)"],
        fixed: "\"fixed\"",
        shown: "@.toUpperCase()",
        json: true,
    },
    Kind {
        sort: Sort::Text,
        ty: "\"auto\" | \"none\"",
        test: "typeof @ === \"string\"",
        made: ["((#) % 2 === 0 ? \"auto\" : \"none\")", "\"auto\""],
        fixed: "\"none\"",
        shown: "@.slice(1)",
        json: true,
    },
    Kind {
        sort: Sort::Text,
        ty: "\"auto\"",
        test: "@ === \"auto\"",
        made: ["\"auto\"", "\"auto\""],
        fixed: "\"auto\"",
        shown: "`only ${@}`",
        json: true,
    },
    Kind {
        sort: Sort::Number,
        ty: "i64",
        test: "typeof @ === \"number\"",
        made: ["(#) % 50", "(#) % 7 * 4294967296"],
        fixed: "7",
        shown: "`${@ + 1}`",
        json: true,
    },
    Kind {
        sort: Sort::Number,
        ty: "number",
        test: "typeof @ === \"number\"",
        made: ["((#) % 21) / 4", "0 / ((#) % 3)"],
        fixed: "-2.5",
        shown: "@.toFixed(2)",
        json: false,
    },
    Kind {
        sort: Sort::Number,
        ty: "u8",
        test: "typeof @ === \"number\"",
        made: ["toU8(((#) % 100 + 100) % 100)", "255"],
        fixed: "9",
        shown: "`u${@}`",
        json: true,
    },
    Kind {
        sort: Sort::Number,
        ty: "1 | 2 | 3",
        test: "typeof @ === \"number\"",
        made: ["((#) % 2 === 0 ? 1 : 3)", "2"],
        fixed: "3",
        shown: "`${@ * 2}`",
        json: true,
    },
    Kind {
        sort: Sort::Flag,
        ty: "boolean",
        test: "typeof @ === \"boolean\"",
        made: ["(#) % 2 === 0", "true"],
        fixed: "false",
        shown: "(@ ? \"yes\" : \"no\")",
        json: true,
    },
    Kind {
        sort: Sort::List,
        ty: "readonly i64[]",
        test: "Array.isArray(@)",
        made: ["[(#) % 10, 2]", "[]"],
        fixed: "[4, 5, 6]",
        shown: "`[${@.join()}] ${@.length}`",
        json: true,
    },
    Kind {
        sort: Sort::List,
        ty: "readonly (string | i64)[]",
        test: "Array.isArray(@)",
        made: ["[\"p\", (#) % 10]", "[(#) % 3]"],
        fixed: "[4, \"q\"]",
        shown: "@.map((x) => (typeof x === \"string\" ? x : `${x + 1}`)).join(\"/\")",
        json: true,
    },
    Kind {
        sort: Sort::Call,
        ty: "((n: i64) => string)",
        test: "typeof @ === \"function\"",
        made: ["(n: i64) => `f${n}`", "called"],
        fixed: "",
        shown: "@(3)",
        json: false,
    },
    Kind {
        sort: Sort::Call,
        ty: "(() => i64)",
        test: "typeof @ === \"function\"",
        made: ["() => 5", "() => 6"],
        fixed: "",
        shown: "`${@() + 1}`",
        json: false,
    },
    Kind {
        sort: Sort::Money,
        ty: "decimal",
        test: "typeof @ === \"object\"",
        made: ["toDecimal((#) % 9)", "decimal(\"1.50\")"],
        fixed: "decimal(\"0.25\")",
        shown: "`$${@}`",
        json: false,
    },
    Kind {
        sort: Sort::Plain,
        ty: "{ readonly a: i64; readonly b: string }",
        test: "typeof @ === \"object\"",
        made: ["{ a: (#) % 9, b: \"o\" }", "{ b: `${(#) % 4}`, a: 1 }"],
        fixed: "{ a: 1, b: \"c\" }",
        shown: "`${@.a}${@.b}`",
        json: true,
    },
    Kind {
        sort: Sort::Plain,
        ty: "{ readonly kind: \"p\"; readonly a: i64 } | { readonly kind: \"q\"; readonly s?: string }",
        test: "typeof @ === \"object\"",
        made: ["{ kind: \"p\", a: (#) % 9 }", "{ kind: \"q\" }"],
        fixed: "{ kind: \"q\", s: \"c\" }",
        shown: "(@.kind === \"p\" ? `${@.a}` : (@.s ?? \"no s\"))",
        json: true,
    },
    Kind {
        sort: Sort::Made,
        ty: "Box",
        test: "@ instanceof Box",
        made: ["new Box((#) % 9)", "new Box(2)"],
        fixed: "",
        shown: "`box ${@.n}`",
        json: false,
    },
    Kind {
        sort: Sort::Made,
        ty: "Tag",
        test: "@ instanceof Tag",
        made: ["new Tag()", "new Tag()"],
        fixed: "",
        shown: "@.name",
        json: false,
    },
    Kind {
        sort: Sort::Made,
        ty: "ReadonlyMap<string, i64>",
        test: "@ instanceof Map",
        made: ["new Map([[\"k\", (#) % 9]])", "new Map([[\"j\", 1]])"],
        fixed: "new Map([[\"z\", 26]])",
        shown: "`m${@.size}${@.get(\"k\") ?? -1}`",
        json: false,
    },
    Kind {
        sort: Sort::Made,
        ty: "ReadonlySet<i64>",
        test: "@ instanceof Set",
        made: ["new Set([(#) % 9, 1])", "new Set([1])"],
        fixed: "new Set([1, 2])",
        shown: "`s${[...@].join()}`",
        json: false,
    },
    Kind {
        sort: Sort::Nothing,
        ty: "null",
        test: "@ === null",
        made: ["null", "null"],
        fixed: "null",
        shown: "\"nothing\"",
        json: true,
    },
];

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    fresh: usize,
    kinds: Vec<Kind>,
    constant: bool,
}

pub fn generate_kinds(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: format!("{CELL}{HEAD}function called(n: i64): string {{\n  return `c${{n}}`;\n}}\n\n"),
        fresh: 0,
        kinds: vec![],
        constant: false,
    };
    for k in 0..=g.pick(2) {
        g.union(k);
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

    fn goes_with(&self, kind: Kind) -> bool {
        self.kinds.iter().all(|k| {
            let money = [k.sort, kind.sort].contains(&Sort::Money);
            let plain = [k.sort, kind.sort].contains(&Sort::Plain);
            let made = [k.sort, kind.sort].contains(&Sort::Made);
            let tagged = [k.ty, kind.ty].iter().any(|t| t.contains("kind"));
            match (k.sort, kind.sort) {
                (Sort::Made, Sort::Made) => k.ty != kind.ty,
                (x, y) => x != y && !(money && plain) && !(made && tagged),
            }
        })
    }

    fn union(&mut self, k: usize) {
        self.kinds.clear();
        let want = 2 + self.pick(5);
        for _ in 0..12 {
            let kind = KINDS[self.pick(KINDS.len())];
            if self.kinds.len() < want && self.goes_with(kind) {
                self.kinds.push(kind);
            }
        }
        for sort in [Sort::Text, Sort::Number] {
            let kind = KINDS.into_iter().find(|k| k.sort == sort);
            let kind = kind.filter(|kind| self.goes_with(*kind));
            self.kinds.extend(kind.filter(|_| self.kinds.len() < 2));
        }
        let tys: Vec<&str> = self.kinds.iter().map(|k| k.ty).collect();
        let _ = write!(self.out, "type V{k} = {};\n\n", tys.join(" | "));
        let kept: Vec<Kind> = self.kinds.clone();
        let kept: Vec<Kind> = kept.into_iter().filter(|k| !k.fixed.is_empty()).collect();
        self.constant = kept.iter().any(|k| k.sort != Sort::Nothing);
        let own = self.kinds.clone();
        self.guards(k, &own);
        self.shows(&format!("show{k}(v: V{k})"), "v", own);
        if !self.constant {
            return;
        }
        let tys: Vec<&str> = kept.iter().map(|k| k.ty).collect();
        let fixed: Vec<&str> = kept.iter().map(|k| k.fixed).collect();
        let _ = write!(
            self.out,
            "const ALL{k}: readonly ({})[] = [{}];\n\n",
            tys.join(" | "),
            fixed.join(", ")
        );
        let one = fixed[self.pick(fixed.len())];
        let (name, ty) = (format!("ONE{k}"), tys.join(" | "));
        let _ = write!(self.out, "const {name}: {ty} = {one};\n\n");
        self.shows(&format!("only{k}()"), &name, kept);
    }

    fn guards(&mut self, k: usize, own: &[Kind]) {
        for (i, kind) in own.iter().enumerate().filter(|(_, kind)| kind.told()) {
            let (ty, test) = (kind.ty, kind.test.replace('@', "v"));
            let body = match self.pick(3) {
                0 => format!("if ({test}) return true;\n  return false;"),
                1 => format!("const is = {test};\n  return is;"),
                _ => format!("return {test};"),
            };
            let _ = write!(
                self.out,
                "function is{k}x{i}(v: V{k}): v is {ty} {{\n  {body}\n}}\n\n"
            );
        }
    }

    fn asks(&mut self, k: usize, kind: Kind, on: &str) -> String {
        let at = self.kinds.iter().position(|x| x.ty == kind.ty);
        match at {
            Some(i) if self.pick(3) == 0 => format!("is{k}x{i}({on})"),
            _ => kind.test.replace('@', on),
        }
    }

    fn shows(&mut self, head: &str, on: &str, mut left: Vec<Kind>) {
        let _ = writeln!(self.out, "function {head}: string {{");
        let mut order = vec![];
        while !left.is_empty() {
            let at = self.pick(left.len());
            let kind = left[at];
            let last = [Sort::Plain, Sort::Money].contains(&kind.sort)
                && left
                    .iter()
                    .any(|k| [Sort::List, Sort::Made, Sort::Nothing].contains(&k.sort));
            if last {
                left.rotate_left(1);
                continue;
            }
            order.push(left.remove(at));
        }
        self.tests(&order, on);
        self.out.push_str("}\n\n");
    }

    fn tests(&mut self, order: &[Kind], on: &str) {
        let [kind, rest @ ..] = order else {
            return;
        };
        let (test, shown) = (kind.test.replace('@', on), kind.shown.replace('@', on));
        if rest.is_empty() {
            self.line(1, &format!("return {shown};"));
            return;
        }
        if self.pick(3) == 0
            && let Some(words) = words(order)
        {
            self.line(1, &format!("switch (typeof {on}) {{"));
            for (word, kind) in words.iter().zip(order) {
                self.line(2, &format!("case \"{word}\":"));
                self.line(3, &format!("return {};", kind.shown.replace('@', on)));
            }
            self.line(1, "}");
            return;
        }
        if let [other] = rest
            && self.pick(2) == 0
        {
            let other = other.shown.replace('@', on);
            self.line(1, &format!("return {test} ? {shown} : {other};"));
            return;
        }
        if self.pick(3) == 0 {
            self.line(1, &format!("if ({test}) {{"));
            self.line(2, &format!("return {shown};"));
            self.line(1, "}");
        } else {
            self.line(1, &format!("if ({test}) return {shown};"));
        }
        self.tests(rest, on);
    }

    fn one(&mut self) -> Kind {
        let at = self.pick(self.kinds.len());
        self.kinds[at]
    }

    fn value(&mut self, n: &str) -> String {
        let kind = self.one();
        let by = [
            n.to_owned(),
            format!("{n} % 1000 + 3"),
            format!("{n} % 77 * 5"),
        ];
        let n = &by[self.pick(3)];
        kind.made[self.pick(2)].replace('#', n)
    }

    fn either(&mut self, n: &str) -> String {
        let (a, b) = (self.value(n), self.value(n));
        match self.pick(3) {
            0 => a,
            _ if a == b => a,
            _ if a.contains("=>") || b.contains("=>") => a,
            _ => format!("({n} % 3 === 0 ? {a} : {b})"),
        }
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
        let (first, second) = (self.either("i"), self.either("j"));
        self.line(1, &format!("let v: V{k} = {first};"));
        let more = if self.constant {
            format!(", ...ALL{k}")
        } else {
            String::new()
        };
        self.line(1, &format!("const all: V{k}[] = [{second}{more}];"));
        if self.constant {
            self.line(1, &format!("out += `${{only{k}()}};`;"));
        }
        for _ in 0..3 + self.pick(6) {
            self.stmt(k, "i", 1);
            if waits && self.pick(3) == 0 {
                let got = self.name("got");
                self.line(1, &format!("const {got} = await loadNum(j % 50);"));
                self.line(1, &format!("out += `~${{{got}}}`;"));
            }
        }
        if !waits {
            let kept = self.name("kept");
            self.line(1, &format!("const {kept}: V{k} = v;"));
            self.line(
                1,
                &format!("laterText(() => show{k}({kept}) + all.map(show{k}).join(\";\"));"),
            );
        }
        self.line(
            1,
            &format!("return `${{out}} ${{show{k}(v)}} ${{all.map(show{k}).join()}}`;"),
        );
        self.out.push_str("}\n\n");
    }

    fn stmt(&mut self, k: usize, n: &str, d: usize) {
        match self.pick(if d < 3 { 13 } else { 7 }) {
            0 | 1 => {
                let v = self.either(n);
                self.line(d, &format!("v = {v};"));
            }
            2 => {
                let v = self.either(n);
                self.line(d, &format!("all.push({v});"));
            }
            3 => self.line(d, &format!("out += `|${{show{k}(v)}}`;")),
            4 => self.line(d, "out += typeof v;"),
            5 => self.same(n, d),
            6 => self.sent(k, d),
            7 => self.inside(k, n, d),
            8 => self.gathered(k, d),
            9 => self.said(k, n, d),
            _ => {
                let i = self.name("i");
                self.line(d, &format!("for (let {i} = 0; {i} < 4; {i}++) {{"));
                for _ in 0..1 + self.pick(3) {
                    self.stmt(k, &i, d + 1);
                }
                self.line(d, "}");
            }
        }
    }

    fn sent(&mut self, k: usize, d: usize) {
        if !self.kinds.iter().all(Kind::crosses) {
            return;
        }
        let c = self.name("c");
        if self.pick(2) == 0 {
            self.line(d, &format!("const {c}: Cell<V{k}> = cell<V{k}>(v);"));
            self.line(d, &format!("{c}.set(all[{}] ?? {c}.get());", self.at % 3));
            self.line(d, &format!("v = {c}.get();"));
        } else {
            self.line(d, &format!("const {c}: Cell<V{k}[]> = cell<V{k}[]>(all);"));
            self.line(d, &format!("all.push(v, ...{c}.get());"));
            self.line(d, "all.splice(4);");
        }
    }

    fn simple(&self) -> bool {
        let simple = [Sort::Text, Sort::Number, Sort::Flag, Sort::Nothing];
        self.kinds.iter().all(|k| simple.contains(&k.sort))
    }

    fn any(&mut self, n: &str, d: usize) {
        let at = self.pick(5);
        let nothing = self.kinds.iter().any(|k| k.sort == Sort::Nothing);
        let last = if nothing { "null" } else { "v" };
        self.line(d, &format!("v = all[{at}] ?? all[{n} % 3] ?? {last};"));
    }

    fn same(&mut self, n: &str, d: usize) {
        self.any(n, d);
        if self.simple() {
            let at = self.pick(3);
            self.line(d, &format!("out += v === all[{at}] ? \"=\" : \"!\";"));
            return;
        }
        let kind = self.one();
        if matches!(kind.sort, Sort::Plain | Sort::Money) {
            return;
        }
        let test = kind.test.replace('@', "v");
        self.line(
            d,
            &format!("out += {test} ? {} : \"-\";", kind.shown.replace('@', "v")),
        );
    }

    fn said(&mut self, k: usize, n: &str, d: usize) {
        self.any(n, d);
        let kind = self.one();
        if kind.sort == Sort::Nothing {
            return;
        }
        let (whole, part) = (self.name("w"), self.name("p"));
        self.line(d, &format!("const {whole}: V{k} = v;"));
        let tested = kind.told() && self.pick(8) != 0;
        if tested {
            let test = self.asks(k, kind, "v");
            self.line(d, &format!("if ({test}) {{"));
        }
        let within = d + usize::from(tested);
        self.line(within, &format!("const {part} = {whole} as {};", kind.ty));
        self.line(
            within,
            &format!("out += {};", kind.shown.replace('@', &part)),
        );
        if tested {
            self.line(d, "}");
        }
    }

    fn inside(&mut self, k: usize, n: &str, d: usize) {
        self.any(n, d);
        let kind = self.one();
        if matches!(kind.sort, Sort::Plain | Sort::Money) {
            return;
        }
        let shown = kind.shown.replace('@', "v");
        let v = self.either(n);
        let test = self.asks(k, kind, "v");
        if self.pick(2) == 0 {
            self.line(d, &format!("if ({test}) {{"));
            self.line(d + 1, &format!("out += {shown};"));
            self.line(d + 1, &format!("v = {v};"));
            self.line(d, "} else {");
            self.line(d + 1, &format!("out += show{k}(v);"));
        } else {
            self.line(d, &format!("if (!({test})) {{"));
            self.line(d + 1, &format!("v = {v};"));
            self.line(d, "} else {");
            self.line(d + 1, &format!("out += {shown};"));
        }
        self.line(d, "}");
    }

    fn gathered(&mut self, k: usize, d: usize) {
        if self.simple() && self.pick(2) == 0 {
            let m = self.name("m");
            self.line(
                d,
                &format!("const {m} = new Map(all.map((x, i) => [x, i]));"),
            );
            self.line(d, &format!("{m}.set(v, 99);"));
            self.line(
                d,
                &format!("for (const [x, y] of {m}) out += `${{show{k}(x)}}:${{y}},`;"),
            );
            let s = self.name("s");
            self.line(d, &format!("const {s} = new Set(all);"));
            self.line(d, &format!("out += `${{{s}.size}} ${{{s}.has(v)}}`;"));
            return;
        }
        if self.kinds.iter().all(|k| k.json) {
            let (text, back) = (self.name("text"), self.name("back"));
            self.line(d, &format!("const {text} = JSON.stringify(all);"));
            self.line(d, &format!("const {back} = parseJson<V{k}[]>({text});"));
            self.line(
                d,
                &format!(
                    "out += {back}.ok ? {text} + {back}.value.map(show{k}).join() : {back}.error;"
                ),
            );
            return;
        }
        let kind = self.one();
        if !kind.told() {
            return;
        }
        let test = self.asks(k, kind, "x");
        let kept = format!("all.filter((x) => {test})");
        let shown = match self.pick(3) {
            _ if kind.sort == Sort::Nothing => format!("{kept}.map(show{k})"),
            0 => format!("{kept}.map(show{k})"),
            1 => format!("{kept}.map((x) => {})", kind.shown.replace('@', "x")),
            _ => {
                let kept = kept.replace("filter", "find");
                let shown = kind.shown.replace('@', "x");
                format!("[{kept}].map((x) => (x === null ? \"-\" : {shown}))")
            }
        };
        self.line(d, &format!("out += {shown}.join(\"&\");"));
    }
}

fn words(order: &[Kind]) -> Option<Vec<&'static str>> {
    let mut words = vec![];
    for kind in order {
        let word = match kind.sort {
            Sort::Text => "string",
            Sort::Number => "number",
            Sort::Flag => "boolean",
            Sort::Call => "function",
            Sort::Nothing => return None,
            _ => "object",
        };
        if words.contains(&word) {
            return None;
        }
        words.push(word);
    }
    Some(words)
}
