use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;

use jiff::civil::{Date, DateTime, Time};
use jiff::{SpanFieldwise, Timestamp, ZonedDateTime};
use rust_decimal::Decimal;
use tsw::{Class, DateKind, Field, FuncType, Kind, Kinds, MAX_DEEP, Pairs, Tree, Wit, param_name};

use crate::abi::{Params, ParamsOut, Reader, Writer};
use crate::collections::{apart, each_once, key_count};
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

pub trait Value: Sized + 'static {
    const AT_RUN_TIME: bool = false;
    const ANY_KIND: bool = false;

    fn wit() -> Wit;

    fn takes(kind: &Kind<'_>) -> bool {
        let w = Self::wit();
        let is = |w: &Wit| Kind::of(w, &[]).is_some_and(|own| own.same(kind));
        match &*w.opened() {
            Wit::Union(kinds) => kinds.members().iter().any(is),
            w => is(w),
        }
    }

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
    let arg = |w: &str| args.get(param_index(w)?).map(String::as_str);
    tsw::fill_name(name, arg)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Generic<const N: usize>(pub Val);

impl<const N: usize> Value for Generic<N> {
    const ANY_KIND: bool = true;

    fn wit() -> Wit {
        Wit::Handle(type_param(N))
    }

    fn takes(_: &Kind<'_>) -> bool {
        true
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        Val::lift(r, w).map(Generic)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        self.0.lower(w, wr)
    }
}

pub trait Ret: Sized + 'static {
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

fn never_gives() -> Error {
    Error::ty("a function whose result is `never` returned: it always gives an error")
}

impl Ret for Infallible {
    fn wit() -> Option<Wit> {
        Some(Wit::Never)
    }

    fn lift_ret(_: &mut Reader<'_, '_>, _: Option<&Wit>) -> Result<Self, Error> {
        Err(never_gives())
    }

