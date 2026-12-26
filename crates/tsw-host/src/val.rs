use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jiff::civil::{Date, DateTime, Time};
use jiff::{SpanFieldwise, Timestamp, ZonedDateTime};
use rust_decimal::Decimal;
use tsw::{DateKind, Field, FuncType, MapKind, Wit, World, param_name};

use crate::abi::{Params, ParamsOut, Reader, Writer};
use crate::collections::{apart, each_once};
use crate::engine::{Block, HostCall};
use crate::error::Error;

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Val {
    S8(i8),
    S16(i16),
    S32(i32),
    S64(i64),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    String(String),
    List(Vec<Val>),
    Record(Vec<(String, Val)>),
    Option(Option<Box<Val>>),
    Enum(String),
    Handle(u32),
    Func(FuncRef),
    Tagged(String, Vec<(String, Val)>),
    Decimal(Decimal),
    Places(Places),
    Tuple(Vec<Val>),
    Map(Vec<(Val, Val)>),
    Set(Vec<Val>),
    PlainDate(Date),
    PlainTime(Time),
    PlainDateTime(DateTime),
    Instant(Timestamp),
    ZonedDateTime(ZonedDateTime),
    Duration(SpanFieldwise),
}

pub const MAX_PLACES: u32 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Places(u8);

impl Places {
    pub fn new(n: u32) -> Option<Places> {
        u8::try_from(n).ok().filter(|_| n <= MAX_PLACES).map(Places)
    }

    pub fn get(self) -> u32 {
        u32::from(self.0)
    }
}

#[derive(Clone)]
pub struct FuncRef {
    pub(crate) ty: Arc<FuncType>,
    pub(crate) at: FnAt,
}

#[derive(Clone)]
pub(crate) enum FnAt {
    Guest {
        prog: u64,
        call_gen: u64,
        ptr: u32,
        block: Option<Arc<Block>>,
    },
    Host(HostCall),
}

impl FuncRef {
    pub fn func_type(&self) -> &FuncType {
        &self.ty
    }

    pub fn is_host(&self) -> bool {
        matches!(self.at, FnAt::Host(_))
    }

    pub(crate) fn block(&self) -> Option<&Arc<Block>> {
        match &self.at {
            FnAt::Guest { block, .. } => block.as_ref(),
            FnAt::Host(_) => None,
        }
    }
}

impl PartialEq for FuncRef {
    fn eq(&self, other: &Self) -> bool {
        self.ty == other.ty
            && match (&self.at, &other.at) {
                (FnAt::Host(a), FnAt::Host(b)) => Arc::ptr_eq(a, b),
                (
                    FnAt::Guest {
                        prog: p,
                        call_gen: c,
                        ptr: x,
                        block: a,
                    },
                    FnAt::Guest {
                        prog: q,
                        call_gen: d,
                        ptr: y,
                        block: b,
                    },
                ) => match (a, b) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => p == q && c == d && x == y,
                    _ => false,
                },
                _ => false,
            }
    }
}

impl std::fmt::Debug for FuncRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ts = tsw::call_export_name(&self.ty);
        let ty = ts.strip_prefix("[call]").unwrap_or(&ts);
        match &self.at {
            FnAt::Host(_) => write!(f, "FuncRef(host, {ty})"),
            FnAt::Guest { ptr, block, .. } => match block.as_ref().and_then(|b| b.get()) {
                Some(p) => write!(f, "FuncRef(kept {p:#x}, {ty})"),
                None => write!(f, "FuncRef({ptr:#x}, {ty})"),
            },
        }
    }
}

pub trait Value: Sized {
    const AT_RUN_TIME: bool = false;

    fn wit() -> Wit;
    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error>;
    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error>;

    fn named(_out: &mut Vec<(String, Wit)>) {}

    fn lift_list(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Vec<Self>, Error> {
        r.list(w, |r, w| Self::lift(r, w))
    }

    fn lower_list(list: &[Self], w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.list(w, list.iter(), Self::lower)
    }
}

#[diagnostic::on_unimplemented(
    message = "a field marked `#[tsw(optional)]` is an `Option<T>`, and `{Self}` is not"
)]
pub trait MayBeMissing {
    type Inner: Value;
}

