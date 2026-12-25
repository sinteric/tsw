use wasm_encoder::{CustomSection, Encode, Section};
use wasmparser::{BinaryReader, Parser, Payload};

use crate::wit::{FuncType, Interface, Item, Tag, WIT_DEPTH, Wit};

pub const INTERFACE_FORMAT: u32 = 3;

pub(crate) const SECTION: &str = "tsw.interface";

pub(crate) fn append_section(wasm: &mut Vec<u8>, iface: &Interface) {
    CustomSection {
        name: SECTION.into(),
        data: encode(iface).into(),
    }
    .append_to(wasm);
}

pub fn read_interface(wasm: &[u8]) -> Option<Interface> {
    for p in Parser::new(0).parse_all(wasm) {
        let Ok(p) = p else {
            return None;
        };
        if let Payload::CustomSection(c) = p
            && c.name() == SECTION
        {
            return decode(c.data());
        }
    }
    None
}

pub fn write_interface(wasm: &[u8], iface: &Interface) -> Vec<u8> {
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
    append_section(&mut out, iface);
    out
}

fn encode(iface: &Interface) -> Vec<u8> {
    let mut out = Vec::new();
    INTERFACE_FORMAT.encode(&mut out);
    for items in [&iface.imports, &iface.exports] {
        count(items.len(), &mut out);
        for it in items {
            it.name.as_str().encode(&mut out);
            count(it.params.len(), &mut out);
            for w in &it.params {
                wit(w, &mut out);
            }
            match &it.result {
                Some(w) => {
                    out.push(1);
                    wit(w, &mut out);
                }
                None => out.push(0),
            }
        }
    }
    out
}

fn count(n: usize, out: &mut Vec<u8>) {
    u32::try_from(n).unwrap_or(u32::MAX).encode(out);
}

fn wit(w: &Wit, out: &mut Vec<u8>) {
    match w {
        Wit::S64 => out.push(0),
        Wit::F64 => out.push(1),
        Wit::S32 => out.push(2),
        Wit::U32 => out.push(3),
        Wit::F32 => out.push(4),
        Wit::S8 => out.push(17),
        Wit::S16 => out.push(18),
        Wit::U8 => out.push(19),
        Wit::U16 => out.push(20),
        Wit::U64 => out.push(21),
        Wit::Bool => out.push(5),
        Wit::String => out.push(6),
        Wit::List(x) => {
            out.push(7);
            wit(x, out);
        }
        Wit::Record(fs) => {
            out.push(8);
            count(fs.len(), out);
            for (n, x) in fs {
                n.as_str().encode(out);
                wit(x, out);
            }
        }
        Wit::Option(x) => {
            out.push(9);
            wit(x, out);
        }
        Wit::Handle(n) => {
            out.push(10);
            n.as_str().encode(out);
        }
        Wit::Func(f) => {
            out.push(11);
            count(f.params.len(), out);
            for (n, x) in &f.params {
                n.as_str().encode(out);
                wit(x, out);
            }
            match &f.result {
                Some(x) => {
                    out.push(1);
                    wit(x, out);
                }
                None => out.push(0),
            }
            out.push(u8::from(f.is_async));
        }
        Wit::Enum(n, ms) => {
            out.push(12);
            n.as_str().encode(out);
            count(ms.len(), out);
            for m in ms {
                m.as_str().encode(out);
            }
        }
        Wit::Decimal => out.push(15),
        Wit::Places => out.push(16),
        Wit::Tagged(n, tag, cs) => {
            out.push(14);
            n.as_str().encode(out);
            tag.field.as_str().encode(out);
            out.push(u8::from(tag.bools));
            count(cs.len(), out);
            for (k, fs) in cs {
                k.as_str().encode(out);
                count(fs.len(), out);
                for (f, x) in fs {
                    f.as_str().encode(out);
                    wit(x, out);
                }
            }
        }
    }
}

fn decode(data: &[u8]) -> Option<Interface> {
    let mut r = BinaryReader::new(data, 0);
    if r.read_var_u32().ok()? != INTERFACE_FORMAT {
        return None;
    }
    let imports = items(&mut r)?;
    let exports = items(&mut r)?;
    if !r.eof() {
        return None;
    }
    Some(Interface { imports, exports })
}

fn text(r: &mut BinaryReader<'_>) -> Option<String> {
    r.read_string().ok().map(str::to_owned)
}

fn items(r: &mut BinaryReader<'_>) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    for _ in 0..r.read_var_u32().ok()? {
        let name = text(r)?;
        let mut params = Vec::new();
        for _ in 0..r.read_var_u32().ok()? {
            params.push(read_wit(r, 0)?);
        }
        let result = match r.read_u8().ok()? {
            0 => None,
            1 => Some(read_wit(r, 0)?),
            _ => return None,
        };
        out.push(Item {
            name,
            params,
            result,
        });
    }
    Some(out)
}

fn read_wit(r: &mut BinaryReader<'_>, depth: usize) -> Option<Wit> {
    if depth > WIT_DEPTH {
        return None;
    }
    let inner = |r: &mut BinaryReader<'_>| read_wit(r, depth + 1).map(Box::new);
    Some(match r.read_u8().ok()? {
        0 => Wit::S64,
        1 => Wit::F64,
        2 => Wit::S32,
        3 => Wit::U32,
        4 => Wit::F32,
        17 => Wit::S8,
        18 => Wit::S16,
        19 => Wit::U8,
        20 => Wit::U16,
        21 => Wit::U64,
        5 => Wit::Bool,
        6 => Wit::String,
        7 => Wit::List(inner(r)?),
        8 => {
            let mut fs = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                let n = text(r)?;
                fs.push((n, read_wit(r, depth + 1)?));
            }
            Wit::Record(fs)
        }
        9 => Wit::Option(inner(r)?),
        10 => Wit::Handle(text(r)?),
        11 => {
            let mut params = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                let n = text(r)?;
                params.push((n, read_wit(r, depth + 1)?));
            }
            let result = match r.read_u8().ok()? {
                0 => None,
                1 => Some(read_wit(r, depth + 1)?),
                _ => return None,
            };
            let is_async = match r.read_u8().ok()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            Wit::Func(Box::new(FuncType {
                params,
                result,
                is_async,
            }))
        }
        12 => {
            let n = text(r)?;
            let mut ms = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                ms.push(text(r)?);
            }
            Wit::Enum(n, ms)
        }
        14 => {
            let n = text(r)?;
            let field = text(r)?;
            let bools = match r.read_u8().ok()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            let mut cs = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                let k = text(r)?;
                let mut fs = Vec::new();
                for _ in 0..r.read_var_u32().ok()? {
                    let f = text(r)?;
                    fs.push((f, read_wit(r, depth + 1)?));
                }
                cs.push((k, fs));
            }
            Wit::Tagged(n, Tag { field, bools }, cs)
        }
        15 => Wit::Decimal,
        16 => Wit::Places,
        _ => return None,
    })
}