    fn lower_ret(&self, _: &mut Writer<'_>, _: Option<&Wit>) -> Result<(), Error> {
        match *self {}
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

pub trait Args: Sized + 'static {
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
        match w {
            Some(Wit::Never) => Err(never_gives()),
            w => w.map(|w| Val::lift(r, w)).transpose(),
        }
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
            (_, Some(Wit::Never)) => Err(never_gives()),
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

fn class_of(v: &Val) -> Option<Class> {
    Some(match v {
        Val::S8(_)
        | Val::S16(_)
        | Val::S32(_)
        | Val::S64(_)
        | Val::U8(_)
        | Val::U16(_)
        | Val::U32(_)
        | Val::U64(_)
        | Val::F32(_)
        | Val::F64(_) => Class::Number,
        Val::Bool(_) => Class::Flag,
        Val::String(_) | Val::Enum(_) => Class::Text,
        Val::List(_) | Val::Tuple(_) => Class::List,
        Val::Record(_) | Val::Tagged(..) => Class::Shape,
        Val::Handle(_) => Class::Handle,
        Val::Func(_) => Class::Func,
        Val::Decimal(_) => Class::Decimal,
        Val::Map(_) => Class::Map,
        Val::Set(_) => Class::Set,
        Val::PlainDate(_) => Class::Date(DateKind::PlainDate),
        Val::PlainTime(_) => Class::Date(DateKind::PlainTime),
        Val::PlainDateTime(_) => Class::Date(DateKind::PlainDateTime),
        Val::Instant(_) => Class::Date(DateKind::Instant),
        Val::ZonedDateTime(_) => Class::Date(DateKind::ZonedDateTime),
        Val::Duration(_) => Class::Date(DateKind::Duration),
        Val::Option(_) | Val::Places(_) => return None,
    })
}

fn is_kind(v: &Val, kind: &Kind<'_>) -> bool {
    class_of(v) == Some(kind.class())
        && match (kind.fields(), v) {
            (Some(fs), Val::Record(vs)) => {
                let there = |f: &Field| f.is_optional() || vs.iter().any(|(n, _)| *n == f.name);
                known_fields(fs, vs) && fs.iter().all(there)
            }
            _ => true,
        }
}

pub(crate) fn conforms(v: &Val, w: &Wit) -> bool {
    Conforming::default().to(v, w)
}

#[derive(Clone, Copy, Default)]
struct Conforming<'t> {
    tree: Option<&'t Tree>,
    depth: u32,
}

impl Conforming<'_> {
    fn to(self, v: &Val, w: &Wit) -> bool {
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
            | (Wit::Places, Val::Places(_)) => true,
            (Wit::Date(kind), v) => class_of(v) == Some(Class::Date(*kind)),
            (Wit::Tuple(ws), Val::Tuple(vs)) => {
                ws.len() == vs.len() && vs.iter().zip(ws).all(|(v, w)| self.to(v, w))
            }
            (Wit::Set(t), Val::Set(vs)) => vs.iter().all(|v| self.to(v, t)) && apart(vs.iter()),
            (Wit::Map(kind, k, v), Val::Map(es)) => {
                es.iter().all(|(a, b)| self.to(a, k) && self.to(b, v))
                    && apart(es.iter().map(|(a, _)| a))
                    && key_count(*kind, k).is_none_or(|all| all == es.len())
            }
            (Wit::Form(all), Val::String(s)) => all.has(s),
            (Wit::Choice(c), Val::S64(x)) => c.base() == Wit::S64 && c.has_whole(*x),
            (Wit::Choice(c), Val::F64(x)) => c.base() == Wit::F64 && c.has(*x),
            (Wit::Func(_), Val::Func(f)) => {
                let own = Wit::Func(Box::new((*f.ty).clone()));
                match self.tree {
                    Some(t) => fits_alone(&own, &t.close(w)),
                    None => fits_alone(&own, w),
                }
            }
            (Wit::Enum(_, cases), Val::Enum(c)) => cases.contains(c),
            (Wit::List(t), Val::List(xs)) => xs.iter().all(|x| self.to(x, t)),
            (Wit::Option(t), Val::Option(o)) => o.as_deref().is_none_or(|x| self.to(x, t)),
            (Wit::Record(fs), Val::Record(vs)) => self.to_fields(vs, fs),
            (Wit::Tagged(_, _, cs), Val::Tagged(k, vs)) => {
                cs.iter().any(|(c, fs)| c == k && self.to_fields(vs, fs))
            }
            (Wit::Union(kinds), v) => {
                let defs = self.tree.map_or(&[][..], Tree::defs);
                let mut all = kinds.members().iter();
                all.find(|w| Kind::of(w, defs).is_some_and(|kind| is_kind(v, &kind)))
                    .is_some_and(|w| self.to(v, w))
            }
            (Wit::Tree(t), v) => self.inside(v, t, t.def()),
            (Wit::Node(i), v) => {
                let def = self
                    .tree
                    .and_then(|t| Some((t, t.defs().get(*i as usize)?)));
                def.is_some_and(|(t, def)| self.inside(v, t, def))
            }
            _ => false,
        }
    }

    fn inside(self, v: &Val, tree: &Tree, def: &Wit) -> bool {
        self.depth >= MAX_DEEP
            || Conforming {
                tree: Some(tree),
                depth: self.depth + 1,
            }
            .to(v, def)
    }

    fn to_fields(self, vs: &[(String, Val)], fs: &[Field]) -> bool {
        known_fields(fs, vs)
            && fs
                .iter()
                .all(|f| match vs.iter().find(|(m, _)| *m == f.name) {
                    Some((_, x)) => self.to(x, &f.ty),
                    None => f.is_optional(),
                })
    }
}

