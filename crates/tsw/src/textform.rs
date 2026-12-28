use std::sync::Arc;

use crate::wit::text_ts;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hole {
    Text,
    Number,
    Whole,
}

const OF_NUMBERS: [&str; 3] = ["NaN", "Infinity", "-Infinity"];
const START: u16 = 1;
const DONE: u16 = 1 << 2 | 1 << 3 | 1 << 5 | 1 << 8;

fn step(states: u16, byte: u8, hole: Hole) -> u16 {
    let has = |state: u16| states >> state & 1 == 1;
    let to = |on: bool, state: u16| u16::from(on) << state;
    let number = hole == Hole::Number;
    match byte {
        b'-' => to(has(0), 1) | to(has(6), 7),
        b'+' if number => to(has(0), 1) | to(has(6), 7),
        b'0'..=b'9' => {
            to(has(0) || has(1) || has(2), 2)
                | to(has(3) || has(4) || has(5), 5)
                | to(has(6) || has(7) || has(8), 8)
        }
        b'.' if number => to(has(2), 3) | to(has(0) || has(1), 4),
        b'e' | b'E' if number => to(has(2) || has(3) || has(5), 6),
        _ => 0,
    }
}

impl Hole {
    pub(crate) const ALL: [Hole; 3] = [Hole::Text, Hole::Number, Hole::Whole];

