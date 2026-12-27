use std::collections::{BTreeMap, BTreeSet, HashMap};

use source::{Source, Weight};

mod source;

const LISTED: u32 = 0x9000;
const HANGUL: u16 = 0xfffe;
const HAN: u16 = 0xffff;
const TOPS: usize = 544;
const PAIRS: usize = 588;
const SECOND: u32 = 1;
const THIRD: u32 = 2;
const LAST: u32 = 1 << 14;
const MORE: u32 = 1 << 15;
const FOLLOWS: u32 = 1 << 16;
const JOINS: u32 = 1 << 17;
const ENDS_OPEN: u32 = 1 << 18;
const SPLITS: u32 = 1 << 19;
const JOINS_MARKS: u32 = 1 << 20;
const PAST_HAN: u32 = 0x7fff_0000;
const CELLS: usize = 16;
const GROUP: usize = 64;

pub fn order_table() -> Vec<u8> {
    let source = Source::read();
    let mut table = Table::new(&source);
    table.pairs();
    table.keys();
    let cells = table.cells();
    table.lookup(&cells);
    table.words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

struct Table<'a> {
    source: &'a Source,
    words: Vec<u32>,
    firsts: BTreeMap<u32, u32>,
    seconds: BTreeMap<u16, u32>,
    thirds: BTreeMap<u16, u32>,
    followers: BTreeSet<char>,
    keys: BTreeMap<u32, u32>,
    placed: HashMap<Vec<u32>, usize>,
}

fn ranks<T: Ord>(all: impl Iterator<Item = T>, from: u32) -> BTreeMap<T, u32> {
    let all: BTreeSet<T> = all.collect();
    all.into_iter().zip(from..).collect()
}

impl<'a> Table<'a> {
    fn new(source: &'a Source) -> Self {
        let han: BTreeMap<u32, char> = source.han.iter().map(|(c, first)| (*first, *c)).collect();
        let from = *han.keys().next().expect("there are Han characters");
        let all: Vec<Weight> = source
            .alone
            .values()
            .chain(source.joined.values())
            .flatten()
            .copied()
            .collect();
        let past = all.iter().map(|w| w.first).filter(|w| *w >= from);
        let past: BTreeSet<u32> = past.filter(|w| !han.contains_key(w)).collect();
        let listed = source.parts.values().flat_map(|p| source.weights(p));
        let listed = all.iter().copied().chain(listed).map(|w| w.first);
        let listed = listed.filter_map(|w| Some((w, han_key(*han.get(&w)?))));
        let past = past.into_iter().zip(PAST_HAN..);
        let table = Self {
            source,
            words: vec![0; TOPS],
            firsts: ranks(all.iter().map(|w| w.first).filter(|w| *w < from), 0),
            seconds: ranks(all.iter().map(|w| w.second), 0),
            thirds: ranks(all.iter().map(|w| w.third), 0),
            followers: source
                .joined
                .keys()
                .flat_map(|k| k[1..].iter().copied())
                .collect(),
            keys: listed.chain(past).collect(),
            placed: HashMap::new(),
        };
        let plain = Weight::plain(0);
        assert_eq!(
            table.seconds[&plain.second], SECOND,
            "the usual second rank"
        );
        assert_eq!(table.thirds[&plain.third], THIRD, "the usual third rank");
        assert!(
            table.firsts.len() < LISTED as usize,
            "the ranks leave room for the listed ones"
        );
        assert!(
            table.seconds.len() <= 1 << 9,
            "nine bits hold a second rank"
        );
        assert!(table.thirds.len() <= 1 << 5, "five bits hold a third rank");
        table
    }

    fn word(&self, w: Weight, last: bool) -> u32 {
        let first = match self.firsts.get(&w.first) {
            Some(rank) => *rank,
            None => LISTED + self.keys[&w.first],
        };
        let last = if last { LAST } else { 0 };
        first << 16 | last | self.seconds[&w.second] << 5 | self.thirds[&w.third]
    }

    fn weights(&self, all: &[Weight]) -> Vec<u32> {
        let last = all.len() - 1;
        let all = all.iter().enumerate();
        all.map(|(i, w)| self.word(*w, i == last)).collect()
    }

    fn pairs(&mut self) {
        for vowel in '\u{1161}'..='\u{1175}' {
            let vowel = self.source.alone[&vowel][0];
            let alone = self.word(vowel, true);
            self.words.extend([alone, 0]);
            for last in '\u{11a8}'..='\u{11c2}' {
                let last = self.source.alone[&last][0];
                let both = self.weights(&[vowel, last]);
                self.words.extend(both);
            }
        }
        assert_eq!(self.words.len(), TOPS + PAIRS * 2, "two words for each end");
    }

    fn keys(&mut self) {
        for key in self.keys.values_mut() {
            let at = self.words.len() as u32;
            self.words.push(std::mem::replace(key, at));
        }
    }

    fn place(&mut self, entry: Vec<u32>, skip: usize) -> usize {
        let at = self.words.len();
        let found = self.placed.entry(entry);
        let from = *found.or_insert_with_key(|entry| {
            self.words.extend(entry);
            at
        });
        from + skip
    }

    fn follows(&self, c: char) -> bool {
        self.source.mark(c) > 0 || self.followers.contains(&c)
    }

