use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::Hash;
use std::ops::{Deref, DerefMut};

use indexmap::{IndexMap, IndexSet};
use tsw::{Class, Kind, MapKind, Wit, World};

use crate::abi::{Reader, Writer, layout, not_wit};
use crate::error::Error;
use crate::val::{Val, Value};

type Read<'f, X> = &'f mut dyn FnMut(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>;
type Write<'f, X> = &'f mut dyn FnMut(X, &Wit, &mut Writer<'_>) -> Result<(), Error>;

impl Reader<'_, '_> {
    pub fn tuple(
        &mut self,
        w: &Wit,
        f: impl FnMut(&Wit, &mut Reader<'_, '_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match w {
            Wit::Tuple(ws) => self.parts(ws, f),
            Wit::Tree(_) | Wit::Node(_) => self.tree(w, |r, w| r.tuple(w, f)),
            w => Err(not_wit("tuple", w)),
        }
    }

    pub fn set<X>(
        &mut self,
        w: &Wit,
        mut f: impl FnMut(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>,
    ) -> Result<Vec<X>, Error> {
        match w {
            Wit::Set(el) => self.items(layout([&**el]).0, |r| f(r, el)),
            w => Err(not_wit("set", w)),
        }
    }

    pub fn map<K, V>(
        &mut self,
        w: &Wit,
        key: Read<'_, K>,
        value: Read<'_, V>,
    ) -> Result<Vec<(K, V)>, Error> {
        let Wit::Map(kind, kw, vw) = w else {
            return Err(not_wit("map", w));
        };
        let ws = [&**kw, &**vw];
        let got = self.items(layout(ws).0, |r| {
            let (mut k, mut v) = (None, None);
            r.parts(ws, |w, r| {
                match k {
                    None => k = Some(key(r, w)?),
                    Some(_) => v = Some(value(r, w)?),
                }
                Ok(())
            })?;
            k.zip(v)
                .ok_or_else(|| Error::ty("a map holds a key and a value each time"))
        })?;
        counted(*kind, kw, got.len())?;
        Ok(got)
    }
}

pub(crate) fn key_count(kind: MapKind, key: &Wit) -> Option<usize> {
    match (kind, key) {
        (MapKind::Record, Wit::Enum(_, cs)) => Some(cs.len()),
        (MapKind::Record, Wit::Choice(c)) => Some(c.values().len()),
        _ => None,
    }
}

fn counted(kind: MapKind, key: &Wit, got: usize) -> Result<(), Error> {
    match key_count(kind, key) {
        Some(all) if all != got => Err(Error::ty(format!(
            "a `Record` of {all} keys was given {got}: it has a value for every one of `{}`",
            World::default().ts_type(key)
        ))),
        _ => Ok(()),
    }
}

fn twice() -> Error {
    Error::ty("a map or a set was given with a key twice")
}

impl Writer<'_> {
    pub fn tuple(
        &mut self,
        w: &Wit,
        f: impl FnMut(&Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match w {
            Wit::Tuple(ws) => self.parts(ws, f),
            Wit::Tree(_) | Wit::Node(_) => self.tree(w, |w, wr| wr.tuple(w, f)),
            w => Err(not_wit("tuple", w)),
        }
    }

    pub fn set<X>(
        &mut self,
        w: &Wit,
        xs: impl ExactSizeIterator<Item = X>,
        mut f: impl FnMut(X, &Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match w {
            Wit::Set(el) => self.items(layout([&**el]), xs, |x, wr| f(x, el, wr)),
            w => Err(not_wit("set", w)),
        }
    }

    pub fn map<K, V>(
        &mut self,
        w: &Wit,
        xs: impl ExactSizeIterator<Item = (K, V)>,
        key: Write<'_, K>,
        value: Write<'_, V>,
    ) -> Result<(), Error> {
        let Wit::Map(kind, kw, vw) = w else {
            return Err(not_wit("map", w));
        };
        counted(*kind, kw, xs.len())?;
        let ws = [&**kw, &**vw];
        self.items(layout(ws), xs, |(k, v), wr| {
            let (mut k, mut v) = (Some(k), Some(v));
            wr.parts(ws, |w, wr| match (k.take(), v.take()) {
                (Some(k), rest) => {
                    v = rest;
                    key(k, w, wr)
                }
                (None, Some(v)) => value(v, w, wr),
                (None, None) => Ok(()),
            })
        })
    }
}

#[derive(PartialEq, Eq, Hash)]
enum Key<'v> {
    Bits(u64),
    Text(&'v str),
    Nothing,
}

fn key_of(v: &Val) -> Option<Key<'_>> {
    let float = |x: f64| {
        let x = if x.is_nan() { f64::NAN } else { x + 0.0 };
        Key::Bits(x.to_bits())
    };
    Some(match v {
        Val::S8(x) => Key::Bits(i64::from(*x).cast_unsigned()),
        Val::S16(x) => Key::Bits(i64::from(*x).cast_unsigned()),
        Val::S32(x) => Key::Bits(i64::from(*x).cast_unsigned()),
        Val::S64(x) => Key::Bits(x.cast_unsigned()),
        Val::U8(x) => Key::Bits(u64::from(*x)),
        Val::U16(x) => Key::Bits(u64::from(*x)),
        Val::U32(x) => Key::Bits(u64::from(*x)),
        Val::U64(x) => Key::Bits(*x),
        Val::F32(x) => float(f64::from(*x)),
        Val::F64(x) => float(*x),
        Val::Bool(x) => Key::Bits(u64::from(*x)),
        Val::String(s) | Val::Enum(s) => Key::Text(s),
        Val::Option(None) => Key::Nothing,
        Val::Option(Some(v)) => key_of(v)?,
        _ => return None,
    })
}

pub(crate) fn apart<'v>(mut keys: impl Iterator<Item = &'v Val>) -> bool {
    let mut seen = HashSet::new();
    keys.all(|k| key_of(k).is_some_and(|k| seen.insert(k)))
}

pub(crate) fn each_once<'v>(keys: impl Iterator<Item = &'v Val>) -> Result<(), Error> {
    if apart(keys) { Ok(()) } else { Err(twice()) }
}

pub(crate) fn key_ok(w: &Wit) -> bool {
    match w {
        Wit::Option(w) => !matches!(**w, Wit::Option(_)) && key_ok(w),
        w => matches!(
            w,
            Wit::S8
                | Wit::S16
                | Wit::S32
                | Wit::S64
                | Wit::U8
                | Wit::U16
                | Wit::U32
                | Wit::U64
                | Wit::F32
                | Wit::F64
                | Wit::Bool
                | Wit::String
                | Wit::Enum(..)
                | Wit::Choice(_)
                | Wit::Form(_)
        ),
    }
}

pub trait Entries: Sized {
    type Key: Value;
    type Value: Value;

    fn from_entries(entries: Vec<(Self::Key, Self::Value)>) -> Self;
    fn entries(&self) -> impl ExactSizeIterator<Item = (&Self::Key, &Self::Value)>;
}

impl<K: Value + Eq + Hash, V: Value> Entries for IndexMap<K, V> {
    type Key = K;
    type Value = V;

    fn from_entries(entries: Vec<(K, V)>) -> Self {
        entries.into_iter().collect()
    }

    fn entries(&self) -> impl ExactSizeIterator<Item = (&K, &V)> {
        self.iter()
    }
}

impl<K: Value + Ord, V: Value> Entries for BTreeMap<K, V> {
    type Key = K;
    type Value = V;

    fn from_entries(entries: Vec<(K, V)>) -> Self {
        entries.into_iter().collect()
    }

    fn entries(&self) -> impl ExactSizeIterator<Item = (&K, &V)> {
        self.iter()
    }
}

fn map_wit<M: Entries>(kind: MapKind) -> Wit {
    Wit::Map(kind, Box::new(M::Key::wit()), Box::new(M::Value::wit()))
}

fn map_named<M: Entries>(out: &mut Vec<(String, Wit)>) {
    M::Key::named(out);
    M::Value::named(out);
}

fn lift_map<M: Entries>(r: &mut Reader<'_, '_>, w: &Wit) -> Result<M, Error> {
    let entries = r.map(w, &mut M::Key::lift, &mut M::Value::lift)?;
    let given = entries.len();
    let m = M::from_entries(entries);
    if m.entries().len() == given {
        Ok(m)
    } else {
        Err(twice())
    }
}

fn lower_map<M: Entries>(m: &M, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
    wr.map(w, m.entries(), &mut M::Key::lower, &mut M::Value::lower)
}

macro_rules! map {
    ([$($g:tt)*] $t:ty) => {
        impl<$($g)*> Value for $t {
            fn wit() -> Wit {
                map_wit::<Self>(MapKind::Map)
            }

            fn takes(kind: &Kind<'_>) -> bool {
                kind.class() == Class::Map
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                map_named::<Self>(out);
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                lift_map(r, w)
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                lower_map(self, w, wr)
            }
        }
    };
}

map!([K: Value + Eq + Hash, V: Value] IndexMap<K, V>);
map!([K: Value + Ord, V: Value] BTreeMap<K, V>);

macro_rules! record {
    ($name:ident, $kind:ident) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name<M>(pub M);

        impl<M> Deref for $name<M> {
            type Target = M;

            fn deref(&self) -> &M {
                &self.0
            }
        }

        impl<M> DerefMut for $name<M> {
            fn deref_mut(&mut self) -> &mut M {
                &mut self.0
            }
        }

        impl<M: Entries + 'static> Value for $name<M> {
            fn wit() -> Wit {
                map_wit::<M>(MapKind::$kind)
            }

            fn takes(kind: &Kind<'_>) -> bool {
                kind.class() == Class::Map
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                map_named::<M>(out);
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                lift_map(r, w).map($name)
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                lower_map(&self.0, w, wr)
            }
        }
    };
}

