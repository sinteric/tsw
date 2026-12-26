use std::sync::OnceLock;

const LAST: u32 = 0x10_ffff;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Set {
    ranges: Vec<(u32, u32)>,
}

impl Set {
    pub(crate) fn of(mut ranges: Vec<(u32, u32)>) -> Set {
        ranges.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
        for (lo, hi) in ranges {
            match out.last_mut() {
                Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
                _ => out.push((lo, hi)),
            }
        }
        Set { ranges: out }
    }

    pub(crate) fn one(c: u32) -> Set {
        Set::of(vec![(c, c)])
    }

    pub(crate) fn all() -> Set {
        Set::of(vec![(0, LAST)])
    }

    pub(crate) fn digits() -> Set {
        Set::of(vec![(0x30, 0x39)])
    }

    pub(crate) fn words() -> Set {
        Set::of(vec![(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)])
    }

    pub(crate) fn folded_words() -> Set {
        Set::words().or(&Set::of(vec![(0x17f, 0x17f), (0x212a, 0x212a)]))
    }

    pub(crate) fn line_ends() -> Set {
        Set::of(vec![(0xa, 0xa), (0xd, 0xd), (0x2028, 0x2029)])
    }

    pub(crate) fn spaces() -> Set {
        Set::of(vec![
            (0x9, 0xd),
            (0x20, 0x20),
            (0xa0, 0xa0),
            (0x1680, 0x1680),
            (0x2000, 0x200a),
            (0x2028, 0x2029),
            (0x202f, 0x202f),
            (0x205f, 0x205f),
            (0x3000, 0x3000),
            (0xfeff, 0xfeff),
        ])
    }

    pub(crate) fn ranges(&self) -> &[(u32, u32)] {
        &self.ranges
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub(crate) fn or(&self, other: &Set) -> Set {
        Set::of(self.ranges.iter().chain(&other.ranges).copied().collect())
    }

    pub(crate) fn not(&self) -> Set {
        let mut out = vec![];
        let mut from = 0;
        for (lo, hi) in &self.ranges {
            if from < *lo {
                out.push((from, lo - 1));
            }
            from = hi + 1;
        }
        if from <= LAST {
            out.push((from, LAST));
        }
        Set { ranges: out }
    }

    pub(crate) fn meets(&self, other: &Set) -> bool {
        let (mut a, mut b) = (0, 0);
        while let (Some(x), Some(y)) = (self.ranges.get(a), other.ranges.get(b)) {
            if x.0 <= y.1 && y.0 <= x.1 {
                return true;
            }
            if x.1 < y.1 {
                a += 1;
            } else {
                b += 1;
            }
        }
        false
    }

    pub(crate) fn holds(&self, c: u32) -> bool {
        let at = self.ranges.partition_point(|r| r.1 < c);
        self.ranges.get(at).is_some_and(|r| r.0 <= c)
    }

    pub(crate) fn ascii(&self) -> u128 {
        let bits =
            |(lo, hi): &(u32, u32)| (*lo..=(*hi).min(0x7f)).fold(0u128, |bits, c| bits | 1 << c);
        self.ranges.iter().map(bits).fold(0, |a, b| a | b)
    }

    pub(crate) fn beyond_ascii(&self) -> Beyond {
        let rest: Vec<(u32, u32)> = self
            .ranges
            .iter()
            .filter(|r| r.1 > 0x7f)
            .map(|r| (r.0.max(0x80), r.1))
            .collect();
        match rest.as_slice() {
            [] => Beyond::None,
            [(0x80, LAST)] => Beyond::All,
            _ => Beyond::Some(rest),
        }
    }

    pub(crate) fn any_case(&self) -> Set {
        if self.ranges.last().is_none_or(|r| r.1 <= 0x7f) {
            return self.any_ascii_case();
        }
        let mut wanted: Vec<u32> = vec![];
        for (c, upper) in cased() {
            if self.holds(*c) {
                wanted.push(*upper);
            }
        }
        wanted.sort_unstable();
        let mut ranges = self.ranges.clone();
        for (c, upper) in cased() {
            if self.holds(*upper) || wanted.binary_search(upper).is_ok() {
                ranges.push((*c, *c));
            }
        }
        ranges.extend(wanted.iter().map(|c| (*c, *c)));
        Set::of(ranges)
    }
}

impl Set {
    fn any_ascii_case(&self) -> Set {
        let letters = |lo: u32, turn: fn(u32) -> u32| {
            let held = (lo..lo + 26).filter(|c| self.holds(*c));
            held.map(move |c| (turn(c), turn(c)))
        };
        let more = letters(0x41, |c| c + 0x20).chain(letters(0x61, |c| c - 0x20));
        Set::of(self.ranges.iter().copied().chain(more).collect())
    }
}

pub(crate) enum Beyond {
    None,
    All,
    Some(Vec<(u32, u32)>),
}

fn upper(c: char) -> Option<u32> {
    let mut all = c.to_uppercase();
    let up = all.next()?;
    let single = all.next().is_none() && up != c;
    let kept = u32::from(up) <= 0xffff && (c.is_ascii() || !up.is_ascii());
    (single && kept).then_some(u32::from(up))
}

pub(crate) fn cased() -> &'static [(u32, u32)] {
    static CASED: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    CASED.get_or_init(|| {
        ('\0'..='\u{ffff}')
            .filter_map(|c| Some((u32::from(c), upper(c)?)))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_join_and_turn_round() {
        let s = Set::of(vec![(5, 9), (1, 2), (3, 3), (8, 12)]);
        assert_eq!(s.ranges(), [(1, 3), (5, 12)]);
        assert_eq!(s.not().not(), s);
        assert_eq!(Set::all().not(), Set::default());
        assert!(s.meets(&Set::one(12)) && !s.meets(&Set::one(4)));
    }

    #[test]
    fn both_cases_of_a_letter() {
        let k = Set::one(u32::from('k')).any_case();
        assert_eq!(k.ranges(), [(0x4b, 0x4b), (0x6b, 0x6b)]);
        let sigma = Set::one(u32::from('ς')).any_case();
        assert_eq!(sigma.ranges(), [(0x3a3, 0x3a3), (0x3c2, 0x3c3)]);
        let sharp = Set::one(u32::from('ß')).any_case();
        assert_eq!(sharp.ranges(), [(0xdf, 0xdf)]);
    }
}
