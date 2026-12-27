use std::ops::Range;

const FIRST: u32 = 0xfdd0;
const BASE: usize = 32;

fn digit(c: char) -> Option<usize> {
    let n = u32::from(c).checked_sub(FIRST)? as usize;
    (n < BASE).then_some(n)
}

fn is_digit(c: char) -> bool {
    digit(c).is_some()
}

pub(super) fn sealed(name: &str, file: usize) -> String {
    let mut out = name.to_owned();
    let mut rest = file;
    loop {
        out.extend(char::from_u32(FIRST + (rest % BASE) as u32));
        rest /= BASE;
        if rest == 0 {
            return out;
        }
    }
}

pub(crate) fn unsealed(name: &str) -> String {
    name.replace(is_digit, "")
}

pub(crate) fn file_mark(name: &str) -> String {
    name.chars().filter(|c| is_digit(*c)).collect()
}

pub(super) struct Sealed {
    pub(super) at: Range<usize>,
    pub(super) file: usize,
    pub(super) name: String,
}

pub(super) fn seals(text: &str) -> Vec<Sealed> {
    let mut out = vec![];
    let mut from = 0;
    while let Some(p) = text[from..].find(is_digit) {
        let mark = from + p;
        let len = text[mark..].find(|c| !is_digit(c));
        from = len.map_or(text.len(), |n| mark + n);
        let digits = text[mark..from].chars().rev().filter_map(digit);
        let file = digits.fold(0, |n, d| n * BASE + d);
        let name = text[..mark].rfind(|c: char| !c.is_alphanumeric() && c != '_' && c != '$');
        let start = name.map_or(0, |i| {
            i + text[i..].chars().next().map_or(1, char::len_utf8)
        });
        out.push(Sealed {
            at: start..from,
            file,
            name: text[start..mark].to_owned(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{sealed, seals, unsealed};

    #[test]
    fn a_name_keeps_its_file() {
        for file in [0, 1, 31, 32, 1023, 1024, 70_000] {
            let text = format!("`List<{}>` or `x`", sealed("Row_$1", file));
            let found = seals(&text);
            assert_eq!(found.len(), 1, "one name in {text}");
            assert_eq!((found[0].file, found[0].name.as_str()), (file, "Row_$1"));
            assert_eq!(found[0].at.start, 6, "where the name starts");
            assert_eq!(unsealed(&text), "`List<Row_$1>` or `x`");
        }
    }
}
