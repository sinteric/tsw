use wasm_encoder::Encode;
use wasmparser::{BinaryReader, Parser, Payload};

pub const SITE_GLOBAL: &str = "__site";
pub const DEPTH_GLOBAL: &str = "__depth";
pub const STACK_GLOBAL: &str = "__stack";
pub const ANSWER_GLOBAL: &str = "__answer";
pub const BUDGET_GLOBAL: &str = "__budget";
pub const THROWN_GLOBAL: &str = "__thrown";
pub const NEW_ERROR: &str = "__new_error";
pub const THROW: &str = "__throw";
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
    Budget,
    Memory,
    Thrown,
    Whole,
    Deep,
    Changes,
}

impl TrapKind {
    const ALL: [TrapKind; 13] = [
        TrapKind::Overflow,
        TrapKind::Divide,
        TrapKind::Shift,
        TrapKind::Convert,
        TrapKind::Assert,
        TrapKind::Call,
        TrapKind::Stop,
        TrapKind::Budget,
        TrapKind::Memory,
        TrapKind::Thrown,
        TrapKind::Whole,
        TrapKind::Deep,
        TrapKind::Changes,
    ];

    pub fn message(self) -> &'static str {
        match self {
            TrapKind::Overflow => "integer overflow",
            TrapKind::Divide => "division by zero",
            TrapKind::Shift => "shift count outside the bits of its type",
            TrapKind::Convert => "number is NaN or does not fit the type it converts to",
            TrapKind::Assert => "assertion failed",
            TrapKind::Call => "stopped inside this call",
            TrapKind::Stop => "stopped here",
            TrapKind::Budget => "the call used up the budget the host set",
            TrapKind::Memory => "the program used up the memory the host allows",
            TrapKind::Thrown => "an error that nothing caught",
            TrapKind::Whole => "a place in a list or a text, or a count, is not a whole number",
            TrapKind::Deep => {
                "a value for the host is nested more than 128 deep, or it holds itself"
            }
            TrapKind::Changes => {
                "a function for the host uses variables that change, and such a function stays in the program"
            }
        }
    }

    pub(crate) fn code(self) -> u8 {
        Self::ALL.iter().position(|&k| k == self).unwrap() as u8
    }
}

pub(crate) const KIND_BITS: u32 = 4;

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
    let own = table.get(i)?.clone();
    Some(TrapSite {
        kind: site_kind(site).unwrap_or(own.kind),
        ..own
    })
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    pub name: String,
    pub message: String,
    pub error: u32,
    pub site: u32,
    pub depth: u32,
}

pub fn thrown(memory: &[u8], at: u32) -> Option<Thrown> {
    let word = |k: usize| {
        let at = (at as usize).checked_add(4 * k)?;
        let bytes = memory.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let text = |k: usize| {
        let (from, len) = (word(k)? as usize, word(k + 1)? as usize);
        let bytes = memory.get(from..from.checked_add(len)?)?;
        String::from_utf8(bytes.to_vec()).ok()
    };
    Some(Thrown {
        name: text(0)?,
        message: text(2)?,
        error: word(4)?,
        site: word(5)?,
        depth: word(6)?,
    })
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
