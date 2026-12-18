use std::collections::HashMap;

use oxc_span::Span;
use wasm_encoder::{CustomSection, Encode, Section};
use wasmparser::{BinaryReader, Parser, Payload};

pub const SITE_GLOBAL: &str = "__site";
pub const DEPTH_GLOBAL: &str = "__depth";
pub const STACK_GLOBAL: &str = "__stack";
pub const BUDGET_GLOBAL: &str = "__budget";
pub const STACK_SLOTS: u32 = 256;
pub(crate) const SECTION: &str = "tsw.sites";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrapKind {
    Overflow,
    Divide,
    Shift,
    Convert,
    Assert,
    Call,
    Stop,
    Narrow,
    Budget,
    Memory,
}

impl TrapKind {
    const ALL: [TrapKind; 10] = [
        TrapKind::Overflow,
        TrapKind::Divide,
        TrapKind::Shift,
        TrapKind::Convert,
        TrapKind::Assert,
        TrapKind::Call,
        TrapKind::Stop,
        TrapKind::Narrow,
        TrapKind::Budget,
        TrapKind::Memory,
    ];

    pub fn message(self) -> &'static str {
        match self {
            TrapKind::Overflow => "integer overflow",
            TrapKind::Divide => "division by zero",
            TrapKind::Shift => "shift count outside 0 to 63",
            TrapKind::Convert => "number is NaN or outside the i64 range",
            TrapKind::Assert => "assertion failed",
            TrapKind::Call => "stopped inside this call",
            TrapKind::Stop => "stopped here",
            TrapKind::Narrow => "integer outside the range of the host's i32 or u32",
            TrapKind::Budget => "the call used up the budget the host set",
            TrapKind::Memory => "the program used up the memory the host allows",
        }
    }

    fn code(self) -> u8 {
        Self::ALL.iter().position(|&k| k == self).unwrap() as u8
    }
}

const KIND_BITS: u32 = 4;

pub(crate) fn site_value(index: usize, kind: TrapKind) -> i32 {
    ((index as i32) << KIND_BITS) | (i32::from(kind.code()) + 1)
}

pub fn site_kind(site: u32) -> Option<TrapKind> {
    let code = (site & ((1 << KIND_BITS) - 1)).checked_sub(1)?;
    TrapKind::ALL.get(code as usize).copied()
}

pub fn site_number(index: usize, kind: TrapKind) -> u32 {
    site_value(index + 1, kind).cast_unsigned()
}

pub fn lookup_site(table: &[TrapSite], site: u32) -> Option<TrapSite> {
    let i = ((site >> KIND_BITS) as usize).checked_sub(1)?;
    table.get(i).cloned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrapSite {
    pub kind: TrapKind,
    pub file: Option<String>,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

impl std::fmt::Display for TrapSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(p) = &self.file {
            write!(f, "{p}:")?;
        }
        write!(f, "{}:{}: {}", self.line, self.col, self.kind.message())
    }
}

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

pub fn trap_sites(wasm: &[u8]) -> Vec<TrapSite> {
    for p in Parser::new(0).parse_all(wasm) {
        let Ok(Payload::CustomSection(c)) = p else {
            continue;
        };
        if c.name() == SECTION {
            return read(c.data()).unwrap_or_default();
        }
    }
    vec![]
}

pub fn trap_site(wasm: &[u8], site: u32) -> Option<TrapSite> {
    lookup_site(&trap_sites(wasm), site)
}

pub fn call_stack(wasm: &[u8], memory: &[u8], stack: u32, from: u32, depth: u32) -> Vec<TrapSite> {
    stack_sites(&trap_sites(wasm), memory, stack, from, depth)
}

pub fn stack_sites(
    table: &[TrapSite],
    memory: &[u8],
    stack: u32,
    from: u32,
    depth: u32,
) -> Vec<TrapSite> {
    let lowest = from.max(depth.saturating_sub(STACK_SLOTS));
    (lowest..depth)
        .rev()
        .filter_map(|d| {
            let at = stack as usize + (d % STACK_SLOTS) as usize * 4;
            let bytes = memory.get(at..at + 4)?;
            lookup_site(table, u32::from_le_bytes(bytes.try_into().ok()?))
        })
        .collect()
}

pub fn strip_sites(wasm: &[u8]) -> Vec<u8> {
    let mut out = wasm[..8.min(wasm.len())].to_vec();
    for p in Parser::new(0).parse_all(wasm) {
        let Ok(p) = p else {
            return wasm.to_vec();
        };
        if let Payload::CustomSection(c) = &p
            && c.name() == SECTION
        {
            continue;
        }
        let Some((id, r)) = p.as_section() else {
            continue;
        };
        let (s, e) = (r.start as usize, r.end as usize);
        out.push(id);
        u32::try_from(e - s).unwrap_or(u32::MAX).encode(&mut out);
        out.extend_from_slice(&wasm[s..e]);
    }
    out
}

fn read(data: &[u8]) -> wasmparser::Result<Vec<TrapSite>> {
    let mut r = BinaryReader::new(data, 0);
    let nf = r.read_var_u32()?;
    let mut files = vec![];
    for _ in 0..nf {
        files.push(r.read_string()?.to_owned());
    }
    let n = r.read_var_u32()?;
    let mut out = vec![];
    for _ in 0..n {
        let k = r.read_u8()?;
        let mut v = [0usize; 7];
        for x in &mut v {
            *x = r.read_var_u32()? as usize;
        }
        let Some(&kind) = TrapKind::ALL.get(k as usize) else {
            break;
        };
        out.push(TrapSite {
            kind,
            file: v[0].checked_sub(1).and_then(|i| files.get(i).cloned()),
            start: v[1],
            end: v[2],
            line: v[3],
            col: v[4],
            end_line: v[5],
            end_col: v[6],
        });
    }
    Ok(out)
}
