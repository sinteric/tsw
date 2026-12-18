use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use tsw::{Wit, World, WorldFunc, WorldParam};

use crate::abi::{Params, ParamsOut, Reader, Writer};
use crate::error::Error;

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Val {
    S32(i32),
    U32(u32),
    S64(i64),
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
    Variant(u32, Box<Val>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuncRef {
    pub(crate) prog: u64,
    pub(crate) export: Arc<str>,
    pub(crate) h: i32,
}

pub trait Value: Sized {
    fn wit() -> Wit;
    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error>;
    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error>;

    fn named(_out: &mut Vec<(String, Wit)>) {}

    fn callback() -> Option<WorldFunc> {
        None
    }
}

pub fn name_type(out: &mut Vec<(String, Wit)>, name: &str, w: Wit) {
    if !out.iter().any(|(n, x)| n == name && *x == w) {
        out.push((name.to_owned(), w));
    }
}

pub fn ts_name<V: Value>() -> String {
    let mut types = Vec::new();
    V::named(&mut types);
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
    matches!(s, "T" | "U" | "V" | "W")
        || s.strip_prefix('T')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generic<const N: usize>;

impl<const N: usize> Value for Generic<N> {
    fn wit() -> Wit {
        Wit::Handle(type_param(N))
    }

    fn lift(_: &mut Reader<'_, '_>, _: &Wit) -> Result<Self, Error> {
        Err(Error::ty(format!(
            "type parameter {} stands for a type and carries no value",
            type_param(N)
        )))
    }

    fn lower(&self, _: &Wit, _: &mut Writer<'_>) -> Result<(), Error> {
        Err(Error::ty(format!(
            "type parameter {} stands for a type and carries no value",
            type_param(N)
        )))
    }
}

pub trait Ret: Sized {
    fn wit() -> Option<Wit>;
    fn lift_ret(r: &mut Reader<'_, '_>, w: Option<&Wit>) -> Result<Self, Error>;
    fn lower_ret(&self, wr: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error>;

    fn named(_out: &mut Vec<(String, Wit)>) {}
}

impl<T: Value> Ret for T {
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
    fn wits() -> Vec<Wit>;
    fn lift(p: &mut Params<'_, '_>) -> Result<Self, Error>;
    fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error>;

    fn params() -> Vec<WorldParam> {
        Self::wits()
            .into_iter()
            .enumerate()
            .map(|(i, ty)| WorldParam {
                name: param_name(i),
                ty,
                func: None,
            })
            .collect()
    }

    fn named(_out: &mut Vec<(String, Wit)>) {}
}

pub(crate) fn param_name(i: usize) -> String {
    match u8::try_from(i) {
        Ok(k) if k < 26 => char::from(b'a' + k).to_string(),
        _ => format!("p{i}"),
    }
}

pub(crate) fn param<T: Value>(name: &str) -> WorldParam {
    WorldParam {
        name: name.to_owned(),
        ty: T::wit(),
        func: T::callback().map(Box::new),
    }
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

macro_rules! args {
    ($($v:ident: $t:ident),*) => {
        impl<$($t: Value),*> Args for ($($t,)*) {
            fn wits() -> Vec<Wit> {
                vec![$($t::wit()),*]
            }

            fn params() -> Vec<WorldParam> {
                vec![$(param::<$t>(stringify!($v))),*]
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                $($t::named(out);)*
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

scalar!(i32, S32, s32);
scalar!(u32, U32, u32);
scalar!(f32, F32, f32);
scalar!(i64, S64, s64);
scalar!(f64, F64, f64);
scalar!(bool, Bool, bool);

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
        r.list(w, |r, w| T::lift(r, w))
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.list(w, self.iter(), T::lower)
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

fn field<'a>(vs: &'a [(String, Val)], name: &str) -> Result<&'a Val, Error> {
    vs.iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
        .ok_or_else(|| Error::ty(format!("no field `{name}`")))
}

impl Val {
    pub fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Val, Error> {
        Ok(match w {
            Wit::S32 => Val::S32(r.s32(w)?),
            Wit::U32 => Val::U32(r.u32(w)?),
            Wit::F32 => Val::F32(r.f32(w)?),
            Wit::S64 => Val::S64(r.s64(w)?),
            Wit::F64 => Val::F64(r.f64(w)?),
            Wit::Bool => Val::Bool(r.bool(w)?),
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
            Wit::Handle(_) => Val::Handle(r.handle(w)?),
            Wit::Func => Val::Func(r.func(w)?),
            Wit::Variant(_) => {
                let (i, v) = r.variant(w, |i, w, r| Ok((i, Val::lift(r, w)?)))?;
                Val::Variant(i, Box::new(v))
            }
        })
    }

    pub fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        match (w, self) {
            (Wit::S32, Val::S32(x)) => wr.s32(w, *x),
            (Wit::U32, Val::U32(x)) => wr.u32(w, *x),
            (Wit::F32, Val::F32(x)) => wr.f32(w, *x),
            (Wit::S64, Val::S64(x)) => wr.s64(w, *x),
            (Wit::F64, Val::F64(x)) => wr.f64(w, *x),
            (Wit::Bool, Val::Bool(x)) => wr.bool(w, *x),
            (Wit::Enum(..), Val::Enum(x)) => wr.case(w, x),
            (Wit::String, Val::String(s)) => wr.string(w, s),
            (Wit::List(_), Val::List(xs)) => wr.list(w, xs.iter(), Val::lower),
            (Wit::Record(fs), Val::Record(vs)) if fs.len() == vs.len() => {
                wr.record(w, |name, w, wr| field(vs, name)?.lower(w, wr))
            }
            (Wit::Option(_), Val::Option(o)) => wr.option(w, o.as_deref(), Val::lower),
            (Wit::Handle(_), Val::Handle(h)) => wr.handle(w, *h),
            (Wit::Func, Val::Func(f)) => wr.func(w, f),
            (Wit::Variant(_), Val::Variant(i, x)) => wr.variant(w, *i, |w, wr| x.lower(w, wr)),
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
        (Wit::List(x), Wit::List(y)) | (Wit::Option(x), Wit::Option(y)) => same(x, y),
        (Wit::Record(xs), Wit::Record(ys)) => {
            let ys: HashMap<&str, &Wit> = ys.iter().map(|(n, y)| (n.as_str(), y)).collect();
            names(xs.iter().map(|(n, _)| n)).is_some()
                && xs.len() == ys.len()
                && xs
                    .iter()
                    .all(|(n, x)| ys.get(n.as_str()).is_some_and(|y| same(x, y)))
        }
        (Wit::Enum(_, xs), Wit::Enum(_, ys)) => {
            let (xs, ys) = (names(xs.iter()), names(ys.iter()));
            xs.is_some() && xs == ys
        }
        (Wit::Variant(xs), Wit::Variant(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same(x, y))
        }
        _ => a == b,
    }
}

pub(crate) fn same_ret(rust: Option<&Wit>, iface: Option<&Wit>) -> bool {
    match (rust, iface) {
        (None, None) => true,
        (Some(a), Some(b)) => same(a, b),
        _ => false,
    }
}

pub(crate) fn same_all(rust: &[Wit], iface: &[Wit]) -> bool {
    rust.len() == iface.len() && rust.iter().zip(iface).all(|(a, b)| same(a, b))
}
