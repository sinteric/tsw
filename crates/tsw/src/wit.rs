use crate::world::WorldType;

pub(crate) const WIT_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wit {
    S8,
    S16,
    S32,
    S64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    String,
    List(Box<Wit>),
    Record(Vec<Field>),
    Option(Box<Wit>),
    Handle(String),
    Func(Box<FuncType>),
    Enum(Option<String>, Vec<String>),
    Tagged(Option<String>, Tag, Vec<(String, Vec<Field>)>),
    Decimal,
    Places,
    Tuple(Vec<Wit>),
    Map(MapKind, Box<Wit>, Box<Wit>),
    Set(Box<Wit>),
    Date(DateKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapKind {
    Map,
    Record,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateKind {
    PlainDate,
    PlainTime,
    PlainDateTime,
    Instant,
    ZonedDateTime,
    Duration,
}

impl DateKind {
    pub const ALL: [DateKind; 6] = [
        DateKind::PlainDate,
        DateKind::PlainTime,
        DateKind::PlainDateTime,
        DateKind::Instant,
        DateKind::ZonedDateTime,
        DateKind::Duration,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DateKind::PlainDate => "PlainDate",
            DateKind::PlainTime => "PlainTime",
            DateKind::PlainDateTime => "PlainDateTime",
            DateKind::Instant => "Instant",
            DateKind::ZonedDateTime => "ZonedDateTime",
            DateKind::Duration => "Duration",
        }
    }

    pub fn named(name: &str) -> Option<DateKind> {
        DateKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: Wit,
    optional: bool,
}

impl Field {
    pub fn new(name: impl Into<String>, ty: Wit) -> Field {
        Field {
            name: name.into(),
            ty,
            optional: false,
        }
    }

    pub fn optional(name: impl Into<String>, inner: Wit) -> Field {
        Field {
            name: name.into(),
            ty: Wit::Option(Box::new(inner)),
            optional: true,
        }
    }

    pub fn is_optional(&self) -> bool {
        self.optional
    }

    pub(crate) fn map(&self, f: impl FnOnce(&Wit) -> Wit) -> Field {
        Field {
            name: self.name.clone(),
            ty: f(&self.ty),
            optional: self.optional,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub field: String,
    pub bools: bool,
}

impl Tag {
    pub fn named(field: &str) -> Tag {
        Tag {
            field: field.to_owned(),
            bools: false,
        }
    }

    pub fn flag(field: &str) -> Tag {
        Tag {
            field: field.to_owned(),
            bools: true,
        }
    }
}

impl Default for Tag {
    fn default() -> Tag {
        Tag::named("kind")
    }
}

#[derive(Clone, Debug, Eq)]
pub struct FuncType {
    pub params: Vec<Field>,
    pub result: Option<Wit>,
    pub is_async: bool,
}

impl PartialEq for FuncType {
    fn eq(&self, o: &FuncType) -> bool {
        self.is_async == o.is_async
            && self.result == o.result
            && self.params.len() == o.params.len()
            && self.params.iter().zip(&o.params).all(|(a, b)| a.ty == b.ty)
    }
}

impl FuncType {
    pub fn new(params: Vec<Wit>, result: Option<Wit>, is_async: bool) -> FuncType {
        FuncType {
            params: params
                .into_iter()
                .enumerate()
                .map(|(i, w)| Field::new(param_name(i), w))
                .collect(),
            result,
            is_async,
        }
    }

    pub fn param_types(&self) -> Vec<Wit> {
        self.params.iter().map(|p| p.ty.clone()).collect()
    }
}

pub fn call_export_name(f: &FuncType) -> String {
    format!("[call]{}", plain(f))
}

pub fn call_host_name(f: &FuncType) -> String {
    format!("[call-host]{}", plain(f))
}

fn plain(f: &FuncType) -> String {
    let f = FuncType::new(f.param_types(), f.result.clone(), f.is_async);
    crate::world::func_type_ts(&f, &[])
}

pub(crate) fn text_ts(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '"' | '\\' => out.extend(['\\', c]),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub const HOST_FN: u32 = 2;

pub fn param_name(i: usize) -> String {
    match u8::try_from(i) {
        Ok(k) if k < 26 => char::from(b'a' + k).to_string(),
        _ => format!("p{i}"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub func: FuncType,
    pub hosts: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Interface {
    pub imports: Vec<Item>,
    pub exports: Vec<Item>,
    pub types: Vec<WorldType>,
}

impl Interface {
    pub fn ts_type(&self, w: &Wit) -> String {
        crate::world::wit_ts(w, &self.types)
    }

    pub fn import(&self, name: &str) -> Option<&Item> {
        self.imports.iter().find(|i| i.name == name)
    }

    pub fn export(&self, name: &str) -> Option<&Item> {
        self.exports.iter().find(|i| i.name == name)
    }
}
