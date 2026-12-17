use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use tsw::Wit;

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
    fn into_val(self) -> Val;
    fn from_val(v: Val) -> Result<Self, Error>;
}

pub trait Ret: Sized {
    fn wit() -> Option<Wit>;
    fn into_ret(self) -> Option<Val>;
    fn from_ret(v: Option<Val>) -> Result<Self, Error>;
}

impl<T: Value> Ret for T {
    fn wit() -> Option<Wit> {
        Some(T::wit())
    }

    fn into_ret(self) -> Option<Val> {
        Some(self.into_val())
    }

    fn from_ret(v: Option<Val>) -> Result<Self, Error> {
        T::from_val(v.ok_or_else(|| Error::ty("the function returned nothing"))?)
    }
}

impl Ret for () {
    fn wit() -> Option<Wit> {
        None
    }

    fn into_ret(self) -> Option<Val> {
        None
    }

    fn from_ret(v: Option<Val>) -> Result<Self, Error> {
        match v {
            None => Ok(()),
            Some(v) => Err(Error::ty(format!("the function returned {v:?}"))),
        }
    }
}

pub trait Args: Sized {
    fn wits() -> Vec<Wit>;
    fn into_vals(self) -> Vec<Val>;
    fn from_vals(v: Vec<Val>) -> Result<Self, Error>;
}

impl Args for () {
    fn wits() -> Vec<Wit> {
        vec![]
    }

    fn into_vals(self) -> Vec<Val> {
        vec![]
    }

    fn from_vals(v: Vec<Val>) -> Result<Self, Error> {
        match v.len() {
            0 => Ok(()),
            n => Err(Error::ty(format!("{n} values where none go"))),
        }
    }
}

macro_rules! args {
    ($($v:ident: $t:ident),*) => {
        impl<$($t: Value),*> Args for ($($t,)*) {
            fn wits() -> Vec<Wit> {
                vec![$($t::wit()),*]
            }

            fn into_vals(self) -> Vec<Val> {
                let ($($v,)*) = self;
                vec![$($v.into_val()),*]
            }

            fn from_vals(v: Vec<Val>) -> Result<Self, Error> {
                let want = [$(stringify!($t)),*].len();
                if v.len() != want {
                    return Err(Error::ty(format!("{} values where {want} go", v.len())));
                }
                let mut it = v.into_iter();
                Ok(($($t::from_val(it.next().ok_or_else(|| Error::ty("too few values"))?)?,)*))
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

fn want(what: &str, v: &Val) -> Error {
    Error::mismatch(what, v)
}

impl Value for i32 {
    fn wit() -> Wit {
        Wit::S32
    }

    fn into_val(self) -> Val {
        Val::S32(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::S32(x) => Ok(x),
            v => Err(want("s32", &v)),
        }
    }
}

impl Value for u32 {
    fn wit() -> Wit {
        Wit::U32
    }

    fn into_val(self) -> Val {
        Val::U32(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::U32(x) => Ok(x),
            v => Err(want("u32", &v)),
        }
    }
}

impl Value for f32 {
    fn wit() -> Wit {
        Wit::F32
    }

    fn into_val(self) -> Val {
        Val::F32(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::F32(x) => Ok(x),
            v => Err(want("f32", &v)),
        }
    }
}

impl Value for i64 {
    fn wit() -> Wit {
        Wit::S64
    }

    fn into_val(self) -> Val {
        Val::S64(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::S64(x) => Ok(x),
            v => Err(want("s64", &v)),
        }
    }
}

impl Value for f64 {
    fn wit() -> Wit {
        Wit::F64
    }

    fn into_val(self) -> Val {
        Val::F64(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::F64(x) => Ok(x),
            v => Err(want("f64", &v)),
        }
    }
}

impl Value for bool {
    fn wit() -> Wit {
        Wit::Bool
    }

    fn into_val(self) -> Val {
        Val::Bool(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::Bool(x) => Ok(x),
            v => Err(want("bool", &v)),
        }
    }
}

impl Value for String {
    fn wit() -> Wit {
        Wit::String
    }

    fn into_val(self) -> Val {
        Val::String(self)
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::String(x) => Ok(x),
            v => Err(want("string", &v)),
        }
    }
}

impl<T: Value> Value for Vec<T> {
    fn wit() -> Wit {
        Wit::List(Box::new(T::wit()))
    }

    fn into_val(self) -> Val {
        Val::List(self.into_iter().map(Value::into_val).collect())
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::List(xs) => xs.into_iter().map(T::from_val).collect(),
            v => Err(want("list", &v)),
        }
    }
}

impl<T: Value> Value for Option<T> {
    fn wit() -> Wit {
        Wit::Option(Box::new(T::wit()))
    }

    fn into_val(self) -> Val {
        Val::Option(self.map(|x| Box::new(x.into_val())))
    }

    fn from_val(v: Val) -> Result<Self, Error> {
        match v {
            Val::Option(x) => x.map(|b| T::from_val(*b)).transpose(),
            v => Err(want("option", &v)),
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

#[doc(hidden)]
pub fn take_field(fields: &mut Vec<(String, Val)>, name: &str) -> Result<Val, Error> {
    let at = fields
        .iter()
        .position(|(n, _)| n == name)
        .ok_or_else(|| Error::ty(format!("no field `{name}`")))?;
    Ok(fields.swap_remove(at).1)
}
