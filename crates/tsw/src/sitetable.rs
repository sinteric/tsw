use std::collections::HashMap;

use oxc_span::Span;
use wasm_encoder::{CustomSection, Encode, Section};

use crate::sites::{SECTION, TrapKind, TrapSite, site_value};

#[derive(Default)]
pub(crate) struct SiteTable {
    list: Vec<(Span, TrapKind)>,
    ids: HashMap<(Span, TrapKind), i32>,
}

impl SiteTable {
    pub(crate) fn id(&mut self, span: Span, kind: TrapKind) -> i32 {
        if let Some(&i) = self.ids.get(&(span, kind)) {
            return i;
        }
        self.list.push((span, kind));
        let i = site_value(self.list.len(), kind);
        self.ids.insert((span, kind), i);
        i
    }

    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    pub(crate) fn truncate(&mut self, n: usize) {
        for at in self.list.drain(n..) {
            self.ids.remove(&at);
        }
    }

    pub(crate) fn resolve(&self, src: &str) -> Vec<TrapSite> {
        let starts = line_starts(src);
        self.list
            .iter()
            .map(|&(s, kind)| {
                let (line, col) = place(&starts, s.start as usize);
                let (end_line, end_col) = place(&starts, s.end as usize);
                TrapSite {
                    kind,
                    file: None,
                    start: s.start as usize,
                    end: s.end as usize,
                    line,
                    col,
                    end_line,
                    end_col,
                }
            })
            .collect()
    }
}

pub(crate) fn line_starts(src: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(src.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

pub(crate) fn place(starts: &[usize], off: usize) -> (usize, usize) {
    let l = starts.partition_point(|&s| s <= off).max(1);
    (l, off - starts[l - 1] + 1)
}

pub(crate) fn append_section(wasm: &mut Vec<u8>, sites: &[TrapSite]) {
    let mut files: Vec<&str> = vec![];
    let mut data = vec![];
    let mut rows = vec![];
    for s in sites {
        let f = match &s.file {
            Some(p) => match files.iter().position(|x| x == p) {
                Some(i) => i + 1,
                None => {
                    files.push(p);
                    files.len()
                }
            },
            None => 0,
        };
        rows.push(s.kind.code());
        for v in [f, s.start, s.end, s.line, s.col, s.end_line, s.end_col] {
            (v as u32).encode(&mut rows);
        }
    }
    (files.len() as u32).encode(&mut data);
    for f in &files {
        f.encode(&mut data);
    }
    (sites.len() as u32).encode(&mut data);
    data.extend(rows);
    CustomSection {
        name: SECTION.into(),
        data: data.into(),
    }
    .append_to(wasm);
}
