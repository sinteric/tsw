use oxc_span::Span;

use crate::CompileError;

use super::Check;

pub(crate) const MAY_BE_NULL: &str = "index-is-nullable";
pub(crate) const NOT_NULL: &str = "template-not-null";
const OF_NULL: [&str; 2] = [MAY_BE_NULL, NOT_NULL];

pub(crate) struct Doubt {
    test: Span,
    until: Option<u32>,
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

impl Check<'_> {
    pub(crate) fn doubt(&mut self, test: Span) {
        self.doubts.push(Doubt { test, until: None });
    }

    pub(crate) fn doubt_until(&mut self, first: usize, end: u32) {
        for d in &mut self.doubts[first..] {
            d.until.get_or_insert(end);
        }
    }

    pub(crate) fn drop_echoes(&mut self) {
        self.diags.sort_by_key(|e| e.col);
        let faulty = |e: &CompileError| self.lent_to_faulty(e);
        let causes = !self.diags.iter().all(faulty);
        let mut kept = vec![];
        for e in std::mem::take(&mut self.diags) {
            if !self.is_echo(&e, &kept) && !(causes && self.lent_to_faulty(&e)) {
                kept.push(e);
            }
        }
        self.diags = kept;
    }

    fn is_echo(&self, e: &CompileError, kept: &[CompileError]) -> bool {
        let at = (e.col - 1) as u32;
        let own = self.src.get(e.col - 1..).unwrap_or("");
        let name = own.split(|c| !is_name(c)).next().unwrap_or("");
        let causes = |d: &Doubt| {
            let after = d.test.end <= at && d.until.is_some_and(|end| at < end);
            let mut words = self.text(d.test).split(|c| !is_name(c));
            let wrong = |k: &CompileError| d.test.contains_inclusive(Span::empty(k.col as u32 - 1));
            after && words.any(|w| w == name) && kept.iter().any(wrong)
        };
        e.rule.is_some_and(|rule| OF_NULL.contains(&rule))
            && !name.is_empty()
            && self.doubts.iter().any(causes)
    }
}
