use std::ops::RangeInclusive;

use harness::{Answer, Node, Outcome, Value};
use tsw_host::{Engine, Export, Host, Program};

const SRC: &str = "export function order(a: string, b: string): i64 { return a.localeCompare(b); }";

const ORDER: &str = r#"
const compare = new Intl.Collator("en").compare;
const sign = (n) => (n < 0 ? "<" : n > 0 ? ">" : "=");
globalThis.lined = (text) => {
  const all = [...text].sort(compare);
  return all.map((c, i) => sign(i ? compare(all[i - 1], c) : -1) + c).join("");
};
globalThis.assigned = () => {
  const out = [];
  for (let c = 0; c <= 0x10ffff; c++) {
    if (c >= 0xd800 && c <= 0xdfff) continue;
    const s = String.fromCodePoint(c);
    if (/\p{Script=Han}/u.test(s.normalize("NFKD"))) continue;
    if (!/[\p{Cn}\p{Co}]/u.test(s) || c % 1009 === 0 || (c & 0xfffe) === 0xfffe) out.push(s);
  }
  return out.join("");
};
globalThis.signs = (text) => {
  const all = text.normalize("NFD").split("\u{f0000}");
  let out = "";
  for (let i = 0; i + 1 < all.length; i += 2) out += sign(compare(all[i], all[i + 1]));
  return out;
};
globalThis.forms = (text) => [text, text.normalize("NFD"), text.normalize("NFC")].join("\u{f0000}");
"#;
const APART: &str = "\u{f0000}";
const BLOCKS: [RangeInclusive<u32>; 40] = [
    0x20..=0x7e,
    0x20..=0x7e,
    0x61..=0x7a,
    0xa0..=0x17f,
    0x180..=0x24f,
    0x300..=0x36f,
    0x300..=0x36f,
    0x370..=0x3ff,
    0x400..=0x4ff,
    0x5b0..=0x5ea,
    0x620..=0x6d5,
    0x900..=0x97f,
    0x980..=0x9ff,
    0xb00..=0xbff,
    0xc40..=0xcdf,
    0xd40..=0xddf,
    0xe00..=0xe4f,
    0xe80..=0xecf,
    0xf40..=0xfbc,
    0x1000..=0x103a,
    0x1100..=0x11ff,
    0x1980..=0x19df,
    0x1b00..=0x1b4b,
    0x1dc0..=0x1dff,
    0x1e00..=0x1fff,
    0x2000..=0x215f,
    0x2460..=0x24ff,
    0x3000..=0x30ff,
    0x3131..=0x33ff,
    0x4e00..=0x4e0b,
    0xa000..=0xa010,
    0xaa80..=0xaadf,
    0xac00..=0xad80,
    0xfb00..=0xfb4f,
    0xff01..=0xffef,
    0x11100..=0x11146,
    0x11340..=0x113e2,
    0x114b0..=0x115c0,
    0x16100..=0x1613f,
    0x16d40..=0x16d79,
];
const JOINING: [u32; 40] = [
    0x6c, 0x4c, 0xb7, 0x387, 0x418, 0x438, 0x306, 0x300, 0x627, 0x653, 0x654, 0x655, 0x648, 0x64a,
    0x9c7, 0x9be, 0xb92, 0xbd7, 0xcc6, 0xcc2, 0xcd5, 0xcca, 0xdd9, 0xdcf, 0xdca, 0xddc, 0xe40,
    0xe01, 0xe48, 0xfb2, 0xfb3, 0xf71, 0xf72, 0xf80, 0xf74, 0xf73, 0xf81, 0x323, 0x16129, 0x16d67,
];

struct Random(u64);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }

    fn character(&mut self, block: usize) -> char {
        loop {
            let code = match self.next(3) {
                0 => JOINING[self.next(JOINING.len())],
                n => {
                    let block = if n == 1 {
                        block
                    } else {
                        self.next(BLOCKS.len())
                    };
                    let (from, to) = BLOCKS[block].clone().into_inner();
                    from + self.next((to - from + 1) as usize) as u32
                }
            };
            if let Some(c) = char::from_u32(code) {
                return c;
            }
        }
    }

    fn text(&mut self) -> Vec<char> {
        let block = self.next(BLOCKS.len());
        let count = self.next(7);
        (0..count).map(|_| self.character(block)).collect()
    }

    fn near(&mut self, text: &[char]) -> Vec<char> {
        let mut out = text.to_vec();
        let block = self.next(BLOCKS.len());
        for _ in 0..=self.next(2) {
            let at = self.next(out.len() + 1);
            match self.next(4) {
                0 => out.insert(at, self.character(block)),
                1 if at < out.len() => drop(out.remove(at)),
                2 if at < out.len() => out[at] = self.character(block),
                _ if at + 1 < out.len() => out.swap(at, at + 1),
                _ => out.push(self.character(block)),
            }
        }
        out
    }
}