fn fits_alone(host: &Wit, prog: &Wit) -> bool {
    Fitting::new(&[]).fit(host, prog)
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
        scalar!($t, $wit, $m, Some(Class::Number));
    };
    ($t:ty, $wit:ident, $m:ident, $class:expr) => {
        impl Value for $t {
            fn wit() -> Wit {
                Wit::$wit
            }

            fn takes(kind: &Kind<'_>) -> bool {
                $class == Some(kind.class())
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
scalar!(bool, Bool, bool, Some(Class::Flag));
scalar!(Decimal, Decimal, decimal, Some(Class::Decimal));
scalar!(Places, Places, places, None::<Class>);

impl Value for u8 {
    fn wit() -> Wit {
        Wit::U8
    }

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Number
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

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::Text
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

    fn takes(kind: &Kind<'_>) -> bool {
        kind.class() == Class::List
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

    fn takes(_: &Kind<'_>) -> bool {
        false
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

impl<T: Value> Value for Box<T> {
    const AT_RUN_TIME: bool = T::AT_RUN_TIME;
    const ANY_KIND: bool = T::ANY_KIND;

    fn wit() -> Wit {
        T::wit()
    }

    fn takes(kind: &Kind<'_>) -> bool {
        T::takes(kind)
    }

    fn named(out: &mut Vec<(String, Wit)>) {
        T::named(out);
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        T::lift(r, w).map(Box::new)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        T::lower(self, w, wr)
    }
}

fn lower_fields(fs: &[Field], vs: &[(String, Val)], wr: &mut Writer<'_>) -> Result<(), Error> {
    wr.fields(fs, |name, fw, wr| {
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
        match w {
            Wit::List(_) => r.list(w, Val::lift).map(Val::List),
            Wit::Option(_) => {
                let v = r.option(w, Val::lift)?;
                Ok(Val::Option(v.map(Box::new)))
            }
            Wit::Record(fs) => Val::lift_fields(r, fs).map(Val::Record),
            Wit::Tagged(..) => r.tagged(w, |k, fs, r| {
                let fs = Val::lift_fields(r, fs)?;
                Ok(Val::Tagged(k.to_owned(), fs))
            }),
            Wit::Tuple(_) => Val::lift_tuple(r, w),
            Wit::Set(_) => Val::lift_set(r, w),
            Wit::Map(..) => Val::lift_map(r, w),
            Wit::Union(_) => r.union(w, |_, w, r| Val::lift(r, w)),
            Wit::Tree(_) | Wit::Node(_) => r.tree(w, Val::lift),
            Wit::Date(kind) => Val::lift_date(*kind, r, w),
            _ => Val::lift_plain(r, w),
        }
    }

    fn lift_fields(r: &mut Reader<'_, '_>, fs: &[Field]) -> Result<Vec<(String, Val)>, Error> {
        let mut out = Vec::new();
        r.fields(fs, |name, w, r| {
            let v = Val::lift(r, w)?;
            out.push((name.to_owned(), v));
            Ok(())
        })?;
        Ok(out)
    }

    fn lift_tuple(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        let mut out = Vec::new();
        r.tuple(w, |w, r| {
            out.push(Val::lift(r, w)?);
            Ok(())
        })?;
        Ok(Val::Tuple(out))
    }

    fn lift_set(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        let keys = r.set(w, Val::lift)?;
        each_once(keys.iter())?;
        Ok(Val::Set(keys))
    }

    fn lift_map(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        let entries = r.map(w, &mut Val::lift, &mut Val::lift)?;
        each_once(entries.iter().map(|(k, _)| k))?;
        Ok(Val::Map(entries))
    }

    fn lift_date(kind: DateKind, r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        Ok(match kind {
            DateKind::PlainDate => Val::PlainDate(r.plain_date(w)?),
            DateKind::PlainTime => Val::PlainTime(r.plain_time(w)?),
            DateKind::PlainDateTime => Val::PlainDateTime(r.plain_date_time(w)?),
            DateKind::Instant => Val::Instant(r.instant(w)?),
            DateKind::ZonedDateTime => Val::ZonedDateTime(r.zoned_date_time(w)?),
            DateKind::Duration => Val::Duration(r.duration(w)?.fieldwise()),
        })
    }

    fn lift_plain(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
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
            Wit::Choice(c) if c.base() == Wit::S64 => Val::S64(r.s64(w)?),
            Wit::Choice(_) => Val::F64(r.f64(w)?),
            Wit::Handle(_) => Val::Handle(r.handle(w)?),
            Wit::Func(_) => Val::Func(r.func(w)?),
            w => Val::String(r.string(w)?),
        })
    }

    pub fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        match (w, self) {
            (Wit::List(_), Val::List(xs)) => wr.list(w, xs.iter(), Val::lower),
            (Wit::Option(_), Val::Option(o)) => wr.option(w, o.as_deref(), Val::lower),
            (Wit::Record(fs), Val::Record(vs)) if known_fields(fs, vs) => lower_fields(fs, vs, wr),
            (Wit::Tagged(_, _, cs), Val::Tagged(k, vs)) if has_case(cs, k, vs) => {
                wr.tagged(w, k, |fs, wr| lower_fields(fs, vs, wr))
            }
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
            (Wit::Union(_), v) => wr.union(w, &|kind| is_kind(v, kind), |w, wr| v.lower(w, wr)),
            (Wit::Tree(_) | Wit::Node(_), v) => wr.tree(w, |w, wr| v.lower(w, wr)),
            _ => self.lower_plain(w, wr),
        }
    }

    fn lower_plain(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        match (w, self) {
            (Wit::S8, Val::S8(x)) => wr.s8(w, *x),
            (Wit::S16, Val::S16(x)) => wr.s16(w, *x),
            (Wit::S32, Val::S32(x)) => wr.s32(w, *x),
            (Wit::U8, Val::U8(x)) => wr.u8(w, *x),
            (Wit::U16, Val::U16(x)) => wr.u16(w, *x),
            (Wit::U32, Val::U32(x)) => wr.u32(w, *x),
            (Wit::U64, Val::U64(x)) => wr.u64(w, *x),
            (Wit::F32, Val::F32(x)) => wr.f32(w, *x),
            (Wit::S64 | Wit::Choice(_), Val::S64(x)) => wr.s64(w, *x),
            (Wit::F64 | Wit::Choice(_), Val::F64(x)) => wr.f64(w, *x),
            (Wit::Bool, Val::Bool(x)) => wr.bool(w, *x),
            (Wit::Decimal, Val::Decimal(d)) => wr.decimal(w, *d),
            (Wit::Places, Val::Places(n)) => wr.places(w, *n),
            (Wit::Enum(..), Val::Enum(x)) => wr.case(w, x),
            (Wit::String | Wit::Form(_), Val::String(s)) => wr.string(w, s),
            (Wit::Date(_), Val::PlainDate(d)) => wr.plain_date(w, *d),
            (Wit::Date(_), Val::PlainTime(t)) => wr.plain_time(w, *t),
            (Wit::Date(_), Val::PlainDateTime(t)) => wr.plain_date_time(w, *t),
            (Wit::Date(_), Val::Instant(t)) => wr.instant(w, *t),
            (Wit::Date(_), Val::ZonedDateTime(z)) => wr.zoned_date_time(w, z),
            (Wit::Date(_), Val::Duration(s)) => wr.duration(w, &s.0),
            (Wit::Handle(_), Val::Handle(h)) => wr.handle(w, *h),
            (Wit::Func(_), Val::Func(f)) => wr.func(w, f),
            _ => Err(Error::ty(format!("{self:?} does not fit {w:?}"))),
        }
    }
}

fn has_case(cs: &[(String, Vec<Field>)], kind: &str, vs: &[(String, Val)]) -> bool {
    cs.iter().any(|(k, fs)| k == kind && known_fields(fs, vs))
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

fn same(a: &Wit, b: &Wit) -> bool {
    Same::default().same(a, b)
}

#[derive(Default)]
struct Same(Pairs);

impl Same {
    fn same(&mut self, a: &Wit, b: &Wit) -> bool {
        match (a, b) {
            (Wit::Tree(x), Wit::Tree(y)) => self.0.met(a, b) || self.same(&x.body(), &y.body()),
            (Wit::List(x), Wit::List(y))
            | (Wit::Option(x), Wit::Option(y))
            | (Wit::Set(x), Wit::Set(y)) => self.same(x, y),
            (Wit::Tuple(xs), Wit::Tuple(ys)) => self.same_all(xs, ys),
            (Wit::Union(xs), Wit::Union(ys)) => self.same_all(xs.members(), ys.members()),
            (Wit::Map(m, j, x), Wit::Map(n, k, y)) => m == n && self.same(j, k) && self.same(x, y),
            (Wit::Record(xs), Wit::Record(ys)) => self.same_fields(xs, ys),
            (Wit::Enum(_, xs), Wit::Enum(_, ys)) => {
                let (xs, ys) = (names(xs.iter()), names(ys.iter()));
                xs.is_some() && xs == ys
            }
            (Wit::Tagged(_, s, xs), Wit::Tagged(_, t, ys)) if s == t => {
                each_kind(xs, ys, |a, b| self.same_fields(a, b))
            }
            (Wit::Func(x), Wit::Func(y)) => {
                x.is_async == y.is_async
                    && x.params.len() == y.params.len()
                    && x.params
                        .iter()
                        .zip(&y.params)
                        .all(|(p, q)| self.same(&p.ty, &q.ty))
                    && match (&x.result, &y.result) {
                        (None, None) => true,
                        (Some(p), Some(q)) => self.same(p, q),
                        _ => false,
                    }
            }
            _ => a == b,
        }
    }

    fn same_all(&mut self, xs: &[Wit], ys: &[Wit]) -> bool {
        xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.same(x, y))
    }

    fn same_fields(&mut self, xs: &[Field], ys: &[Field]) -> bool {
        each_field(xs, ys, |x, y| self.same(x, y))
    }
}

fn each_field(xs: &[Field], ys: &[Field], mut f: impl FnMut(&Wit, &Wit) -> bool) -> bool {
    let ys: HashMap<&str, &Wit> = ys.iter().map(|y| (y.name.as_str(), &y.ty)).collect();
    names(xs.iter().map(|x| &x.name)).is_some()
        && xs.len() == ys.len()
        && xs
            .iter()
            .all(|x| ys.get(x.name.as_str()).is_some_and(|y| f(&x.ty, y)))
}

type Cases = [(String, Vec<Field>)];

fn each_kind(xs: &Cases, ys: &Cases, mut f: impl FnMut(&[Field], &[Field]) -> bool) -> bool {
    names(xs.iter().map(|(k, _)| k)).is_some()
        && xs.len() == ys.len()
        && xs.iter().all(|(k, a)| {
            ys.iter()
                .find(|(j, _)| j == k)
                .is_some_and(|(_, b)| f(a, b))
        })
}

struct Fitting<'a> {
    args: &'a [String],
    bound: Vec<Option<Wit>>,
    met: Pairs,
}

impl<'a> Fitting<'a> {
    fn new(args: &'a [String]) -> Fitting<'a> {
        Fitting {
            args,
            bound: vec![],
            met: Pairs::default(),
        }
    }

    fn fit(&mut self, host: &Wit, prog: &Wit) -> bool {
        match (host, prog) {
            (Wit::Handle(p), _) if let Some(i) = param_index(p) => {
                if self.bound.len() <= i {
                    self.bound.resize(i + 1, None);
                }
                match &self.bound[i] {
                    Some(b) => same(b, prog),
                    None => {
                        self.bound[i] = Some(prog.clone());
                        true
                    }
                }
            }
            (Wit::Handle(n), Wit::Handle(m)) => subst(n, self.args) == *m,
            (Wit::S64 | Wit::F64, Wit::Choice(c)) => c.base() == *host,
            (Wit::String, Wit::Form(_)) => true,
            (Wit::Tree(x), Wit::Tree(y)) => {
                self.met.met(host, prog) || self.fit(&x.body(), &y.body())
            }
            (Wit::List(x), Wit::List(y))
            | (Wit::Option(x), Wit::Option(y))
            | (Wit::Set(x), Wit::Set(y)) => self.fit(x, y),
            (Wit::Tuple(xs), Wit::Tuple(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.fit(x, y))
            }
            (Wit::Union(xs), prog) => self.fit_kinds(xs, prog),
            (Wit::Map(m, j, x), Wit::Map(n, k, y)) => m == n && self.fit(j, k) && self.fit(x, y),
            (Wit::Record(xs), Wit::Record(ys)) => each_field(xs, ys, |x, y| self.fit(x, y)),
            (Wit::Tagged(_, s, xs), Wit::Tagged(_, t, ys)) if s == t => {
                each_kind(xs, ys, |a, b| each_field(a, b, |x, y| self.fit(x, y)))
            }
            (Wit::Func(x), Wit::Func(y)) => {
                x.is_async == y.is_async
                    && x.params.len() == y.params.len()
                    && x.params
                        .iter()
                        .zip(&y.params)
                        .all(|(p, q)| self.fit(&p.ty, &q.ty))
                    && match (&x.result, &y.result) {
                        (None, None) => true,
                        (Some(p), Some(q)) => self.fit(p, q),
                        _ => false,
                    }
            }
            _ => same(host, prog),
        }
    }

    fn fit_kinds(&mut self, xs: &Kinds, prog: &Wit) -> bool {
        let Wit::Union(ys) = prog else {
            return false;
        };
        let mut left: Vec<&Wit> = ys.members().iter().collect();
        let mut open = vec![];
        for x in xs.members() {
            if matches!(x, Wit::Handle(h) if is_type_param(h)) {
                open.push(x);
                continue;
            }
            let Some(at) = x.kind_among(&left) else {
                return false;
            };
            if !self.fit(x, left.remove(at)) {
                return false;
            }
        }
        match (&open[..], &left[..]) {
            ([], []) => true,
            ([x], [y]) => self.fit(x, y),
            ([x], [_, ..]) => {
                let rest = Wit::Union(Kinds::new(left.into_iter().cloned()));
                self.fit(x, &rest)
            }
            _ => false,
        }
    }
}

pub(crate) fn fit_all(
    host: &[Wit],
    host_ret: Option<&Wit>,
    prog: &[Wit],
    prog_ret: Option<&Wit>,
    args: &[String],
) -> bool {
    let mut all = Fitting::new(args);
    host.len() == prog.len()
        && host.iter().zip(prog).all(|(a, b)| all.fit(a, b))
        && match (host_ret, prog_ret) {
            (None, None) => true,
            (Some(a), Some(b)) => all.fit(a, b),
            _ => false,
        }
}

pub(crate) fn arity(ws: &[&Wit]) -> usize {
    fn walk(w: &Wit, n: &mut usize) {
        if let Wit::Handle(h) = w {
            for word in h.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')) {
                if let Some(i) = param_index(word) {
                    *n = (*n).max(i + 1);
                }
            }
        }
        w.parts().into_iter().for_each(|w| walk(w, n));
    }
    let mut n = 0;
    for w in ws {
        walk(w, &mut n);
    }
    n
}
