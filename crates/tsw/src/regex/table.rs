pub(crate) const CHARACTER_TABLE: &str = include_str!("characters.txt");

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};

    use super::super::set::{Set, cased};
    use super::super::tree::{of_chars, property_set};
    use super::CHARACTER_TABLE;

    const NAMES: &str = include_str!("names.txt");
    const HEAD: usize = 2;
    const GAIN: usize = 2;

    #[test]
    fn the_table_holds_what_the_names_mean() {
        let table = table();
        if std::env::var_os("TSW_BLESS").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/regex/characters.txt");
            std::fs::write(path, table).expect("the table is written");
            return;
        }
        assert!(
            table == CHARACTER_TABLE,
            "TSW_BLESS=1 cargo test -p tsw --lib writes characters.txt again"
        );
    }

    fn table() -> String {
        let mut out = String::new();
        record(&mut out, &moves(cased().iter().copied()));
        record(&mut out, &moves(folds().into_iter()));
        let mut before: Vec<Vec<u32>> = vec![];
        for line in NAMES.lines() {
            let (kind, names) = line.split_at(1);
            let name = names.split('|').nth(1).unwrap_or_default();
            let key = match kind {
                "g" => "gc=",
                "s" => "sc=",
                _ => "",
            };
            let set = property_set(&format!("{key}{name}")).unwrap_or_else(|| panic!("no {line}"));
            let all = edges(&set);
            let mut text = format!("{line}\n");
            write_set(&mut text, &all, &before);
            if kind == "s" {
                let wide = property_set(&format!("scx={name}")).expect("a script has both sets");
                write_set(&mut text, &apart(&all, &edges(&wide)), &[]);
            }
            record(&mut out, &text);
            before.push(all);
        }
        out
    }

    fn number(out: &mut String, n: u32) {
        let code = if n < 0xd800 { n } else { n + 0x800 };
        out.push(char::from_u32(code).expect("a number of the table is below the last character"));
    }

    fn record(out: &mut String, text: &str) {
        number(out, text.len() as u32);
        out.push_str(text);
    }

    fn write_set(out: &mut String, set: &[u32], before: &[Vec<u32>]) {
        let mut rest = set.to_vec();
        let mut bases = vec![];
        loop {
            let left = |b: &Vec<u32>| apart(&rest, b).len();
            let best = before.iter().enumerate().min_by_key(|(_, b)| left(b));
            let Some((i, base)) = best.filter(|(_, b)| left(b) + GAIN < rest.len()) else {
                break;
            };
            rest = apart(&rest, base);
            bases.push((HEAD + i) as u32);
        }
        number(out, bases.len() as u32);
        for base in bases {
            number(out, base);
        }
        number(out, rest.len() as u32);
        let mut last = 0;
        for edge in rest {
            number(out, edge - last);
            last = edge;
        }
    }

    fn edges(set: &Set) -> Vec<u32> {
        let ranges = set.ranges().iter();
        let all = ranges.flat_map(|(lo, hi)| [*lo, hi + 1]);
        all.filter(|edge| *edge <= u32::from(char::MAX)).collect()
    }

    fn apart(a: &[u32], b: &[u32]) -> Vec<u32> {
        let (mut i, mut j) = (0, 0);
        let mut out = vec![];
        while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
            if x != y {
                out.push(*x.min(y));
            }
            i += usize::from(x <= y);
            j += usize::from(y <= x);
        }
        out.extend(a[i..].iter().chain(&b[j..]));
        out
    }

    fn folds() -> Vec<(u32, u32)> {
        let changing = ["Changes_When_Casemapped", "Cased"].map(property_set);
        let all = changing.iter().flatten().flat_map(Set::ranges);
        let mut out = HashMap::new();
        for c in all
            .flat_map(|(lo, hi)| *lo..=*hi)
            .filter_map(char::from_u32)
        {
            let mut class = ClassUnicode::new([ClassUnicodeRange::new(c, c)]);
            class.case_fold_simple();
            let first = of_chars(&class).ranges()[0].0;
            if first != u32::from(c) {
                out.insert(u32::from(c), first);
            }
        }
        let mut out: Vec<(u32, u32)> = out.into_iter().collect();
        out.sort_unstable();
        out
    }

    fn moves(all: impl Iterator<Item = (u32, u32)>) -> String {
        let mut runs: Vec<(u32, u32, u32, i64)> = vec![];
        for (c, to) in all {
            let by = i64::from(to) - i64::from(c);
            match runs.last_mut() {
                Some((from, count, step, same)) if *same == by && *count == 1 && c - *from <= 2 => {
                    *step = c - *from;
                    *count = 2;
                }
                Some((from, count, step, same)) if *same == by && c == *from + *count * *step => {
                    *count += 1;
                }
                _ => runs.push((c, 1, 1, by)),
            }
        }
        let mut out = String::new();
        number(&mut out, runs.len() as u32);
        let mut last = 0;
        for (from, count, step, by) in runs {
            number(&mut out, from - last);
            number(&mut out, count);
            number(&mut out, step);
            let turned = if by < 0 { (-by - 1) * 2 + 1 } else { by * 2 };
            number(&mut out, turned as u32);
            last = from;
        }
        out
    }
}
