use oxc_span::Span;

use crate::types::Ty;

use super::Check;

type Cases = Vec<(usize, Span)>;

impl Check<'_> {
    pub(super) fn split_apart(&mut self, all: Cases) -> Cases {
        let Some(tag) = self.wide_tag(&all) else {
            return all;
        };
        let mut out = vec![];
        for (st, span) in all {
            let names = self.tag_names(st, &tag);
            if names.len() == 1 {
                out.push((st, span));
                continue;
            }
            let shown = self.variants.remove(&st);
            for name in &names {
                let part = self.t.split_case(st, &tag, name);
                if shown {
                    self.variants.insert(part);
                }
                out.push((part, span));
            }
        }
        out
    }

    pub(super) fn tag_names(&self, st: usize, tag: &str) -> Vec<String> {
        match self.t.type_of_field(st, tag) {
            Some(Ty::Lits(set)) => self.t.lits[*set].members.clone(),
            _ => vec![],
        }
    }

    fn wide_tag(&self, all: &Cases) -> Option<String> {
        let (first, _) = all.first()?;
        let mut names = self.t.fields(*first).iter().map(|(n, _)| n);
        let tag = names.find(|tag| {
            let mut seen: Vec<String> = vec![];
            all.iter().all(|(st, _)| {
                let own = self.tag_names(*st, tag);
                let apart = !own.is_empty() && own.iter().all(|n| !seen.contains(n));
                seen.extend(own);
                apart && self.t.plain_struct(*st)
            })
        })?;
        let wide = all.iter().any(|(st, _)| self.tag_names(*st, tag).len() > 1);
        (wide && all.len() > 1).then(|| tag.clone())
    }
}
