use std::sync::Arc;

use crate::textform::{Hole, TextForm, TextForms};

const MOST_IN_PART: usize = 2000;

impl TextForm {
    pub(crate) fn may_be(&self, other: &TextForm) -> bool {
        match (self.literal(), other.literal()) {
            (Some(a), Some(b)) => a == b,
            (None, Some(text)) => self.has(text),
            (Some(text), None) => other.has(text),
            (None, None) => {
                let ends = |f: &TextForm| {
                    let last = f.texts.last().cloned();
                    (Arc::clone(&f.texts[0]), last.unwrap_or_default())
                };
                let ((a, b), (c, d)) = (ends(self), ends(other));
                let start = a.starts_with(&*c) || c.starts_with(&*a);
                start && (b.ends_with(&*d) || d.ends_with(&*b))
            }
        }
    }

    pub(crate) fn compares(&self, other: &TextForm) -> bool {
        match (self.literal(), other.literal()) {
            (None, None) => self.may_be(other),
            _ => self.takes(other) || other.takes(self),
        }
    }

    fn weight(&self) -> usize {
        let hole = |h: &Hole| match h {
            Hole::Text => 10,
            Hole::Number => 100,
            Hole::Whole => 20,
        };
        let texts = self.texts.iter().map(|t| t.len()).sum::<usize>();
        5 + texts + self.holes.iter().map(hole).sum::<usize>()
    }

    pub(crate) fn too_long(&self) -> bool {
        self.weight() > MOST_IN_PART
    }
}

impl TextForms {
    pub(crate) fn all_open(&self) -> bool {
        self.forms().iter().all(|f| f.literal().is_none())
    }

    pub(crate) fn in_parts(&self) -> impl Iterator<Item = &[TextForm]> {
        let mut left = self.forms();
        std::iter::from_fn(move || {
            let mut sum = 0;
            let small = |f: &&TextForm| {
                sum += f.weight();
                sum <= MOST_IN_PART
            };
            let count = left.iter().take_while(small).count();
            let (part, rest) = left.split_at(count);
            left = rest;
            (count > 0).then_some(part)
        })
    }

    pub(crate) fn takes(&self, from: &TextForm) -> bool {
        self.forms().iter().any(|f| f.takes(from))
    }
}
