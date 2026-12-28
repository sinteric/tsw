use std::sync::Arc;

use wasm_encoder::{CustomSection, Encode, Section};
use wasmparser::{BinaryReader, Parser, Payload};

use crate::kinds::Kinds;
use crate::textform::{Hole, TextForm, TextForms};
use crate::trees::Tree;
use crate::wit::{
    Choices, DateKind, Field, FuncType, Interface, Item, MapKind, Tag, WIT_DEPTH, WIT_SIZE, Wit,
};
use crate::world::WorldType;

pub const INTERFACE_FORMAT: u32 = 10;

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

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    tables: Vec<Arc<[Wit]>>,
}

fn encode(iface: &Interface) -> Vec<u8> {
    let mut w = Writer::default();
    INTERFACE_FORMAT.encode(&mut w.out);
    for items in [&iface.imports, &iface.exports] {
        w.count(items.len());
        for it in items {
            w.text(&it.name);
            w.func(&it.func);
            w.texts(&it.hosts);
        }
    }
    w.count(iface.types.len());
    for t in &iface.types {
        w.text(&t.name);
        w.texts(&t.type_params);
        w.wit(&t.ty);
    }
    w.out
}

impl Writer {
    fn text(&mut self, t: &str) {
        t.encode(&mut self.out);
    }

    fn texts(&mut self, all: &[String]) {
        self.count(all.len());
        for t in all {
            self.text(t);
        }
    }

    fn flag(&mut self, on: bool) {
        self.out.push(u8::from(on));
    }

    fn fields(&mut self, fs: &[Field]) {
        self.count(fs.len());
        for f in fs {
            self.text(&f.name);
            self.flag(f.is_optional());
            self.wit(&f.ty);
        }
    }

    fn type_name(&mut self, n: Option<&String>) {
        self.flag(n.is_some());
        if let Some(n) = n {
            self.text(n);
        }
    }

    fn func(&mut self, f: &FuncType) {
        self.fields(&f.params);
        self.flag(f.result.is_some());
        if let Some(x) = &f.result {
            self.wit(x);
        }
        self.flag(f.is_async);
    }

    fn count(&mut self, n: usize) {
        u32::try_from(n).unwrap_or(u32::MAX).encode(&mut self.out);
    }

    fn all(&mut self, ws: &[Wit]) {
        self.count(ws.len());
        for w in ws {
            self.wit(w);
        }
    }

    fn tree(&mut self, t: &Tree) {
        let known = self.tables.iter().position(|d| Arc::ptr_eq(d, t.table()));
        self.count(known.unwrap_or(self.tables.len()));
        if known.is_none() {
            self.tables.push(Arc::clone(t.table()));
            self.all(t.defs());
        }
        self.count(t.at());
    }

    fn wit(&mut self, w: &Wit) {
        self.out.push(code(w));
        match w {
            Wit::List(x) | Wit::Option(x) | Wit::Set(x) => self.wit(x),
            Wit::Record(fs) => self.fields(fs),
            Wit::Handle(n) => self.text(n),
            Wit::Func(f) => self.func(f),
            Wit::Enum(n, ms) => {
                self.type_name(n.as_ref());
                self.texts(ms);
            }
            Wit::Choice(c) => {
                self.wit(&c.base());
                self.count(c.values().len());
                for v in c.values() {
                    self.out.extend(v.to_bits().to_le_bytes());
                }
            }
            Wit::Form(all) => {
                self.count(all.forms().len());
                for form in all.forms() {
                    let (start, more) = form.parts();
                    self.text(start);
                    self.count(more.len());
                    for (hole, after) in more {
                        self.out.push(hole as u8);
                        self.text(after);
                    }
                }
            }
            Wit::Tuple(parts) => self.all(parts),
            Wit::Map(_, k, v) => {
                self.wit(k);
                self.wit(v);
            }
            Wit::Date(kind) => self.text(kind.name()),
            Wit::Tagged(n, tag, cs) => {
                self.type_name(n.as_ref());
                self.text(&tag.field);
                self.flag(tag.bools);
                self.count(cs.len());
                for (k, fs) in cs {
                    self.text(k);
                    self.fields(fs);
                }
            }
            Wit::Union(kinds) => self.all(kinds.members()),
            Wit::Tree(t) => self.tree(t),
            Wit::Node(i) => self.count(*i as usize),
            _ => {}
        }
    }
}