impl<T: Value> MayBeMissing for Option<T> {
    type Inner = T;
}

pub fn optional_field<O: MayBeMissing>(name: &str) -> Field {
    Field::optional(name, <O::Inner as Value>::wit())
}

pub fn name_type(out: &mut Vec<(String, Wit)>, name: &str, w: Wit) {
    if !out.iter().any(|(n, x)| n == name && *x == w) {
        out.push((name.to_owned(), w));
    }
}

pub fn ts_name<V: Value>() -> String {
    let mut named = Vec::new();
    V::named(&mut named);
    let mut types = Vec::new();
    let mut uses = Vec::new();
    for (n, t) in &named {
        let _ignored = crate::world::add_type(&mut types, &mut uses, n, t);
    }
    World {
        types,
        ..World::default()
    }
    .ts_type(&V::wit())
}

pub(crate) fn type_param(n: usize) -> String {
    match n {
        0 => "T".to_owned(),
        1 => "U".to_owned(),
        2 => "V".to_owned(),
        3 => "W".to_owned(),
        n => format!("T{n}"),
    }
}

pub(crate) fn is_type_param(s: &str) -> bool {
    param_index(s).is_some()
}

pub(crate) fn param_index(s: &str) -> Option<usize> {
    match s {
        "T" => Some(0),
        "U" => Some(1),
        "V" => Some(2),
        "W" => Some(3),
        s => s
            .strip_prefix('T')
            .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse().ok())
            .filter(|n| *n > 3),
    }
}

