use std::collections::BTreeMap;

use icu_collator::provider::{
    Baked, CollationData, CollationDiacriticsV1, CollationJamoV1, CollationRootV1,
};
use icu_collections::char16trie::{Char16Trie, Char16TrieIterator, TrieResult};
use icu_normalizer::properties::{
    CanonicalCombiningClassMapBorrowed, CanonicalDecompositionBorrowed, Decomposed,
};
use icu_provider::{DataPayload, DataProvider};
use zerovec::ZeroVec;

const COMMON: u16 = 0x500;
const THIRD: u64 = 0x3f3f;
const SIMPLE: u8 = 0xc0;
const JAMO: std::ops::Range<u32> = 0x1100..0x1200;
const DIACRITICS: u32 = 0x300;
const SYLLABLES: std::ops::RangeInclusive<char> = '\u{ac00}'..='\u{d7a3}';
const HAN: [std::ops::RangeInclusive<u32>; 10] = [
    0x3400..=0x4dbf,
    0x4e00..=0x9fff,
    0x20000..=0x2a6df,
    0x2a700..=0x2b81d,
    0x2b820..=0x2cead,
    0x2ceb0..=0x2ebe0,
    0x2ebf0..=0x2ee5d,
    0x30000..=0x3134a,
    0x31350..=0x33479,
    0xfa0e..=0xfa29,
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub(super) struct Weight {
    pub(super) first: u32,
    pub(super) second: u16,
    pub(super) third: u16,
}

impl Weight {
    pub(super) const fn plain(first: u32) -> Self {
        Self {
            first,
            second: COMMON,
            third: COMMON,
        }
    }

    pub(super) fn is_plain(self) -> bool {
        self == Self::plain(self.first)
    }

    fn of(element: u64) -> Self {
        Self {
            first: (element >> 32) as u32,
            second: (element >> 16) as u16,
            third: (element & THIRD) as u16,
        }
    }
}

pub(super) struct Source {
    pub(super) alone: BTreeMap<char, Vec<Weight>>,
    pub(super) joined: BTreeMap<Vec<char>, Vec<Weight>>,
    pub(super) parts: BTreeMap<char, Vec<char>>,
    pub(super) marks: BTreeMap<char, u8>,
    pub(super) han: BTreeMap<char, u32>,
}

impl Source {
    pub(super) fn read() -> Self {
        let root = loaded::<CollationRootV1>();
        let root = Root(root.get());
        let (jamo, diacritics) = (
            loaded::<CollationJamoV1>(),
            loaded::<CollationDiacriticsV1>(),
        );
        let ccc = CanonicalCombiningClassMapBorrowed::new();
        let mut out = Self {
            alone: BTreeMap::new(),
            joined: BTreeMap::new(),
            parts: BTreeMap::new(),
            marks: BTreeMap::new(),
            han: BTreeMap::new(),
        };
        let mut tries = vec![];
        for c in ('\0'..=char::MAX).filter(|c| !SYLLABLES.contains(c)) {
            let full = parts(c);
            if full != [c] {
                out.parts.insert(c, full);
                continue;
            }
            if ccc.get_u8(c) > 0 {
                out.marks.insert(c, ccc.get_u8(c));
            }
            let code = u32::from(c);
            let element = match JAMO.contains(&code) {
                true => jamo.get().ce32s.get((code - JAMO.start) as usize),
                false => Some(root.0.trie.get(c)),
            };
            let element = element.expect("the jamo table covers its block");
            let near = code.checked_sub(DIACRITICS).map(|i| i as usize);
            let mark = near.and_then(|i| diacritics.get().secondaries.get(i));
            let weights = match mark {
                Some(second) => vec![Weight {
                    first: 0,
                    second,
                    third: COMMON,
                }],
                None => match root.weights(element, code) {
                    Some(weights) => weights,
                    None => continue,
                },
            };
            if HAN.iter().any(|r| r.contains(&code)) {
                out.han.insert(c, weights[0].first);
                continue;
            }
            if let Some(trie) = root.trie(element) {
                tries.push((c, trie));
            }
            out.alone.insert(c, weights);
        }
        for (c, (after, trie)) in tries {
            out.join(&root, c, after, &trie);
        }
        out
    }

    fn join(&mut self, root: &Root<'_>, c: char, after: bool, trie: &Char16Trie<'_>) {
        let known: Vec<char> = self.alone.keys().copied().collect();
        let mut open: Vec<(Vec<char>, Char16TrieIterator<'_>)> = vec![(vec![c], trie.iter())];
        while let Some((so_far, at)) = open.pop() {
            for next in &known {
                let mut at = at.clone();
                let value = match at.next(*next) {
                    TrieResult::NoMatch => continue,
                    TrieResult::NoValue => None,
                    TrieResult::Intermediate(v) | TrieResult::FinalValue(v) => Some(v as u32),
                };
                let found = value.map(|v| {
                    root.weights(v, u32::from(c))
                        .expect("a sequence has weights of its own")
                });
                if after {
                    let mut all = self.alone[next].clone();
                    all.extend(found.expect("a character before another one ends there"));
                    self.joined.insert(vec![*next, c], all);
                    continue;
                }
                let mut whole = so_far.clone();
                whole.push(*next);
                let apart = || whole.iter().flat_map(|c| self.alone[c].clone()).collect();
                self.joined
                    .insert(whole.clone(), found.unwrap_or_else(apart));
                open.push((whole, at));
            }
        }
    }

    pub(super) fn weights(&self, text: &[char]) -> Vec<Weight> {
        let (mut out, mut at) = (vec![], 0);
        while at < text.len() {
            let rest = &text[at..];
            let joined = (2..=rest.len())
                .rev()
                .find_map(|n| Some((n, self.joined.get(&rest[..n])?)));
            let (n, weights) = match joined {
                Some((n, weights)) => (n, weights.clone()),
                None => match self.han.get(&rest[0]) {
                    Some(first) => (1, vec![Weight::plain(*first)]),
                    None => (1, self.alone[&rest[0]].clone()),
                },
            };
            out.extend(weights);
            at += n;
        }
        out
    }

    pub(super) fn mark(&self, c: char) -> u8 {
        self.marks.get(&c).copied().unwrap_or(0)
    }
}

struct Root<'a>(&'a CollationData<'a>);

impl<'a> Root<'a> {
    fn weights(&self, element: u32, code: u32) -> Option<Vec<Weight>> {
        let at = (element >> 13) as usize;
        let count = (element >> 8 & 31) as usize;
        let short = |i| self.0.ce32s.get(i).expect("the element is in the table");
        let long = |i| self.0.ces.get(i).expect("the element is in the table");
        if element as u8 >= SIMPLE && element & 15 == 15 {
            return None;
        }
        Some(match element & 15 {
            _ if (element as u8) < SIMPLE => vec![simple(element)],
            1 | 2 => vec![simple(element)],
            5 => (at..at + count).map(|i| simple(short(i))).collect(),
            6 => (at..at + count).map(|i| Weight::of(long(i))).collect(),
            8 | 9 => return self.weights(self.default(at), code),
            10 => return self.weights(short(at), code),
            14 => vec![Weight::plain(stepped(long(at), code))],
            tag => unreachable!("the root order has no element of kind {tag}"),
        })
    }

    fn context(&self, at: usize) -> u16 {
        self.0
            .contexts
            .get(at)
            .expect("the context is in the table")
    }

    fn default(&self, at: usize) -> u32 {
        u32::from(self.context(at)) << 16 | u32::from(self.context(at + 1))
    }

    fn trie(&self, element: u32) -> Option<(bool, Char16Trie<'static>)> {
        if (element as u8) < SIMPLE || !matches!(element & 15, 8 | 9) {
            return None;
        }
        let at = (element >> 13) as usize + 2;
        let all: Vec<u16> = (at..self.0.contexts.len())
            .map(|i| self.context(i))
            .collect();
        let trie = Char16Trie::new(ZeroVec::alloc_from_slice(&all));
        Some((element & 15 == 8, trie))
    }
}

fn loaded<M: icu_provider::DataMarker>() -> DataPayload<M>
where
    Baked: DataProvider<M>,
{
    let found = Baked.load(icu_provider::DataRequest::default());
    found.expect("the crate holds its data").payload
}

fn parts(c: char) -> Vec<char> {
    let split = CanonicalDecompositionBorrowed::new();
    match split.decompose(c) {
        Decomposed::Default => vec![c],
        Decomposed::Singleton(a) => parts(a),
        Decomposed::Expansion(a, b) => [parts(a), parts(b)].concat(),
    }
}

fn simple(element: u32) -> Weight {
    let [first, second, third] = match (element as u8, element & 15) {
        (low, _) if low < SIMPLE => [
            element & 0xffff_0000,
            element & 0xff00,
            (element & 0xff) << 8,
        ],
        (_, 1) => return Weight::plain(element & 0xffff_ff00),
        _ => [0, element >> 16, element & 0xff00],
    };
    Weight {
        first,
        second: second as u16,
        third: third as u16 & THIRD as u16,
    }
}

fn stepped(row: u64, code: u32) -> u32 {
    let first = (row >> 32) as u32;
    let start = row as u32 >> 8;
    let (step, short) = (row as u32 & 0x7f, row & 0x80 != 0);
    let (low, count) = if short { (4, 251) } else { (2, 254) };
    let by = (code - start) * step + (first >> 8 & 0xff) - 2;
    let third = by % 254 + 2;
    let by = by / 254 + (first >> 16 & 0xff) - low;
    let second = by % count + low;
    ((first & 0xff00_0000) + ((by / count) << 24)) | (second << 16) | (third << 8)
}