    fn entry(&mut self, c: char, weights: &[Weight]) -> usize {
        let parts = self.source.parts.get(&c);
        let alone = [c];
        let text = parts.map_or(&alone[..], Vec::as_slice);
        let marks = [text[0], text[text.len() - 1]].map(|c| u32::from(self.source.mark(c)));
        let mut info = marks[0] | marks[1] << 8;
        if self.follows(text[0]) {
            info |= FOLLOWS;
        }
        let joins = |c: &char| self.joins(&[*c]).next().is_some();
        let cares = |c: &char| self.follows(*c) || joins(c);
        let parts = parts.filter(|parts| parts.iter().any(cares));
        if let Some(parts) = &parts {
            let open = parts.iter().any(joins);
            info |= SPLITS | if open { ENDS_OPEN } else { 0 };
        }
        self.sequence(text, weights, info, parts.map(Vec::as_slice))
    }

    fn joins(&self, text: &[char]) -> impl Iterator<Item = (char, &'a Vec<Weight>)> {
        let from = text.to_vec();
        let all = self.source.joined.range(from.clone()..);
        all.take_while(move |(k, _)| k.starts_with(&from))
            .filter({
                let size = text.len() + 1;
                move |(k, _)| k.len() == size
            })
            .map(|(k, weights)| (k[k.len() - 1], weights))
    }

    fn sequence(
        &mut self,
        text: &[char],
        weights: &[Weight],
        mut info: u32,
        parts: Option<&[char]>,
    ) -> usize {
        let mut after = vec![];
        if let Some(parts) = parts {
            let last = parts.len() - 1;
            let ends = |i| if i == last { 1 << 31 } else { 0 };
            after.extend(
                parts
                    .iter()
                    .enumerate()
                    .map(|(i, c)| u32::from(*c) | ends(i)),
            );
        } else {
            let next: Vec<(char, &Vec<Weight>)> = self.joins(text).collect();
            if !next.is_empty() {
                info |= JOINS;
                after.push(next.len() as u32);
            }
            for (c, weights) in next {
                if self.source.mark(c) > 0 {
                    info |= JOINS_MARKS;
                }
                let whole = [text, &[c]].concat();
                let trail = u32::from(self.source.mark(c)) << 8;
                let to = self.sequence(&whole, weights, trail, None);
                after.extend([u32::from(c), to as u32]);
            }
        }
        let mut words = self.weights(weights);
        if info & !0xffff == 0 && info & 0xff == 0 {
            return self.place(words, 0);
        }
        words[0] |= MORE;
        words.insert(0, info);
        words.extend(after);
        self.place(words, 1)
    }

    fn cells(&mut self) -> Vec<(u16, bool)> {
        let mut cells = vec![(0, false); char::MAX as usize + 1];
        let source = self.source;
        for c in source.han.keys() {
            cells[*c as usize].0 = HAN;
        }
        cells['\u{ac00}' as usize..='\u{d7a3}' as usize].fill((HANGUL, false));
        for (c, weights) in &source.alone {
            let joins = self.joins(&[*c]).next().is_some();
            let plain = weights.len() == 1 && weights[0].is_plain() && !joins;
            let rank = self.firsts.get(&weights[0].first);
            cells[*c as usize] = match rank {
                Some(rank) if plain && !self.follows(*c) => (*rank as u16, true),
                _ => (self.cell(*c, weights), false),
            };
        }
        for (c, parts) in &source.parts {
            let weights = source.weights(parts);
            cells[*c as usize].0 = self.cell(*c, &weights);
        }
        cells
    }

    fn cell(&mut self, c: char, weights: &[Weight]) -> u16 {
        let at = LISTED as usize + self.entry(c, weights);
        let cell = u16::try_from(at).expect("the entries are within reach of a cell");
        assert!(cell < HANGUL, "the last cells have a meaning of their own");
        cell
    }

    fn lookup(&mut self, cells: &[(u16, bool)]) {
        self.words
            .resize(self.words.len().next_multiple_of(CELLS / 2), 0);
        let mut blocks: HashMap<Vec<u16>, u32> = HashMap::new();
        let mut index = vec![];
        for block in cells.chunks(CELLS) {
            let ranks = block.iter().enumerate().filter(|(_, (_, plain))| *plain);
            let by = ranks.map(|(i, (cell, _))| u32::from(*cell).saturating_sub(i as u32 + 1));
            let by = by.min().unwrap_or(0);
            let moved = |(cell, plain): &(u16, bool)| if *plain { cell - by as u16 } else { *cell };
            let block: Vec<u16> = block.iter().map(moved).collect();
            let at = *blocks.entry(block).or_insert_with_key(|block| {
                let at = self.words.len() * 2 / CELLS;
                self.words.extend(halves(block));
                at as u32
            });
            index.push(by << 16 | at);
        }
        self.words
            .resize(self.words.len().next_multiple_of(GROUP), 0);
        let mut groups: HashMap<&[u32], u16> = HashMap::new();
        let mut tops = vec![];
        for group in index.chunks(GROUP) {
            let at = *groups.entry(group).or_insert_with(|| {
                let at = self.words.len() / GROUP;
                self.words.extend(group);
                at as u16
            });
            tops.push(at);
        }
        self.words.splice(..TOPS, halves(&tops));
    }
}

fn halves(all: &[u16]) -> impl Iterator<Item = u32> {
    let pairs = all.chunks(2);
    pairs.map(|p| u32::from(p[0]) | u32::from(p[1]) << 16)
}

fn han_key(c: char) -> u32 {
    let code = u32::from(c);
    match code {
        0x3400..=0x4dbf => code + 0x20000,
        _ => code + 0x10000,
    }
}