fn code(w: &Wit) -> u8 {
    match w {
        Wit::S64 => 0,
        Wit::F64 => 1,
        Wit::S32 => 2,
        Wit::U32 => 3,
        Wit::F32 => 4,
        Wit::Bool => 5,
        Wit::String => 6,
        Wit::List(_) => 7,
        Wit::Record(_) => 8,
        Wit::Option(_) => 9,
        Wit::Handle(_) => 10,
        Wit::Func(_) => 11,
        Wit::Enum(..) => 12,
        Wit::Tagged(..) => 14,
        Wit::Decimal => 15,
        Wit::Places => 16,
        Wit::S8 => 17,
        Wit::S16 => 18,
        Wit::U8 => 19,
        Wit::U16 => 20,
        Wit::U64 => 21,
        Wit::Tuple(_) => 22,
        Wit::Map(MapKind::Map, ..) => 23,
        Wit::Map(MapKind::Record, ..) => 24,
        Wit::Map(MapKind::Partial, ..) => 25,
        Wit::Set(_) => 26,
        Wit::Date(_) => 27,
        Wit::Choice(_) => 28,
        Wit::Union(_) => 29,
        Wit::Tree(_) => 30,
        Wit::Node(_) => 31,
        Wit::Never => 32,
        Wit::Form(_) => 33,
    }
}

struct Reader<'a> {
    r: BinaryReader<'a>,
    tables: Vec<Table>,
    in_table: bool,
    read: usize,
}

struct Table {
    defs: Arc<[Wit]>,
    size: usize,
}

fn decode(data: &[u8]) -> Option<Interface> {
    let mut r = Reader {
        r: BinaryReader::new(data, 0),
        tables: vec![],
        in_table: false,
        read: 0,
    };
    if r.count()? != INTERFACE_FORMAT {
        return None;
    }
    let imports = items(&mut r)?;
    let exports = items(&mut r)?;
    let mut types = Vec::new();
    for _ in 0..r.count()? {
        types.push(WorldType {
            name: text(&mut r)?,
            type_params: read_texts(&mut r)?,
            ty: read_wit(&mut r, 0)?,
        });
    }
    if !r.r.eof() {
        return None;
    }
    Some(Interface {
        imports,
        exports,
        types,
    })
}

impl Reader<'_> {
    fn count(&mut self) -> Option<u32> {
        self.r.read_var_u32().ok()
    }

    fn grown(&mut self, by: usize) -> Option<()> {
        self.read = self.read.saturating_add(by);
        (self.read <= WIT_SIZE).then_some(())
    }
}

fn text(r: &mut Reader<'_>) -> Option<String> {
    r.r.read_string().ok().map(str::to_owned)
}

fn items(r: &mut Reader<'_>) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    for _ in 0..r.count()? {
        out.push(Item {
            name: text(r)?,
            func: read_func(r, 0)?,
            hosts: read_texts(r)?,
        });
    }
    Some(out)
}

fn read_texts(r: &mut Reader<'_>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for _ in 0..r.count()? {
        out.push(text(r)?);
    }
    Some(out)
}

fn read_fields(r: &mut Reader<'_>, depth: usize) -> Option<Vec<Field>> {
    let mut out = Vec::new();
    for _ in 0..r.count()? {
        let n = text(r)?;
        out.push(match (flag(r)?, read_wit(r, depth)?) {
            (true, Wit::Option(inner)) => Field::optional(n, *inner),
            (true, _) => return None,
            (false, w) => Field::new(n, w),
        });
    }
    Some(out)
}

