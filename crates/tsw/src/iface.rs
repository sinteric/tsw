use wasm_encoder::{CustomSection, Encode, Section};
use wasmparser::{BinaryReader, Parser, Payload};

use crate::wit::{
    Choices, DateKind, Field, FuncType, Interface, Item, MapKind, Tag, WIT_DEPTH, Wit,
};
use crate::world::WorldType;

pub const INTERFACE_FORMAT: u32 = 7;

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
            func(&it.func, &mut out);
            texts(&it.hosts, &mut out);
        }
    }
    count(iface.types.len(), &mut out);
    for t in &iface.types {
        t.name.as_str().encode(&mut out);
        texts(&t.type_params, &mut out);
        wit(&t.ty, &mut out);
    }
    out
}

fn texts(all: &[String], out: &mut Vec<u8>) {
    count(all.len(), out);
    for t in all {
        t.as_str().encode(out);
    }
}

fn fields(fs: &[Field], out: &mut Vec<u8>) {
    count(fs.len(), out);
    for f in fs {
        f.name.as_str().encode(out);
        out.push(u8::from(f.is_optional()));
        wit(&f.ty, out);
    }
}

fn type_name(n: Option<&String>, out: &mut Vec<u8>) {
    out.push(u8::from(n.is_some()));
    if let Some(n) = n {
        n.as_str().encode(out);
    }
}

fn func(f: &FuncType, out: &mut Vec<u8>) {
    fields(&f.params, out);
    match &f.result {
        Some(x) => {
            out.push(1);
            wit(x, out);
        }
        None => out.push(0),
    }
    out.push(u8::from(f.is_async));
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
            fields(fs, out);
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
            func(f, out);
        }
        Wit::Enum(n, ms) => {
            out.push(12);
            type_name(n.as_ref(), out);
            texts(ms, out);
        }
        Wit::Choice(c) => {
            out.push(28);
            wit(&c.base(), out);
            count(c.values().len(), out);
            for v in c.values() {
                out.extend(v.to_bits().to_le_bytes());
            }
        }
        Wit::Decimal => out.push(15),
        Wit::Places => out.push(16),
        Wit::Tuple(parts) => {
            out.push(22);
            count(parts.len(), out);
            for p in parts {
                wit(p, out);
            }
        }
        Wit::Map(kind, k, v) => {
            out.push(match kind {
                MapKind::Map => 23,
                MapKind::Record => 24,
                MapKind::Partial => 25,
            });
            wit(k, out);
            wit(v, out);
        }
        Wit::Set(x) => {
            out.push(26);
            wit(x, out);
        }
        Wit::Date(kind) => {
            out.push(27);
            kind.name().encode(out);
        }
        Wit::Tagged(n, tag, cs) => {
            out.push(14);
            type_name(n.as_ref(), out);
            tag.field.as_str().encode(out);
            out.push(u8::from(tag.bools));
            count(cs.len(), out);
            for (k, fs) in cs {
                k.as_str().encode(out);
                fields(fs, out);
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
    let mut types = Vec::new();
    for _ in 0..r.read_var_u32().ok()? {
        types.push(WorldType {
            name: text(&mut r)?,
            type_params: read_texts(&mut r)?,
            ty: read_wit(&mut r, 0)?,
        });
    }
    if !r.eof() {
        return None;
    }
    Some(Interface {
        imports,
        exports,
        types,
    })
}

fn text(r: &mut BinaryReader<'_>) -> Option<String> {
    r.read_string().ok().map(str::to_owned)
}

fn items(r: &mut BinaryReader<'_>) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    for _ in 0..r.read_var_u32().ok()? {
        out.push(Item {
            name: text(r)?,
            func: read_func(r, 0)?,
            hosts: read_texts(r)?,
        });
    }
    Some(out)
}

fn read_texts(r: &mut BinaryReader<'_>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for _ in 0..r.read_var_u32().ok()? {
        out.push(text(r)?);
    }
    Some(out)
}

fn read_fields(r: &mut BinaryReader<'_>, depth: usize) -> Option<Vec<Field>> {
    let mut out = Vec::new();
    for _ in 0..r.read_var_u32().ok()? {
        let n = text(r)?;
        out.push(match (flag(r)?, read_wit(r, depth)?) {
            (true, Wit::Option(inner)) => Field::optional(n, *inner),
            (true, _) => return None,
            (false, w) => Field::new(n, w),
        });
    }
    Some(out)
}

fn flag(r: &mut BinaryReader<'_>) -> Option<bool> {
    match r.read_u8().ok()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn read_type_name(r: &mut BinaryReader<'_>) -> Option<Option<String>> {
    Some(if flag(r)? { Some(text(r)?) } else { None })
}

fn read_func(r: &mut BinaryReader<'_>, depth: usize) -> Option<FuncType> {
    let params = read_fields(r, depth)?;
    let result = if flag(r)? {
        Some(read_wit(r, depth)?)
    } else {
        None
    };
    Some(FuncType {
        params,
        result,
        is_async: flag(r)?,
    })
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
        8 => Wit::Record(read_fields(r, depth + 1)?),
        9 => Wit::Option(inner(r)?),
        10 => Wit::Handle(text(r)?),
        11 => Wit::Func(Box::new(read_func(r, depth + 1)?)),
        12 => {
            let n = read_type_name(r)?;
            Wit::Enum(n, read_texts(r)?)
        }
        14 => {
            let n = read_type_name(r)?;
            let field = text(r)?;
            let bools = flag(r)?;
            let mut cs = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                let k = text(r)?;
                cs.push((k, read_fields(r, depth + 1)?));
            }
            Wit::Tagged(n, Tag { field, bools }, cs)
        }
        28 => {
            let base = read_wit(r, depth + 1)?;
            let mut values = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                values.push(f64::from_bits(r.read_u64().ok()?));
            }
            Wit::Choice(Choices::new(&base, values)?)
        }
        15 => Wit::Decimal,
        16 => Wit::Places,
        22 => {
            let mut parts = Vec::new();
            for _ in 0..r.read_var_u32().ok()? {
                parts.push(read_wit(r, depth + 1)?);
            }
            Wit::Tuple(parts)
        }
        23 => Wit::Map(MapKind::Map, inner(r)?, inner(r)?),
        24 => Wit::Map(MapKind::Record, inner(r)?, inner(r)?),
        25 => Wit::Map(MapKind::Partial, inner(r)?, inner(r)?),
        26 => Wit::Set(inner(r)?),
        27 => Wit::Date(DateKind::named(&text(r)?)?),
        _ => return None,
    })
}