    fn name(self) -> &'static str {
        match self {
            Hole::Text => "string",
            Hole::Number => "number",
            Hole::Whole => "i64",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Hole> {
        Hole::ALL.into_iter().find(|h| h.name() == name)
    }

    fn ends(self, text: &str, starts: &[usize]) -> Vec<usize> {
        let first = starts.first().copied().unwrap_or(text.len() + 1);
        if self == Hole::Text {
            let ends = first..=text.len();
            return ends.filter(|e| text.is_char_boundary(*e)).collect();
        }
        let mut ends = vec![];
        let mut starts = starts.iter().peekable();
        let mut states = 0;
        for at in first..=text.len() {
            if starts.next_if(|s| **s == at).is_some() {
                states |= START;
                if self == Hole::Number {
                    let words = OF_NUMBERS.iter().filter(|w| text[at..].starts_with(**w));
                    ends.extend(words.map(|w| at + w.len()));
                }
            }
            if states & DONE != 0 {
                ends.push(at);
            }
            let next = text.as_bytes().get(at);
            states = next.map_or(0, |b| step(states, *b, self));
        }
        ends.sort_unstable();
        ends
    }

    fn takes_written(self, text: &str) -> bool {
        let whole = |hole: Hole| hole.ends(text, &[0]).contains(&text.len());
        match self {
            Hole::Text => true,
            Hole::Number => whole(self) && text.parse().is_ok_and(f64::is_finite),
            Hole::Whole => whole(self) && text.parse::<i64>().is_ok(),
        }
    }

    fn takes(self, from: &TextForm) -> bool {
        match &from.holes[..] {
            _ if self == Hole::Text => true,
            [] => self.takes_written(&from.texts[0]),
            [one] if from.texts.iter().all(|t| t.is_empty()) => {
                *one == self || *one == Hole::Whole && self == Hole::Number
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextForm {
    pub(crate) texts: Vec<Arc<str>>,
    pub(crate) holes: Vec<Hole>,
}

impl From<&str> for TextForm {
    fn from(text: &str) -> TextForm {
        TextForm {
            texts: vec![text.into()],
            holes: vec![],
        }
    }
}

impl From<Hole> for TextForm {
    fn from(hole: Hole) -> TextForm {
        TextForm {
            texts: vec!["".into(); 2],
            holes: vec![hole],
        }
    }
}

struct Places<'a> {
    from: &'a TextForm,
    end: &'a str,
    seg: usize,
    pos: usize,
}

impl Places<'_> {
    fn text(&self, i: usize) -> &str {
        match i + 1 == self.from.texts.len() {
            true => self.end,
            false => &self.from.texts[i],
        }
    }

    fn find(&self, delim: &str) -> Option<(usize, usize)> {
        let mut at = self.pos;
        for seg in self.seg..self.from.texts.len() {
            if let Some(found) = self.text(seg)[at..].find(delim) {
                return Some((seg, at + found));
            }
            at = 0;
        }
        None
    }

    fn one_more(&self) -> Option<(usize, usize)> {
        let left = &self.text(self.seg)[self.pos..];
        match left.chars().next() {
            Some(c) => Some((self.seg, self.pos + c.len_utf8())),
            None if self.seg + 1 < self.from.texts.len() => Some((self.seg + 1, 0)),
            None => None,
        }
    }

    fn up_to(&mut self, (seg, pos): (usize, usize)) -> TextForm {
        let part = if seg == self.seg {
            TextForm::from(&self.text(seg)[self.pos..pos])
        } else {
            let mut texts = vec![self.text(self.seg)[self.pos..].into()];
            texts.extend((self.seg + 1..seg).map(|i| self.text(i).into()));
            texts.push(self.text(seg)[..pos].into());
            TextForm {
                texts,
                holes: self.from.holes[self.seg..seg].to_vec(),
            }
        };
        (self.seg, self.pos) = (seg, pos);
        part
    }
}

impl TextForm {
    #[must_use]
    pub fn then(mut self, next: &TextForm) -> TextForm {
        let last = self.texts.pop().expect("a form starts with a text");
        let mut texts = next.texts.iter();
        let first = texts.next().expect("a form starts with a text");
        self.texts.push(format!("{last}{first}").into());
        self.texts.extend(texts.cloned());
        self.holes.extend(&next.holes);
        self
    }

    pub fn parts(&self) -> (&str, impl ExactSizeIterator<Item = (Hole, &str)>) {
        let after = self.texts[1..].iter().map(|t| &**t);
        (&self.texts[0], self.holes.iter().copied().zip(after))
    }

    pub fn literal(&self) -> Option<&str> {
        self.holes.is_empty().then(|| &*self.texts[0])
    }

    pub fn has(&self, text: &str) -> bool {
        let (start, more) = self.parts();
        if !text.starts_with(start) {
            return false;
        }
        let mut at = vec![start.len()];
        for (hole, after) in more {
            let ends = hole.ends(text, &at).into_iter();
            let ends = ends.filter(|e| text[*e..].starts_with(after));
            at = ends.map(|e| e + after.len()).collect();
        }
        at.contains(&text.len())
    }

    pub(crate) fn takes(&self, from: &TextForm) -> bool {
        self == from || self.parted(from).is_some_and(|all| self.each_fits(&all))
    }

    fn each_fits(&self, parts: &[TextForm]) -> bool {
        self.holes.iter().zip(parts).all(|(h, part)| h.takes(part))
    }

    fn parted(&self, from: &TextForm) -> Option<Vec<TextForm>> {
        let (start, more) = self.parts();
        let end = self.texts.last().filter(|_| more.len() > 0)?;
        let (first, last) = (from.texts.first()?, from.texts.last()?);
        let short = from.holes.is_empty() && first.len() < start.len() + end.len();
        if short || !first.starts_with(start) {
            return None;
        }
        let mut at = Places {
            from,
            end: last.strip_suffix(&**end)?,
            seg: 0,
            pos: start.len(),
        };
        let mut parts = vec![];
        for delim in &self.texts[1..self.texts.len() - 1] {
            let to = match &**delim {
                "" => at.one_more()?,
                delim => at.find(delim)?,
            };
            parts.push(at.up_to(to));
            at.pos += delim.len();
        }
        let last = from.texts.len() - 1;
        parts.push(at.up_to((last, at.end.len())));
        Some(parts)
    }

    pub(crate) fn any_text(&self) -> bool {
        let only = |h: &Hole| *h == Hole::Text;
        let some = !self.holes.is_empty() && self.holes.iter().all(only);
        some && self.texts.iter().all(|t| t.is_empty())
    }

    pub fn ts(&self) -> String {
        if let Some(text) = self.literal() {
            return text_ts(text);
        }
        let quoted = |t: &str| {
            let plain = text_ts(t);
            let inside = plain[1..plain.len() - 1].replace("\\\"", "\"");
            inside.replace('`', "\\`").replace("${", "\\${")
        };
        let (start, more) = self.parts();
        let more = more.map(|(h, after)| format!("${{{}}}{}", h.name(), quoted(after)));
        format!("`{}{}`", quoted(start), more.collect::<String>())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextForms(Arc<[TextForm]>);

impl TextForms {
    pub fn new(forms: impl IntoIterator<Item = TextForm>) -> Option<TextForms> {
        let all = TextForms::listed(forms);
        let mut open = all.0.iter().filter(|f| f.literal().is_none()).peekable();
        let any = open.peek().is_some() && !open.any(TextForm::any_text);
        any.then_some(all)
    }

    pub(crate) fn listed(forms: impl IntoIterator<Item = TextForm>) -> TextForms {
        let mut all: Vec<TextForm> = forms.into_iter().collect();
        all.sort_unstable();
        all.dedup();
        let (open, texts): (Vec<_>, Vec<_>) = all.into_iter().partition(|f| f.literal().is_none());
        let own = |t: &TextForm| !open.iter().any(|f| f.takes(t));
        let mut texts = texts;
        texts.retain(own);
        TextForms(texts.into_iter().chain(open).collect())
    }

    pub fn forms(&self) -> &[TextForm] {
        &self.0
    }

    pub fn has(&self, text: &str) -> bool {
        self.0.iter().any(|f| f.has(text))
    }

    pub(crate) fn ts(&self) -> String {
        let all: Vec<String> = self.0.iter().map(TextForm::ts).collect();
        all.join(" | ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(parts: &[Result<&str, Hole>]) -> TextForm {
        let part = |p: &Result<&str, Hole>| match p {
            Ok(text) => TextForm::from(*text),
            Err(hole) => TextForm::from(*hole),
        };
        let start = TextForm::from("");
        parts.iter().fold(start, |all, p| all.then(&part(p)))
    }

    #[test]
    fn a_text_has_a_form_when_some_cut_of_it_fits() {
        let month = form(&[Err(Hole::Number), Ok("-"), Err(Hole::Number)]);
        for text in ["2024-1.0", "1.5e-3-2", "-1--2", "NaN-+.5", "1.-1"] {
            assert!(month.has(text), "{text}");
        }
        for text in [
            "2024", "2024-", "-", "A-1", " 1-2", "1-2 ", "1_0-1", "0X1-1", ".",
        ] {
            assert!(!month.has(text), "{text}");
        }
        let two = form(&[Err(Hole::Text), Ok("가"), Err(Hole::Whole)]);
        assert!(two.has("가가-12") && two.has("가0") && !two.has("가1.5"));
    }

    #[test]
    fn a_written_text_is_cut_at_the_first_place() {
        let month = form(&[Err(Hole::Number), Ok("-"), Err(Hole::Number)]);
        assert!(month.takes(&"2024-1.0".into()));
        for text in ["-1-2", "NaN-1", "1E999-1", "1-2-+3"] {
            assert!(!month.takes(&text.into()), "{text}");
        }
        let pair = form(&[Err(Hole::Text), Err(Hole::Number)]);
        assert!(pair.takes(&"a12".into()) && !pair.takes(&"ab12".into()));
        assert!(!pair.takes(&"".into()));
    }

    #[test]
    fn one_form_goes_into_a_wider_one() {
        use Hole::{Number, Text, Whole};
        let row = form(&[Ok("row-"), Err(Whole)]);
        assert!(form(&[Ok("row-"), Err(Number)]).takes(&row));
        assert!(form(&[Err(Text), Ok("-"), Err(Text)]).takes(&row));
        assert!(form(&[Ok("r"), Err(Text)]).takes(&row));
        assert!(!form(&[Ok("row-"), Err(Text), Ok("!")]).takes(&row));
        assert!(!row.takes(&form(&[Ok("row-"), Err(Number)])));
        assert!(!row.takes(&form(&[Ok("row-"), Err(Whole), Err(Whole)])));
        assert!(row.may_be(&form(&[Err(Text), Ok("7")])));
        assert!(!row.may_be(&form(&[Ok("col-"), Err(Text)])));
    }

    #[test]
    fn a_form_is_written_as_a_template() {
        let form = form(&[Ok("a`${\"\n"), Err(Hole::Whole), Ok("\\")]);
        assert_eq!(form.ts(), "`a\\`\\${\"\\n${i64}\\\\`");
    }
}