pub(crate) fn subst(name: &str, args: &[String]) -> String {
    if args.is_empty() {
        return name.to_owned();
    }
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut out = String::new();
    let mut rest = name;
    while let Some(c) = rest.chars().next() {
        if !ident(c) {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let end = rest.find(|c| !ident(c)).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        match param_index(word).and_then(|i| args.get(i)) {
            Some(a) if tail.starts_with("[]") && a.contains(" | ") => {
                out.push('(');
                out.push_str(a);
                out.push(')');
            }
            Some(a) => out.push_str(a),
            None => out.push_str(word),
        }
        rest = tail;
    }
    out
}

pub(crate) fn type_args(name: &str) -> Option<(&str, Vec<String>)> {
    let (base, rest) = name.split_once('<')?;
    let inner = rest.strip_suffix('>')?;
    let mut args = vec![];
    let mut depth = 0usize;
    let mut cur = String::new();
    let (mut quoted, mut escaped) = (false, false);
    let mut last = ' ';
    for c in inner.chars() {
        quoted ^= c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        match c {
            _ if quoted => {}
            '>' if last == '=' => {}
            '<' | '(' => depth += 1,
            '>' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(std::mem::take(&mut cur).trim().to_owned());
                continue;
            }
            _ => {}
        }
        last = c;
        cur.push(c);
    }
    args.push(cur.trim().to_owned());
    Some((base, args))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Generic<const N: usize>(pub Val);

impl<const N: usize> Value for Generic<N> {
    fn wit() -> Wit {
        Wit::Handle(type_param(N))
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        Val::lift(r, w).map(Generic)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        self.0.lower(w, wr)
    }
}

pub trait Ret: Sized {
    const AT_RUN_TIME: bool = false;

    fn wit() -> Option<Wit>;
    fn lift_ret(r: &mut Reader<'_, '_>, w: Option<&Wit>) -> Result<Self, Error>;
    fn lower_ret(&self, wr: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error>;

    fn named(_out: &mut Vec<(String, Wit)>) {}

    fn fits(&self, _w: Option<&Wit>) -> Result<(), Error> {
        Ok(())
    }
}

impl<T: Value> Ret for T {
    const AT_RUN_TIME: bool = T::AT_RUN_TIME;

    fn wit() -> Option<Wit> {
        Some(T::wit())
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        T::named(out);
    }

    fn lift_ret(r: &mut Reader<'_, '_>, w: Option<&Wit>) -> Result<Self, Error> {
        T::lift(
            r,
            w.ok_or_else(|| Error::ty("the function returned nothing"))?,
        )
    }

    fn lower_ret(&self, wr: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error> {
        self.lower(
            w.ok_or_else(|| Error::ty("a value where nothing goes"))?,
            wr,
        )
    }
}

impl Ret for () {
    fn wit() -> Option<Wit> {
        None
    }

    fn lift_ret(_: &mut Reader<'_, '_>, w: Option<&Wit>) -> Result<Self, Error> {
        match w {
            None => Ok(()),
            Some(w) => Err(Error::ty(format!("the function returned {w:?}"))),
        }
    }

    fn lower_ret(&self, _: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error> {
        match w {
            None => Ok(()),
            Some(w) => Err(Error::ty(format!("nothing where {w:?} goes"))),
        }
    }
}

pub trait Args: Sized {
    const AT_RUN_TIME: bool = false;

    fn wits() -> Vec<Wit>;
    fn lift(p: &mut Params<'_, '_>) -> Result<Self, Error>;
    fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error>;

    fn params() -> Vec<Field> {
        Self::wits()
            .into_iter()
            .enumerate()
            .map(|(i, ty)| Field::new(param_name(i), ty))
            .collect()
    }

    fn named(_out: &mut Vec<(String, Wit)>) {}

    fn unknown() -> Vec<bool> {
        vec![]
    }

    fn fits(&self, _ws: &[Wit]) -> Result<(), Error> {
        Ok(())
    }
}

pub(crate) fn param<T: Value>(name: &str) -> Field {
    Field::new(name, T::wit())
}

impl Args for () {
    fn wits() -> Vec<Wit> {
        vec![]
    }

    fn lift(_: &mut Params<'_, '_>) -> Result<Self, Error> {
        Ok(())
    }

    fn lower(&self, _: &mut ParamsOut<'_>) -> Result<(), Error> {
        Ok(())
    }
}

impl Args for Vec<Val> {
    const AT_RUN_TIME: bool = true;

    fn wits() -> Vec<Wit> {
        vec![]
    }

    fn lift(p: &mut Params<'_, '_>) -> Result<Self, Error> {
        let mut out = Vec::with_capacity(p.left());
        while p.left() > 0 {
            out.push(p.next(Val::lift)?);
        }
        Ok(out)
    }

    fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error> {
        for v in self {
            p.put(|w, wr| v.lower(w, wr))?;
        }
        Ok(())
    }

    fn fits(&self, ws: &[Wit]) -> Result<(), Error> {
        if self.len() != ws.len() {
            return Err(Error::ty(format!(
                "{} values where {} go",
                self.len(),
                ws.len()
            )));
        }
        match self.iter().zip(ws).find(|(v, w)| !conforms(v, w)) {
            Some((v, w)) => Err(Error::ty(format!("{v:?} does not fit {w:?}"))),
            None => Ok(()),
        }
    }
}

impl Ret for Option<Val> {
    const AT_RUN_TIME: bool = true;

    fn wit() -> Option<Wit> {
        None
    }

    fn lift_ret(r: &mut Reader<'_, '_>, w: Option<&Wit>) -> Result<Self, Error> {
        w.map(|w| Val::lift(r, w)).transpose()
    }

    fn lower_ret(&self, wr: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error> {
        self.fits(w)?;
        match (self, w) {
            (Some(v), Some(w)) => v.lower(w, wr),
            _ => Ok(()),
        }
    }

    fn fits(&self, w: Option<&Wit>) -> Result<(), Error> {
        match (self, w) {
            (None, None) => Ok(()),
            (Some(v), Some(w)) if conforms(v, w) => Ok(()),
            (None, Some(w)) => Err(Error::ty(format!("nothing where {w:?} goes"))),
            (Some(v), Some(w)) => Err(Error::ty(format!("{v:?} does not fit {w:?}"))),
            (Some(v), None) => Err(Error::ty(format!("{v:?} where nothing goes"))),
        }
    }
}

fn known_fields(fs: &[Field], vs: &[(String, Val)]) -> bool {
    if fs.len() == vs.len() && fs.iter().zip(vs).all(|(f, (n, _))| f.name == *n) {
        return true;
    }
    let known = |n: &str| fs.iter().any(|f| f.name == n);
    let twice = |i: usize, n: &str| vs[..i].iter().any(|(m, _)| m == n);
    vs.iter()
        .enumerate()
        .all(|(i, (n, _))| known(n) && !twice(i, n))
}

pub(crate) fn conforms(v: &Val, w: &Wit) -> bool {
    match (w, v) {
        (Wit::S8, Val::S8(_))
        | (Wit::S16, Val::S16(_))
        | (Wit::S32, Val::S32(_))
        | (Wit::U8, Val::U8(_))
        | (Wit::U16, Val::U16(_))
        | (Wit::U32, Val::U32(_))
        | (Wit::U64, Val::U64(_))
        | (Wit::F32, Val::F32(_))
        | (Wit::S64, Val::S64(_))
        | (Wit::F64, Val::F64(_))
        | (Wit::Bool, Val::Bool(_))
        | (Wit::String, Val::String(_))
        | (Wit::Handle(_), Val::Handle(_))
        | (Wit::Decimal, Val::Decimal(_))
        | (Wit::Places, Val::Places(_))
        | (Wit::Date(DateKind::PlainDate), Val::PlainDate(_))
        | (Wit::Date(DateKind::PlainTime), Val::PlainTime(_))
        | (Wit::Date(DateKind::PlainDateTime), Val::PlainDateTime(_))
        | (Wit::Date(DateKind::Instant), Val::Instant(_))
        | (Wit::Date(DateKind::ZonedDateTime), Val::ZonedDateTime(_))
        | (Wit::Date(DateKind::Duration), Val::Duration(_)) => true,
        (Wit::Tuple(ws), Val::Tuple(vs)) => {
            ws.len() == vs.len() && vs.iter().zip(ws).all(|(v, w)| conforms(v, w))
        }
        (Wit::Set(t), Val::Set(vs)) => vs.iter().all(|v| conforms(v, t)) && apart(vs.iter()),
        (Wit::Map(kind, k, v), Val::Map(es)) => {
            es.iter().all(|(a, b)| conforms(a, k) && conforms(b, v))
                && apart(es.iter().map(|(a, _)| a))
                && match (kind, &**k) {
                    (MapKind::Record, Wit::Enum(_, cs)) => cs.len() == es.len(),
                    _ => true,
                }
        }
        (Wit::Func(ft), Val::Func(f)) => **ft == *f.ty,
        (Wit::Enum(_, cases), Val::Enum(c)) => cases.contains(c),
        (Wit::List(t), Val::List(xs)) => xs.iter().all(|x| conforms(x, t)),
        (Wit::Option(t), Val::Option(o)) => o.as_deref().is_none_or(|x| conforms(x, t)),
        (Wit::Record(fs), Val::Record(vs)) => {
            known_fields(fs, vs)
                && fs
                    .iter()
                    .all(|f| match vs.iter().find(|(m, _)| *m == f.name) {
                        Some((_, x)) => conforms(x, &f.ty),
                        None => f.is_optional(),
                    })
        }
        (Wit::Tagged(_, _, cs), Val::Tagged(k, vs)) => cs
            .iter()
            .any(|(c, fs)| c == k && conforms(&Val::Record(vs.clone()), &Wit::Record(fs.clone()))),
        _ => false,
    }
}

macro_rules! args {
    ($($v:ident: $t:ident),*) => {
        impl<$($t: Value),*> Args for ($($t,)*) {
            fn wits() -> Vec<Wit> {
                vec![$($t::wit()),*]
            }

            fn params() -> Vec<Field> {
                vec![$(param::<$t>(stringify!($v))),*]
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                $($t::named(out);)*
            }

            fn unknown() -> Vec<bool> {
                vec![$($t::AT_RUN_TIME),*]
            }

            fn lift(p: &mut Params<'_, '_>) -> Result<Self, Error> {
                Ok(($(p.next(|r, w| $t::lift(r, w))?,)*))
            }

            fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error> {
                let ($($v,)*) = self;
                $(p.put(|w, wr| $v.lower(w, wr))?;)*
                Ok(())
            }
        }
    };
}

args!(a: A);
args!(a: A, b: B);
args!(a: A, b: B, c: C);
args!(a: A, b: B, c: C, d: D);
args!(a: A, b: B, c: C, d: D, e: E);
args!(a: A, b: B, c: C, d: D, e: E, f: F);
args!(a: A, b: B, c: C, d: D, e: E, f: F, g: G);
args!(a: A, b: B, c: C, d: D, e: E, f: F, g: G, h: H);

macro_rules! scalar {
    ($t:ty, $wit:ident, $m:ident) => {
        impl Value for $t {
            fn wit() -> Wit {
                Wit::$wit
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                r.$m(w)
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                wr.$m(w, *self)
            }
        }
    };
}

scalar!(i8, S8, s8);
scalar!(i16, S16, s16);
scalar!(i32, S32, s32);
scalar!(u16, U16, u16);
scalar!(u32, U32, u32);
scalar!(u64, U64, u64);
scalar!(f32, F32, f32);
scalar!(i64, S64, s64);
scalar!(f64, F64, f64);
scalar!(bool, Bool, bool);
scalar!(Decimal, Decimal, decimal);
scalar!(Places, Places, places);

impl Value for u8 {
    fn wit() -> Wit {
        Wit::U8
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        r.u8(w)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.u8(w, *self)
    }

    fn lift_list(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Vec<Self>, Error> {
        r.bytes(w)
    }

    fn lower_list(list: &[Self], w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.bytes(w, list)
    }
}

impl Value for String {
    fn wit() -> Wit {
        Wit::String
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        r.string(w)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.string(w, self)
    }
}

impl<T: Value> Value for Vec<T> {
    fn wit() -> Wit {
        Wit::List(Box::new(T::wit()))
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        T::named(out);
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        T::lift_list(r, w)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        T::lower_list(self, w, wr)
    }
}

impl<T: Value> Value for Option<T> {
    fn wit() -> Wit {
        Wit::Option(Box::new(T::wit()))
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        T::named(out);
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        r.option(w, |r, w| T::lift(r, w))
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.option(w, self.as_ref(), T::lower)
    }
}

fn lower_fields(
    fs: &[Field],
    vs: &[(String, Val)],
    w: &Wit,
    wr: &mut Writer<'_>,
) -> Result<(), Error> {
    wr.record(w, |name, fw, wr| {
        if let Some((_, v)) = vs.iter().find(|(n, _)| n == name) {
            return v.lower(fw, wr);
        }
        if fs.iter().any(|f| f.name == name && f.is_optional()) {
            return Val::Option(None).lower(fw, wr);
        }
        Err(Error::ty(format!("no field `{name}`")))
    })
}

impl Val {
    pub fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        Ok(match w {
            Wit::S8 => Val::S8(r.s8(w)?),
            Wit::S16 => Val::S16(r.s16(w)?),
            Wit::S32 => Val::S32(r.s32(w)?),
            Wit::U8 => Val::U8(r.u8(w)?),
            Wit::U16 => Val::U16(r.u16(w)?),
            Wit::U32 => Val::U32(r.u32(w)?),
            Wit::U64 => Val::U64(r.u64(w)?),
            Wit::F32 => Val::F32(r.f32(w)?),
            Wit::S64 => Val::S64(r.s64(w)?),
            Wit::F64 => Val::F64(r.f64(w)?),
            Wit::Bool => Val::Bool(r.bool(w)?),
            Wit::Decimal => Val::Decimal(r.decimal(w)?),
            Wit::Places => Val::Places(r.places(w)?),
            Wit::Enum(..) => Val::Enum(r.case(w)?.to_owned()),
            Wit::String => Val::String(r.string(w)?),
            Wit::List(_) => Val::List(r.list(w, Val::lift)?),
            Wit::Record(_) => {
                let mut out = Vec::new();
                r.record(w, |name, w, r| {
                    out.push((name.to_owned(), Val::lift(r, w)?));
                    Ok(())
                })?;
                Val::Record(out)
            }
            Wit::Option(_) => Val::Option(r.option(w, Val::lift)?.map(Box::new)),
            Wit::Tuple(_) => {
                let mut out = Vec::new();
                r.tuple(w, |w, r| {
                    out.push(Val::lift(r, w)?);
                    Ok(())
                })?;
                Val::Tuple(out)
            }
            Wit::Set(_) => {
                let keys = r.set(w, Val::lift)?;
                each_once(keys.iter())?;
                Val::Set(keys)
            }
            Wit::Map(..) => {
                let entries = r.map(w, &mut Val::lift, &mut Val::lift)?;
                each_once(entries.iter().map(|(k, _)| k))?;
                Val::Map(entries)
            }
            Wit::Date(DateKind::PlainDate) => Val::PlainDate(r.plain_date(w)?),
            Wit::Date(DateKind::PlainTime) => Val::PlainTime(r.plain_time(w)?),
            Wit::Date(DateKind::PlainDateTime) => Val::PlainDateTime(r.plain_date_time(w)?),
            Wit::Date(DateKind::Instant) => Val::Instant(r.instant(w)?),
            Wit::Date(DateKind::ZonedDateTime) => Val::ZonedDateTime(r.zoned_date_time(w)?),
            Wit::Date(DateKind::Duration) => Val::Duration(r.duration(w)?.fieldwise()),
            Wit::Handle(_) => Val::Handle(r.handle(w)?),
            Wit::Func(_) => Val::Func(r.func(w)?),
            Wit::Tagged(..) => r.tagged(w, |k, w, r| {
                let Val::Record(fs) = Val::lift(r, w)? else {
                    return Err(Error::ty("a case's fields are a record"));
                };
                Ok(Val::Tagged(k.to_owned(), fs))
            })?,
        })
    }

    pub fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        match (w, self) {
            (Wit::S8, Val::S8(x)) => wr.s8(w, *x),
            (Wit::S16, Val::S16(x)) => wr.s16(w, *x),
            (Wit::S32, Val::S32(x)) => wr.s32(w, *x),
            (Wit::U8, Val::U8(x)) => wr.u8(w, *x),
            (Wit::U16, Val::U16(x)) => wr.u16(w, *x),
            (Wit::U32, Val::U32(x)) => wr.u32(w, *x),
            (Wit::U64, Val::U64(x)) => wr.u64(w, *x),
            (Wit::F32, Val::F32(x)) => wr.f32(w, *x),
            (Wit::S64, Val::S64(x)) => wr.s64(w, *x),
            (Wit::F64, Val::F64(x)) => wr.f64(w, *x),
            (Wit::Bool, Val::Bool(x)) => wr.bool(w, *x),
            (Wit::Decimal, Val::Decimal(d)) => wr.decimal(w, *d),
            (Wit::Places, Val::Places(n)) => wr.places(w, *n),
            (Wit::Enum(..), Val::Enum(x)) => wr.case(w, x),
            (Wit::String, Val::String(s)) => wr.string(w, s),
            (Wit::List(_), Val::List(xs)) => wr.list(w, xs.iter(), Val::lower),
            (Wit::Record(fs), Val::Record(vs)) if known_fields(fs, vs) => {
                lower_fields(fs, vs, w, wr)
            }
            (Wit::Option(_), Val::Option(o)) => wr.option(w, o.as_deref(), Val::lower),
            (Wit::Tuple(ws), Val::Tuple(vs)) if ws.len() == vs.len() => {
                let mut vs = vs.iter();
                wr.tuple(w, |w, wr| vs.next().map_or(Ok(()), |v| v.lower(w, wr)))
            }
            (Wit::Set(_), Val::Set(vs)) if apart(vs.iter()) => wr.set(w, vs.iter(), Val::lower),
            (Wit::Map(..), Val::Map(es)) if apart(es.iter().map(|(k, _)| k)) => wr.map(
                w,
                es.iter().map(|(k, v)| (k, v)),
                &mut Val::lower,
                &mut Val::lower,
            ),
            (Wit::Date(_), Val::PlainDate(d)) => wr.plain_date(w, *d),
            (Wit::Date(_), Val::PlainTime(t)) => wr.plain_time(w, *t),
            (Wit::Date(_), Val::PlainDateTime(t)) => wr.plain_date_time(w, *t),
            (Wit::Date(_), Val::Instant(t)) => wr.instant(w, *t),
            (Wit::Date(_), Val::ZonedDateTime(z)) => wr.zoned_date_time(w, z),
            (Wit::Date(_), Val::Duration(s)) => wr.duration(w, &s.0),
            (Wit::Handle(_), Val::Handle(h)) => wr.handle(w, *h),
            (Wit::Func(_), Val::Func(f)) => wr.func(w, f),
            (Wit::Tagged(_, _, cs), Val::Tagged(k, vs))
                if let Some((_, fs)) = cs.iter().find(|(c, fs)| c == k && known_fields(fs, vs)) =>
            {
                wr.tagged(w, k, |w, wr| lower_fields(fs, vs, w, wr))
            }
            _ => Err(Error::ty(format!("{self:?} does not fit {w:?}"))),
        }
    }
}

fn names<'a>(xs: impl Iterator<Item = &'a String>) -> Option<HashSet<&'a str>> {
    let mut out = HashSet::new();
    for x in xs {
        if !out.insert(x.as_str()) {
            return None;
        }
    }
    Some(out)
}

pub(crate) fn same(a: &Wit, b: &Wit) -> bool {
    match (a, b) {
        (Wit::List(x), Wit::List(y))
        | (Wit::Option(x), Wit::Option(y))
        | (Wit::Set(x), Wit::Set(y)) => same(x, y),
        (Wit::Tuple(xs), Wit::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same(x, y))
        }
        (Wit::Map(m, j, x), Wit::Map(n, k, y)) => m == n && same(j, k) && same(x, y),
        (Wit::Record(xs), Wit::Record(ys)) => {
            let ys: HashMap<&str, &Wit> = ys.iter().map(|y| (y.name.as_str(), &y.ty)).collect();
            names(xs.iter().map(|x| &x.name)).is_some()
                && xs.len() == ys.len()
                && xs
                    .iter()
                    .all(|x| ys.get(x.name.as_str()).is_some_and(|y| same(&x.ty, y)))
        }
        (Wit::Enum(_, xs), Wit::Enum(_, ys)) => {
            let (xs, ys) = (names(xs.iter()), names(ys.iter()));
            xs.is_some() && xs == ys
        }
        (Wit::Tagged(_, s, xs), Wit::Tagged(_, t, ys)) if s == t => {
            names(xs.iter().map(|(k, _)| k)).is_some()
                && xs.len() == ys.len()
                && xs.iter().all(|(k, fs)| {
                    ys.iter().find(|(j, _)| j == k).is_some_and(|(_, gs)| {
                        same(&Wit::Record(fs.clone()), &Wit::Record(gs.clone()))
                    })
                })
        }
        (Wit::Func(x), Wit::Func(y)) => {
            x.is_async == y.is_async
                && x.params.len() == y.params.len()
                && x.params
                    .iter()
                    .zip(&y.params)
                    .all(|(p, q)| same(&p.ty, &q.ty))
                && match (&x.result, &y.result) {
                    (None, None) => true,
                    (Some(p), Some(q)) => same(p, q),
                    _ => false,
                }
        }
        _ => a == b,
    }
}

pub(crate) fn fit(host: &Wit, prog: &Wit, args: &[String], bound: &mut Vec<Option<Wit>>) -> bool {
    match (host, prog) {
        (Wit::Handle(p), _) if let Some(i) = param_index(p) => {
            if bound.len() <= i {
                bound.resize(i + 1, None);
            }
            match &bound[i] {
                Some(b) => same(b, prog),
                None => {
                    bound[i] = Some(prog.clone());
                    true
                }
            }
        }
        (Wit::Handle(n), Wit::Handle(m)) => subst(n, args) == *m,
        (Wit::List(x), Wit::List(y))
        | (Wit::Option(x), Wit::Option(y))
        | (Wit::Set(x), Wit::Set(y)) => fit(x, y, args, bound),
        (Wit::Tuple(xs), Wit::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| fit(x, y, args, bound))
        }
        (Wit::Map(m, j, x), Wit::Map(n, k, y)) => {
            m == n && fit(j, k, args, bound) && fit(x, y, args, bound)
        }
        (Wit::Record(xs), Wit::Record(ys)) => {
            names(xs.iter().map(|x| &x.name)).is_some()
                && xs.len() == ys.len()
                && xs.iter().all(|x| {
                    ys.iter()
                        .find(|y| y.name == x.name)
                        .is_some_and(|y| fit(&x.ty, &y.ty, args, bound))
                })
        }
        (Wit::Tagged(_, s, xs), Wit::Tagged(_, t, ys)) if s == t => {
            names(xs.iter().map(|(k, _)| k)).is_some()
                && xs.len() == ys.len()
                && xs.iter().all(|(k, fs)| {
                    ys.iter().find(|(j, _)| j == k).is_some_and(|(_, gs)| {
                        fit(
                            &Wit::Record(fs.clone()),
                            &Wit::Record(gs.clone()),
                            args,
                            bound,
                        )
                    })
                })
        }
        (Wit::Func(x), Wit::Func(y)) => {
            x.is_async == y.is_async
                && x.params.len() == y.params.len()
                && x.params
                    .iter()
                    .zip(&y.params)
                    .all(|(p, q)| fit(&p.ty, &q.ty, args, bound))
                && match (&x.result, &y.result) {
                    (None, None) => true,
                    (Some(p), Some(q)) => fit(p, q, args, bound),
                    _ => false,
                }
        }
        _ => same(host, prog),
    }
}