fn flag(r: &mut Reader<'_>) -> Option<bool> {
    match r.r.read_u8().ok()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn read_type_name(r: &mut Reader<'_>) -> Option<Option<String>> {
    Some(if flag(r)? { Some(text(r)?) } else { None })
}

fn read_func(r: &mut Reader<'_>, depth: usize) -> Option<FuncType> {
    let params = read_fields(r, depth)?;
    let result = if flag(r)? {
        Some(read_result(r, depth)?)
    } else {
        None
    };
    Some(FuncType {
        params,
        result,
        is_async: flag(r)?,
    })
}

fn read_result(r: &mut Reader<'_>, depth: usize) -> Option<Wit> {
    let mut after = r.r.clone();
    if after.read_u8().ok()? == code(&Wit::Never) {
        r.r = after;
        return Some(Wit::Never);
    }
    read_wit(r, depth)
}

fn read_all(r: &mut Reader<'_>, depth: usize) -> Option<Vec<Wit>> {
    let mut out = Vec::new();
    for _ in 0..r.count()? {
        out.push(read_wit(r, depth)?);
    }
    Some(out)
}

fn read_tree(r: &mut Reader<'_>, depth: usize) -> Option<Tree> {
    let table = r.count()? as usize;
    if table == r.tables.len() {
        r.tables.push(Table {
            defs: Arc::from([]),
            size: 0,
        });
        let before = r.read;
        let around = std::mem::replace(&mut r.in_table, true);
        let defs = read_all(r, depth)?;
        r.in_table = around;
        if !Tree::whole(&defs) {
            return None;
        }
        r.tables[table] = Table {
            defs: defs.into(),
            size: r.read - before,
        };
    } else {
        r.grown(r.tables.get(table)?.size)?;
    }
    let at = r.count()? as usize;
    Tree::among(&r.tables[table].defs, at)
}

fn read_forms(r: &mut Reader<'_>) -> Option<TextForms> {
    let mut all = Vec::new();
    for _ in 0..r.count()? {
        let mut form = TextForm::from(&*text(r)?);
        for _ in 0..r.count()? {
            let hole = *Hole::ALL.get(usize::from(r.r.read_u8().ok()?))?;
            form = form.then(&hole.into()).then(&(&*text(r)?).into());
        }
        all.push(form);
    }
    TextForms::new(all)
}

fn read_wit(r: &mut Reader<'_>, depth: usize) -> Option<Wit> {
    if depth > WIT_DEPTH {
        return None;
    }
    r.grown(1)?;
    let inner = |r: &mut Reader<'_>| read_wit(r, depth + 1).map(Box::new);
    Some(match r.r.read_u8().ok()? {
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
            for _ in 0..r.count()? {
                let k = text(r)?;
                cs.push((k, read_fields(r, depth + 1)?));
            }
            Wit::Tagged(n, Tag { field, bools }, cs)
        }
        28 => {
            let base = read_wit(r, depth + 1)?;
            let mut values = Vec::new();
            for _ in 0..r.count()? {
                values.push(f64::from_bits(r.r.read_u64().ok()?));
            }
            Wit::Choice(Choices::new(&base, values)?)
        }
        15 => Wit::Decimal,
        16 => Wit::Places,
        22 => Wit::Tuple(read_all(r, depth + 1)?),
        23 => Wit::Map(MapKind::Map, inner(r)?, inner(r)?),
        24 => Wit::Map(MapKind::Record, inner(r)?, inner(r)?),
        25 => Wit::Map(MapKind::Partial, inner(r)?, inner(r)?),
        26 => Wit::Set(inner(r)?),
        27 => Wit::Date(DateKind::named(&text(r)?)?),
        29 => Wit::Union(Kinds::in_order(read_all(r, depth + 1)?)),
        30 => Wit::Tree(read_tree(r, depth + 1)?),
        33 => Wit::Form(read_forms(r)?),
        31 if r.in_table => Wit::Node(r.count()?),
        _ => return None,
    })
}