record!(Dict, Record);
record!(PartialDict, Partial);

macro_rules! set {
    ([$($g:tt)*] $t:ty) => {
        impl<$($g)*> Value for $t {
            fn wit() -> Wit {
                Wit::Set(Box::new(K::wit()))
            }

            fn takes(kind: &Kind<'_>) -> bool {
                kind.class() == Class::Set
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                K::named(out);
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                let keys = r.set(w, K::lift)?;
                let given = keys.len();
                let set: Self = keys.into_iter().collect();
                if set.len() == given { Ok(set) } else { Err(twice()) }
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                wr.set(w, self.iter(), K::lower)
            }
        }
    };
}

set!([K: Value + Eq + Hash] IndexSet<K>);
set!([K: Value + Ord] BTreeSet<K>);

macro_rules! tuple {
    ($($v:ident: $t:ident),*) => {
        impl<$($t: Value),*> Value for ($($t,)*) {
            fn wit() -> Wit {
                Wit::Tuple(vec![$($t::wit()),*])
            }

            fn takes(kind: &Kind<'_>) -> bool {
                kind.class() == Class::List
            }

            fn named(out: &mut Vec<(String, Wit)>) {
                $($t::named(out);)*
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                $(let mut $v = None;)*
                r.tuple(w, |w, r| {
                    $(if $v.is_none() {
                        $v = Some($t::lift(r, w)?);
                        return Ok(());
                    })*
                    Err(Error::ty("a tuple with more parts than the host's"))
                })?;
                match ($($v,)*) {
                    ($(Some($v),)*) => Ok(($($v,)*)),
                    _ => Err(not_wit("a longer tuple", w)),
                }
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                let ($($v,)*) = self;
                $(let mut $v = Some($v);)*
                wr.tuple(w, |w, wr| {
                    $(if let Some(x) = $v.take() {
                        return x.lower(w, wr);
                    })*
                    Err(Error::ty("a tuple with fewer parts than the program's"))
                })
            }
        }
    };
}

tuple!(a: A);
tuple!(a: A, b: B);
tuple!(a: A, b: B, c: C);
tuple!(a: A, b: B, c: C, d: D);
tuple!(a: A, b: B, c: C, d: D, e: E);
tuple!(a: A, b: B, c: C, d: D, e: E, f: F);
tuple!(a: A, b: B, c: C, d: D, e: E, f: F, g: G);
tuple!(a: A, b: B, c: C, d: D, e: E, f: F, g: G, h: H);
