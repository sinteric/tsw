use harness::Checker;

const PROGRAMS: &[(&str, &str)] = &[
    (
        "named union, switch and compare",
        "type Size = \"s\" | \"m\" | \"l\";

function sizeOf(n: i64): Size {
  if (n < 10) {
    return \"s\";
  }
  if (n < 100) {
    return \"m\";
  }
  return \"l\";
}

function weight(s: Size): i64 {
  switch (s) {
    case \"s\":
      return 1;
    case \"m\":
      return 5;
    case \"l\":
      return 20;
  }
}

export function f(n: i64): i64 {
  const s = sizeOf(n);
  let w = weight(s);
  if (s === \"l\") {
    w = w + 1000;
  }
  if (s !== \"s\") {
    w = w + 1;
  }
  return w;
}",
    ),
    (
        "field typed inline",
        "type Task = { title: string; state: \"todo\" | \"doing\" | \"done\" };

function advance(t: Task): void {
  switch (t.state) {
    case \"todo\":
      t.state = \"doing\";
      break;
    case \"doing\":
      t.state = \"done\";
      break;
    case \"done\":
      break;
  }
}

export function f(n: i64): string {
  const t: Task = { title: `task ${n}`, state: \"todo\" };
  let i = 0;
  while (i < n) {
    advance(t);
    i = i + 1;
  }
  return `${t.title}: ${t.state}`;
}",
    ),
    (
        "widen to string",
        "type Color = \"red\" | \"green\" | \"blue\";

function pick(n: i64): Color {
  if (n % 3 === 0) {
    return \"red\";
  }
  return n % 3 === 1 ? \"green\" : \"blue\";
}

function shout(s: string): string {
  return s.toUpperCase();
}

export function f(n: i64): string {
  const c = pick(n);
  const s: string = c;
  return `${shout(c)} ${s.length} ${c.length} ${c.startsWith(\"g\")} ${c === s}`;
}",
    ),
    (
        "smaller union fits a larger one",
        "type Dir = \"up\" | \"down\";
type Move = \"left\" | \"up\" | \"right\" | \"down\";

function score(m: Move): i64 {
  switch (m) {
    case \"left\":
      return 1;
    case \"right\":
      return 2;
    default:
      return 10;
  }
}

function flip(d: Dir): Dir {
  return d === \"up\" ? \"down\" : \"up\";
}

export function f(n: i64): i64 {
  let d: Dir = n > 3 ? \"up\" : \"down\";
  let m: Move = d;
  let s = score(m);
  d = flip(d);
  m = d;
  if (m === \"down\") {
    s = s + 100;
  }
  const other: Move = n > 100 ? \"left\" : m;
  if (m === other) {
    s = s + 7;
  }
  return s + score(\"right\");
}",
    ),
    (
        "lists, nullable and constants",
        "type Suit = \"hearts\" | \"spades\";

const FIRST: Suit = \"hearts\";

function find(xs: Suit[], s: Suit): i64 {
  let i = 0;
  for (const x of xs) {
    if (x === s) {
      return i;
    }
    i = i + 1;
  }
  return -1;
}

function maybe(n: i64): Suit | null {
  if (n > 2) {
    return null;
  }
  return n > 0 ? \"spades\" : FIRST;
}

export function f(n: i64): string {
  const xs: Suit[] = [\"spades\", FIRST];
  xs.push(n > 4 ? \"hearts\" : \"spades\");
  const m = maybe(n);
  const s: Suit = m ?? \"spades\";
  const named = xs.map((x) => `${x}!`).join(\",\");
  const hearts = xs.filter((x) => x === \"hearts\").length;
  return `${find(xs, s)} ${named} ${hearts} ${m === null}`;
}",
    ),
    (
        "classes and two unions compared",
        "type Light = \"red\" | \"amber\" | \"green\";
type Go = \"green\" | \"go\";

class Cell {
  light: Light = \"red\";
  step(): void {
    if (this.light === \"red\") {
      this.light = \"green\";
    } else if (this.light === \"green\") {
      this.light = \"amber\";
    } else {
      this.light = \"red\";
    }
  }
}

export function f(n: i64): i64 {
  const s = new Cell();
  let i = 0;
  let greens = 0;
  const g: Go = n % 2 === 0 ? \"green\" : \"go\";
  while (i < n) {
    s.step();
    if (s.light === g) {
      greens = greens + 1;
    }
    i = i + 1;
  }
  return greens * 10 + (s.light === \"amber\" ? 1 : 0);
}",
    ),
    (
        "compare with a string",
        "type Unit = \"cm\" | \"in\";

function unitOf(name: string): Unit | null {
  const u: Unit = \"cm\";
  if (name === u) {
    return u;
  }
  if (name === \"in\") {
    return \"in\";
  }
  return null;
}

export function f(name: string): i64 {
  const u = unitOf(name);
  if (u === null) {
    return 0;
  }
  return u === name ? 2 : 1;
}",
    ),
    (
        "switch in async",
        "type Step = \"one\" | \"two\";

declare function loadNum(k: i64): Promise<i64>;

export async function f(n: i64): Promise<i64> {
  const s: Step = n > 3 ? \"two\" : \"one\";
  switch (s) {
    case \"one\": {
      const a = await loadNum(n);
      return a + 1;
    }
    case \"two\":
      return 2;
  }
}",
    ),
];

#[test]
fn string_unions_match_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in PROGRAMS {
        if let Err(m) = c.check(src) {
            panic!("{name}: {m}");
        }
    }
}

const ERRORS: &[(&str, &str, &str)] = &[
    (
        "typo in a literal",
        "type Size = \"small\" | \"large\";\nexport function f(): i64 {\n  const s: Size = \"smal\";\n  return s === \"large\" ? 1 : 0;\n}\n",
        "3:19: \"smal\" is not one of Size: \"small\", \"large\" [known-literal]",
    ),
    (
        "typo in a comparison",
        "type Size = \"small\" | \"large\";\nfunction g(s: Size): i64 {\n  return s === \"big\" ? 1 : 0;\n}\nexport function f(): i64 {\n  return g(\"small\");\n}\n",
        "3:16: \"big\" is not one of Size: \"small\", \"large\" [known-literal]",
    ),
    (
        "typo in a case",
        "type Size = \"small\" | \"large\";\nfunction g(s: Size): i64 {\n  switch (s) {\n    case \"small\":\n      return 1;\n    case \"lage\":\n      return 2;\n  }\n}\nexport function f(): i64 {\n  return g(\"small\");\n}\n",
        "6:10: \"lage\" is not one of Size: \"small\", \"large\" [known-literal]",
    ),
    (
        "missing case",
        "type Size = \"small\" | \"medium\" | \"large\";\nfunction g(s: Size): i64 {\n  switch (s) {\n    case \"small\":\n      return 1;\n  }\n}\nexport function f(): i64 {\n  return g(\"small\");\n}\n",
        "3:3: switch is not exhaustive: missing \"medium\", \"large\" [every-case]",
    ),
    (
        "string where a union is wanted",
        "type Size = \"small\" | \"large\";\nfunction g(s: Size): i64 {\n  return s === \"small\" ? 1 : 0;\n}\nexport function f(name: string): i64 {\n  return g(name);\n}\n",
        "6:12: expected Size, got string (a string is not a Size: compare it with each literal, `name === \"small\"`, and return the literal) [known-literal]",
    ),
    (
        "bigger union into a smaller one",
        "type Dir = \"up\" | \"down\";\ntype Move = \"up\" | \"down\" | \"left\";\nfunction g(d: Dir): i64 {\n  return d === \"up\" ? 1 : 0;\n}\nexport function f(): i64 {\n  const m: Move = \"left\";\n  return g(m);\n}\n",
        "8:12: expected Dir, got Move (Move has \"left\", which Dir does not) [known-literal]",
    ),
    (
        "mixed union",
        "type Id = \"none\" | i64;\nexport function f(x: Id): i64 {\n  return 0;\n}\n",
        "1:11: a union of string literals takes only string literals; other unions are `T | null` or object types with a field that tells them apart [literals-only-union]",
    ),
    (
        "inline union to the host",
        "export function f(s: \"a\" | \"b\"): i64 {\n  return s === \"a\" ? 1 : 0;\n}\n",
        "1:19: a string union crosses to the host as an enum, and an enum needs a name: `type Name = \"a\" | \"b\"` [name-unions-across]",
    ),
];

#[test]
fn string_union_errors_name_their_rule() {
    for (name, src, want) in ERRORS {
        match tsw::compile(src) {
            Ok(_) => panic!("{name}: compiled"),
            Err(e) => assert_eq!(&e.to_string(), want, "{name}"),
        }
    }
}

#[test]
fn a_typo_gets_the_nearest_literal() {
    let src = ERRORS[0].1;
    let Err(e) = tsw::compile(src) else {
        panic!("compiled");
    };
    let fix = e.fix.expect("a fix");
    assert!(
        fix.apply(src)
            .expect("the fix applies")
            .contains("const s: Size = \"small\";")
    );
}