pub(crate) fn fit_all(
    host: &[Wit],
    host_ret: Option<&Wit>,
    prog: &[Wit],
    prog_ret: Option<&Wit>,
    args: &[String],
) -> bool {
    let mut bound = Vec::new();
    host.len() == prog.len()
        && host
            .iter()
            .zip(prog)
            .all(|(a, b)| fit(a, b, args, &mut bound))
        && match (host_ret, prog_ret) {
            (None, None) => true,
            (Some(a), Some(b)) => fit(a, b, args, &mut bound),
            _ => false,
        }
}

pub(crate) fn arity(ws: &[&Wit]) -> usize {
    fn walk(w: &Wit, n: &mut usize) {
        match w {
            Wit::Handle(h) => {
                for word in h.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')) {
                    if let Some(i) = param_index(word) {
                        *n = (*n).max(i + 1);
                    }
                }
            }
            Wit::List(t) | Wit::Option(t) | Wit::Set(t) => walk(t, n),
            Wit::Tuple(ts) => ts.iter().for_each(|t| walk(t, n)),
            Wit::Map(_, k, v) => {
                walk(k, n);
                walk(v, n);
            }
            Wit::Record(fs) => fs.iter().for_each(|f| walk(&f.ty, n)),
            Wit::Tagged(_, _, cs) => cs
                .iter()
                .flat_map(|(_, fs)| fs)
                .for_each(|f| walk(&f.ty, n)),
            Wit::Func(f) => f
                .params
                .iter()
                .map(|p| &p.ty)
                .chain(&f.result)
                .for_each(|t| walk(t, n)),
            _ => {}
        }
    }
    let mut n = 0;
    for w in ws {
        walk(w, &mut n);
    }
    n
}