fn asked(node: &mut Node, name: &str, text: String) -> String {
    let given = [Value::Str(text)];
    let args = if name == "assigned" { &[][..] } else { &given };
    let replies = node.run(ORDER, &[(name, args, false)]).expect("node runs");
    let Answer::Outcome(Outcome::Value(Value::Str(out))) = replies[0].answer.clone() else {
        panic!("{name}: {:?}", replies[0].answer);
    };
    out
}

type Order = Export<(String, String), i64>;

fn program() -> (Program<()>, Order) {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e:?}"));
    let mut p = Host::new(Engine::Wasmtime)
        .instantiate_wasm(&out.wasm, ())
        .expect("instantiates");
    let order = p.func("order").expect("it is exported");
    (p, order)
}

fn sign(n: i64) -> char {
    match n {
        -1 => '<',
        0 => '=',
        1 => '>',
        n => panic!("{n} is no order"),
    }
}

fn escaped(text: &str) -> String {
    text.escape_unicode().to_string()
}

fn compared(pairs: &[(String, String)], want: &str) {
    let (mut p, order) = program();
    assert_eq!(want.len(), pairs.len(), "a sign for each pair");
    let mut wrong = vec![];
    for ((a, b), want) in pairs.iter().zip(want.chars()) {
        let got = p
            .invoke(&order, (a.clone(), b.clone()))
            .unwrap_or_else(|e| panic!("{} {}: {e:?}", escaped(a), escaped(b)));
        if sign(got) != want {
            wrong.push(format!("{} {want} {}", escaped(a), escaped(b)));
        }
    }
    let shown = wrong
        .iter()
        .take(20)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(wrong.is_empty(), "{} differ:\n{shown}", wrong.len());
}

#[test]
fn the_table_is_made_from_the_published_order() {
    let path = harness::root().join("crates/tsw/src/order/weights.bin");
    let held = std::fs::read(path).expect("the table is there");
    assert!(
        held == harness::order_table(),
        "`cargo run -p harness --bin order` writes weights.bin again"
    );
}

#[test]
fn every_character_stands_where_node_puts_it() {
    let mut node = Node::start().expect("node starts");
    let all = asked(&mut node, "assigned", String::new());
    let lined = asked(&mut node, "lined", all.clone());
    let lined: Vec<char> = lined.chars().collect();
    assert_eq!(lined.len(), all.chars().count() * 2, "a sign for each");
    let (mut p, order) = program();
    let mut wrong = vec![];
    for two in lined.chunks(2).collect::<Vec<_>>().windows(2) {
        let (a, want, b) = (two[0][1], two[1][0], two[1][1]);
        let got = p.invoke(&order, (a.into(), b.into())).expect("it runs");
        let back = p.invoke(&order, (b.into(), a.into())).expect("it runs");
        if sign(got) != want || back != -got {
            wrong.push(format!("{:x} {want} {:x}", u32::from(a), u32::from(b)));
        }
    }
    let shown = wrong
        .iter()
        .take(20)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    assert!(wrong.is_empty(), "{} differ: {shown}", wrong.len());
}

#[test]
fn random_texts_compare_as_in_node() {
    let mut node = Node::start().expect("node starts");
    let count = std::env::var("TSW_ORDER_CASES").map_or(40_000, |n| n.parse().expect("a count"));
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for _ in 0..count / 20_000 {
        let mut pairs: Vec<(String, String)> = vec![];
        while pairs.len() < 20_000 {
            let a = random.text();
            let b = random.near(&a);
            pairs.push((a.iter().collect(), b.iter().collect()));
        }
        let text: Vec<String> = pairs
            .iter()
            .map(|(a, b)| format!("{a}{APART}{b}"))
            .collect();
        let want = asked(&mut node, "signs", text.join(APART));
        compared(&pairs, &want);
    }
}

#[test]
fn the_forms_of_one_text_are_equal() {
    let mut node = Node::start().expect("node starts");
    let mut random = Random(77);
    let mut pairs = vec![];
    for _ in 0..2_000 {
        let text: String = random.text().iter().collect();
        let forms = asked(&mut node, "forms", text);
        let forms: Vec<&str> = forms.split(APART).collect();
        pairs.push((forms[0].to_owned(), forms[1].to_owned()));
        pairs.push((forms[1].to_owned(), forms[2].to_owned()));
        pairs.push((format!("{}b", forms[0]), format!("{}a", forms[2])));
    }
    compared(&pairs, &"==>".repeat(2_000));
}
