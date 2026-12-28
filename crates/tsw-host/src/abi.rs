use std::borrow::Cow;
use std::cell::Cell;
use std::sync::Arc;

use rust_decimal::Decimal;
use tsw::{Field, HOST_FN, Kind, MAX_DEEP, Tree, Wit, World};

use crate::dates::date_parts;
use crate::engine::{Block, HostCall};
pub use crate::engine::{Raw, RawTy};
use crate::error::Error;
use crate::val::{FnAt, FuncRef, MAX_PLACES, Places, Ret, Val};

pub const MAX_FLAT_PARAMS: usize = 16;
const MOST_SHOWN: usize = 40;

pub trait Memory {
    fn memory(&mut self) -> &mut [u8];
    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, Error>;

    fn program(&mut self) -> Option<u64> {
        None
    }

    fn call_gen(&mut self) -> u64 {
        0
    }

    fn host_fn(&mut self, _h: u32) -> Option<HostCall> {
        None
    }

    fn give_fn(&mut self, _f: &HostCall) -> Result<u32, Error> {
        Err(Error::ty(
            "a host function value needs a program to hold it",
        ))
    }

    fn lifted_fn(&mut self, _ptr: u32) -> Option<HostCall> {
        None
    }

    fn keep_fn(&mut self, _ptr: u32) -> Result<HostCall, Error> {
        Err(Error::ty("a function value needs a program to keep it"))
    }

    fn held_given(&mut self, _on: bool) {}
}

fn align_to(n: u32, a: u32) -> u32 {
    n.checked_next_multiple_of(a).unwrap_or(u32::MAX)
}

fn add(p: u32, o: u32) -> Result<u32, Error> {
    p.checked_add(o)
        .ok_or_else(|| Error::ty("address past 4 GiB"))
}

pub fn flat(w: &Wit, out: &mut Vec<RawTy>) {
    flat_each(w, &mut |t| out.push(t));
}

fn flat_each(w: &Wit, out: &mut impl FnMut(RawTy)) {
    match w {
        Wit::S64 | Wit::U64 => out(RawTy::I64),
        Wit::F64 => out(RawTy::F64),
        Wit::F32 => out(RawTy::F32),
        Wit::S8 | Wit::S16 | Wit::S32 | Wit::U8 | Wit::U16 | Wit::U32 | Wit::Places => {
            out(RawTy::I32)
        }
        Wit::Decimal => {
            out(RawTy::I64);
            out(RawTy::I64);
        }
        Wit::String | Wit::Form(_) | Wit::List(_) | Wit::Set(_) | Wit::Map(..) => {
            out(RawTy::I32);
            out(RawTy::I32);
        }
        Wit::Record(fs) => {
            for f in fs {
                flat_each(&f.ty, out);
            }
        }
        Wit::Option(x) => {
            out(RawTy::I32);
            flat_each(x, out);
        }
        Wit::Tuple(ws) => ws.iter().for_each(|w| flat_each(w, out)),
        Wit::Date(kind) => date_parts(*kind).iter().for_each(|w| flat_each(w, out)),
        Wit::Bool | Wit::Handle(_) | Wit::Func(_) | Wit::Enum(..) | Wit::Tree(_) | Wit::Node(_) => {
            out(RawTy::I32)
        }
        Wit::Choice(c) => flat_each(&c.base(), out),
        Wit::Never => {}
        Wit::Tagged(_, _, cs) => {
            out(RawTy::I32);
            joined(cs).into_iter().for_each(out);
        }
        Wit::Union(kinds) => {
            out(RawTy::I32);
            joined(kinds.members()).into_iter().for_each(out);
        }
    }
}

trait Payload {
    fn size_align(&self) -> (u32, u32);
    fn flat_each(&self, out: &mut dyn FnMut(RawTy));
    fn flat_len(&self) -> usize;
}

impl Payload for Wit {
    fn size_align(&self) -> (u32, u32) {
        size_align(self)
    }

    fn flat_each(&self, mut out: &mut dyn FnMut(RawTy)) {
        flat_each(self, &mut out);
    }

    fn flat_len(&self) -> usize {
        flat_len(self)
    }
}

impl Payload for (String, Vec<Field>) {
    fn size_align(&self) -> (u32, u32) {
        layout(self.1.iter().map(|f| &f.ty))
    }

    fn flat_each(&self, mut out: &mut dyn FnMut(RawTy)) {
        self.1.iter().for_each(|f| flat_each(&f.ty, &mut out));
    }

    fn flat_len(&self) -> usize {
        self.1.iter().map(|f| flat_len(&f.ty)).sum()
    }
}

fn joined<P: Payload>(cs: &[P]) -> Vec<RawTy> {
    let mut out: Vec<RawTy> = Vec::new();
    let mut one = Vec::new();
    for c in cs {
        one.clear();
        c.flat_each(&mut |t| one.push(t));
        for (j, t) in one.iter().enumerate() {
            match out.get(j) {
                None => out.push(*t),
                Some(w) if w == t => {}
                Some(w) => {
                    out[j] = match (*w, *t) {
                        (RawTy::I32, RawTy::F32) | (RawTy::F32, RawTy::I32) => RawTy::I32,
                        _ => RawTy::I64,
                    }
                }
            }
        }
    }
    out
}

fn tag_size(n: usize) -> u32 {
    if n <= 256 {
        1
    } else if n <= 65536 {
        2
    } else {
        4
    }
}

fn cases_layout<P: Payload>(cs: &[P]) -> (u32, u32, u32, u32) {
    let tag = tag_size(cs.len());
    let (mut ps, mut pa) = (0, 1);
    for c in cs {
        let (s, a) = c.size_align();
        ps = ps.max(s);
        pa = pa.max(a);
    }
    let align = pa.max(tag);
    let off = align_to(tag, pa);
    (tag, off, align_to(off.saturating_add(ps), align), align)
}

fn to_joined(r: Raw, want: RawTy) -> Raw {
    match (r, want) {
        (Raw::I32(x), RawTy::I64) => Raw::I64(i64::from(x.cast_unsigned())),
        (Raw::F32(b), RawTy::I32) => Raw::I32(b.cast_signed()),
        (Raw::F32(b), RawTy::I64) => Raw::I64(i64::from(b)),
        (Raw::F64(b), RawTy::I64) => Raw::I64(b.cast_signed()),
        (r, _) => r,
    }
}

fn from_joined(r: Raw, want: RawTy) -> Raw {
    match (r, want) {
        (Raw::I64(x), RawTy::I32) => Raw::I32(x as i32),
        (Raw::I32(x), RawTy::F32) => Raw::F32(x.cast_unsigned()),
        (Raw::I64(x), RawTy::F32) => Raw::F32(x as u32),
        (Raw::I64(x), RawTy::F64) => Raw::F64(x.cast_unsigned()),
        (r, _) => r,
    }
}

fn case_of<P>(cs: &[P], i: u32) -> Result<&P, Error> {
    usize::try_from(i)
        .ok()
        .and_then(|i| cs.get(i))
        .ok_or_else(|| Error::ty(format!("case {i} past the last case")))
}

pub fn flat_len(w: &Wit) -> usize {
    match w {
        Wit::Never => 0,
        Wit::String | Wit::Form(_) | Wit::List(_) | Wit::Set(_) | Wit::Map(..) | Wit::Decimal => 2,
        Wit::Tuple(ws) => ws.iter().map(flat_len).sum(),
        Wit::Date(kind) => date_parts(*kind).iter().map(flat_len).sum(),
        Wit::Record(fs) => fs.iter().map(|f| flat_len(&f.ty)).sum(),
        Wit::Option(x) => 1 + flat_len(x),
        Wit::Tagged(_, _, cs) => 1 + cs.iter().map(Payload::flat_len).max().unwrap_or(0),
        Wit::Union(kinds) => 1 + kinds.members().iter().map(flat_len).max().unwrap_or(0),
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
        | Wit::Handle(_)
        | Wit::Func(_)
        | Wit::Places
        | Wit::Enum(..)
        | Wit::Tree(_)
        | Wit::Node(_)
        | Wit::Choice(_) => 1,
    }
}

pub fn size_align(w: &Wit) -> (u32, u32) {
    match w {
        Wit::S64 | Wit::U64 | Wit::F64 | Wit::Choice(_) => (8, 8),
        Wit::Never => (0, 1),
        Wit::Decimal => (16, 8),
        Wit::S32 | Wit::U32 | Wit::F32 | Wit::Places => (4, 4),
        Wit::S16 | Wit::U16 => (2, 2),
        Wit::Bool | Wit::S8 | Wit::U8 => (1, 1),
        Wit::Enum(_, cs) => {
            let n = tag_size(cs.len());
            (n, n)
        }
        Wit::String | Wit::Form(_) | Wit::List(_) | Wit::Set(_) | Wit::Map(..) => (8, 4),
        Wit::Record(fs) => layout(fs.iter().map(|f| &f.ty)),
        Wit::Tuple(ws) => layout(ws),
        Wit::Date(kind) => layout(date_parts(*kind)),
        Wit::Option(x) => {
            let (s, a) = size_align(x);
            (align_to(align_to(1, a).saturating_add(s), a), a)
        }
        Wit::Handle(_) | Wit::Func(_) | Wit::Tree(_) | Wit::Node(_) => (4, 4),
        Wit::Tagged(_, _, cs) => {
            let (_, _, s, a) = cases_layout(cs);
            (s, a)
        }
        Wit::Union(kinds) => {
            let (_, _, s, a) = cases_layout(kinds.members());
            (s, a)
        }
    }
}

struct Offsets {
    size: u32,
    align: u32,
}

impl Default for Offsets {
    fn default() -> Self {
        Offsets { size: 0, align: 1 }
    }
}

impl Offsets {
    fn next(&mut self, w: &Wit) -> u32 {
        let (s, a) = size_align(w);
        let at = align_to(self.size, a);
        self.size = at.saturating_add(s);
        self.align = self.align.max(a);
        at
    }

    fn end(&self) -> (u32, u32) {
        (align_to(self.size, self.align), self.align)
    }
}

pub(crate) fn layout<'w>(ws: impl IntoIterator<Item = &'w Wit>) -> (u32, u32) {
    let mut o = Offsets::default();
    for w in ws {
        o.next(w);
    }
    o.end()
}

fn at(p: u32, n: u32) -> Result<std::ops::Range<usize>, Error> {
    let lo = usize::try_from(p).map_err(|_| Error::ty("address out of range"))?;
    let len = usize::try_from(n).map_err(|_| Error::ty("length out of range"))?;
    Ok(lo..lo
        .checked_add(len)
        .ok_or_else(|| Error::ty("address overflow"))?)
}

pub(crate) fn read(g: &mut dyn Memory, p: u32, n: u32) -> Result<Vec<u8>, Error> {
    let r = at(p, n)?;
    g.memory()
        .get(r)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| Error::ty("read past the end of memory"))
}

fn bytes<const N: usize>(g: &mut dyn Memory, p: u32) -> Result<[u8; N], Error> {
    let lo = usize::try_from(p).map_err(|_| Error::ty("address out of range"))?;
    let hi = lo
        .checked_add(N)
        .ok_or_else(|| Error::ty("address overflow"))?;
    g.memory()
        .get(lo..hi)
        .and_then(|b| <[u8; N]>::try_from(b).ok())
        .ok_or_else(|| Error::ty("read past the end of memory"))
}

pub(crate) fn write(g: &mut dyn Memory, p: u32, bytes: &[u8]) -> Result<(), Error> {
    let n = u32::try_from(bytes.len()).map_err(|_| Error::ty("value over 4 GiB"))?;
    let r = at(p, n)?;
    g.memory()
        .get_mut(r)
        .ok_or_else(|| Error::ty("write past the end of memory"))?
        .copy_from_slice(bytes);
    Ok(())
}

fn word(g: &mut dyn Memory, p: u32) -> Result<u32, Error> {
    bytes::<4>(g, p).map(u32::from_le_bytes)
}

pub(crate) fn read_i64(g: &mut dyn Memory, p: u32) -> Result<i64, Error> {
    bytes::<8>(g, p).map(i64::from_le_bytes)
}

fn tag(g: &mut dyn Memory, p: u32, n: u32) -> Result<u32, Error> {
    Ok(match n {
        1 => u32::from(u8::from_le_bytes(bytes::<1>(g, p)?)),
        2 => u32::from(u16::from_le_bytes(bytes::<2>(g, p)?)),
        _ => word(g, p)?,
    })
}

pub(crate) fn realloc(g: &mut dyn Memory, align: u32, size: u32) -> Result<u32, Error> {
    let a = i32::try_from(align).map_err(|_| Error::ty("alignment out of range"))?;
    let s = i32::try_from(size).map_err(|_| Error::ty("value over 2 GiB"))?;
    Ok(g.realloc(a, s)?.cast_unsigned())
}

pub(crate) fn u32_of(r: Option<&Raw>) -> Result<u32, Error> {
    match r {
        Some(Raw::I32(x)) => Ok(x.cast_unsigned()),
        r => Err(Error::ty(format!("want i32, got {r:?}"))),
    }
}

fn present(d: u32) -> Result<bool, Error> {
    match d {
        0 => Ok(false),
        1 => Ok(true),
        d => Err(Error::ty(format!("option discriminant {d} is not 0 or 1"))),
    }
}

fn decimal_of(lo: u64, hi: u64) -> Result<Decimal, Error> {
    let flags = (hi >> 32) as u32;
    let scale = flags & 255;
    let neg = flags >> 31 == 1;
    let zero = lo == 0 && hi as u32 == 0;
    if flags & 0x7fff_ff00 != 0 || scale > MAX_PLACES || (neg && zero) {
        return Err(Error::ty(format!(
            "a decimal with flags {flags:#x} is not one the program makes"
        )));
    }
    Ok(Decimal::from_parts(
        lo as u32,
        (lo >> 32) as u32,
        hi as u32,
        neg,
        scale,
    ))
}

fn decimal_words(d: Decimal) -> (u64, u64) {
    let m = d.mantissa().unsigned_abs();
    let neg = d.is_sign_negative() && !d.is_zero();
    let flags = d.scale() | (u32::from(neg) << 31);
    (
        m as u64,
        ((m >> 64) as u64 & 0xffff_ffff) | (u64::from(flags) << 32),
    )
}

pub(crate) fn not_wit(want: &str, w: &Wit) -> Error {
    Error::ty(format!("want {want}, the interface has {w:?}"))
}

fn whole_fits(w: &Wit, x: i64) -> Result<(), Error> {
    match w {
        Wit::S64 => Ok(()),
        Wit::Choice(c) if c.base() == Wit::S64 => no_choice(c.has_whole(x), &x, w),
        w => Err(not_wit("s64", w)),
    }
}

fn number_fits(w: &Wit, x: f64) -> Result<(), Error> {
    match w {
        Wit::F64 => Ok(()),
        Wit::Choice(c) if c.base() == Wit::F64 => no_choice(c.has(x), &x, w),
        w => Err(not_wit("f64", w)),
    }
}

fn text_fits(w: &Wit, text: &str) -> Result<(), Error> {
    match w {
        Wit::String => Ok(()),
        Wit::Form(all) if all.has(text) => Ok(()),
        Wit::Form(_) => {
            let form = World::default().ts_type(w);
            let start: String = text.chars().take(MOST_SHOWN).collect();
            let more = if start.len() < text.len() { ".." } else { "" };
            Err(Error::ty(format!(
                "{start:?}{more} has not the form {form}"
            )))
        }
        w => Err(not_wit("string", w)),
    }
}

fn no_choice(has: bool, x: &dyn std::fmt::Display, w: &Wit) -> Result<(), Error> {
    if has {
        return Ok(());
    }
    let all = World::default().ts_type(w);
    Err(Error::ty(format!("{x} is not one of {all}")))
}

fn utf8(b: Vec<u8>) -> Result<String, Error> {
    String::from_utf8(b).map_err(|e| Error::ty(format!("string is not UTF-8: {e}")))
}

fn wrong_raw(want: &str, r: Raw) -> Error {
    Error::ty(format!("want {want}, got {r:?}"))
}

fn too_deep() -> Error {
    Error::ty(format!(
        "a value nested more than {MAX_DEEP} deep, or one that holds itself"
    ))
}

fn def_of<'t>(tree: &'t Tree, w: &Wit) -> Result<&'t Wit, Error> {
    match w {
        Wit::Tree(_) => Ok(tree.def()),
        Wit::Node(i) => usize::try_from(*i)
            .ok()
            .and_then(|i| tree.defs().get(i))
            .ok_or_else(|| Error::ty(format!("no type {i} among the ones that hold each other"))),
        w => Err(not_wit("a type that holds itself", w)),
    }
}

fn kind_in<'w>(tree: Option<&'w Tree>, w: &'w Wit) -> Option<Kind<'w>> {
    Kind::of(w, tree.map_or(&[], Tree::defs))
}

fn closed<'w>(tree: Option<&Tree>, w: &'w Wit) -> Cow<'w, Wit> {
    tree.map_or(Cow::Borrowed(w), |t| Cow::Owned(t.close(w)))
}

#[derive(Clone, Copy)]
struct Reading<'s> {
    tree: &'s Tree,
    depth: u32,
    bytes: &'s Cell<usize>,
}

enum Src<'s> {
    Flat(&'s [Raw]),
    Mem(u32),
}

pub struct Reader<'g, 's> {
    g: &'g mut dyn Memory,
    src: Src<'s>,
    on: Option<Reading<'s>>,
}

impl<'g, 's> Reader<'g, 's> {
    pub fn flat(g: &'g mut dyn Memory, raw: &'s [Raw]) -> Self {
        Reader {
            g,
            src: Src::Flat(raw),
            on: None,
        }
    }

    pub fn mem(g: &'g mut dyn Memory, at: u32) -> Self {
        Reader {
            g,
            src: Src::Mem(at),
            on: None,
        }
    }

    fn at(&mut self, at: u32) -> Reader<'_, 's> {
        Reader {
            g: &mut *self.g,
            src: Src::Mem(at),
            on: self.on,
        }
    }

    pub fn tree<X>(
        &mut self,
        w: &Wit,
        f: impl FnOnce(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>,
    ) -> Result<X, Error> {
        let none = Cell::new(0);
        let on = match (w, self.on) {
            (Wit::Tree(tree), Some(on)) => Reading { tree, ..on },
            (Wit::Tree(tree), None) => Reading {
                tree,
                depth: 0,
                bytes: &none,
            },
            (_, Some(on)) => on,
            (w, None) => return Err(not_wit("a type that holds itself", w)),
        };
        let def = def_of(on.tree, w)?;
        if on.depth >= MAX_DEEP {
            return Err(too_deep());
        }
        let size = size_align(def).0 as usize;
        on.bytes.set(on.bytes.get().saturating_add(size));
        if on.bytes.get() > self.g.memory().len() {
            return Err(Error::ty("a value with more parts than the memory holds"));
        }
        let at = self.word()?;
        let mut own = Reader {
            g: &mut *self.g,
            src: Src::Mem(at),
            on: Some(Reading {
                depth: on.depth + 1,
                ..on
            }),
        };
        f(&mut own, def)
    }

    fn raw(&mut self) -> Result<Raw, Error> {
        match &mut self.src {
            Src::Flat(rs) => {
                let (first, rest) = rs
                    .split_first()
                    .ok_or_else(|| Error::ty("too few flat values"))?;
                *rs = rest;
                Ok(*first)
            }
            Src::Mem(_) => Err(Error::ty("a flat value read from memory")),
        }
    }

    fn i32_raw(&mut self) -> Result<u32, Error> {
        let r = self.raw()?;
        u32_of(Some(&r))
    }

    fn word(&mut self) -> Result<u32, Error> {
        match self.src {
            Src::Flat(_) => self.i32_raw(),
            Src::Mem(p) => word(self.g, p),
        }
    }

    fn pair(&mut self) -> Result<(u32, u32), Error> {
        match self.src {
            Src::Flat(_) => Ok((self.i32_raw()?, self.i32_raw()?)),
            Src::Mem(p) => Ok((word(self.g, p)?, word(self.g, add(p, 4)?)?)),
        }
    }

    fn inner<X>(&mut self, f: impl FnOnce(&mut Self) -> Result<X, Error>) -> Result<X, Error> {
        f(self)
    }

    fn small(&mut self, n: u32) -> Result<u32, Error> {
        match self.src {
            Src::Flat(_) => self.i32_raw(),
            Src::Mem(p) => tag(self.g, p, n),
        }
    }

    pub fn s8(&mut self, w: &Wit) -> Result<i8, Error> {
        match w {
            Wit::S8 => self.small(1).map(|x| x as i8),
            w => Err(not_wit("s8", w)),
        }
    }

    pub fn s16(&mut self, w: &Wit) -> Result<i16, Error> {
        match w {
            Wit::S16 => self.small(2).map(|x| x as i16),
            w => Err(not_wit("s16", w)),
        }
    }

    pub fn u8(&mut self, w: &Wit) -> Result<u8, Error> {
        match w {
            Wit::U8 => self.small(1).map(|x| x as u8),
            w => Err(not_wit("u8", w)),
        }
    }

    pub fn u16(&mut self, w: &Wit) -> Result<u16, Error> {
        match w {
            Wit::U16 => self.small(2).map(|x| x as u16),
            w => Err(not_wit("u16", w)),
        }
    }

    pub fn u64(&mut self, w: &Wit) -> Result<u64, Error> {
        if *w != Wit::U64 {
            return Err(not_wit("u64", w));
        }
        match self.src {
            Src::Flat(_) => match self.raw()? {
                Raw::I64(x) => Ok(x.cast_unsigned()),
                r => Err(wrong_raw("i64", r)),
            },
            Src::Mem(p) => read_i64(self.g, p).map(i64::cast_unsigned),
        }
    }

    pub fn s32(&mut self, w: &Wit) -> Result<i32, Error> {
        match w {
            Wit::S32 => self.word().map(u32::cast_signed),
            w => Err(not_wit("s32", w)),
        }
    }

    pub fn u32(&mut self, w: &Wit) -> Result<u32, Error> {
        match w {
            Wit::U32 => self.word(),
            w => Err(not_wit("u32", w)),
        }
    }

    pub fn f32(&mut self, w: &Wit) -> Result<f32, Error> {
        if *w != Wit::F32 {
            return Err(not_wit("f32", w));
        }
        match self.src {
            Src::Flat(_) => match self.raw()? {
                Raw::F32(x) => Ok(f32::from_bits(x)),
                r => Err(wrong_raw("f32", r)),
            },
            Src::Mem(p) => word(self.g, p).map(f32::from_bits),
        }
    }

    pub fn s64(&mut self, w: &Wit) -> Result<i64, Error> {
        let x = match self.src {
            Src::Flat(_) => match self.raw()? {
                Raw::I64(x) => x,
                r => return Err(wrong_raw("i64", r)),
            },
            Src::Mem(p) => read_i64(self.g, p)?,
        };
        whole_fits(w, x)?;
        Ok(x)
    }

    pub fn decimal(&mut self, w: &Wit) -> Result<Decimal, Error> {
        if *w != Wit::Decimal {
            return Err(not_wit("decimal", w));
        }
        let (lo, hi) = match self.src {
            Src::Flat(_) => match (self.raw()?, self.raw()?) {
                (Raw::I64(lo), Raw::I64(hi)) => (lo, hi),
                (r, _) => return Err(wrong_raw("i64", r)),
            },
            Src::Mem(p) => (read_i64(self.g, p)?, read_i64(self.g, add(p, 8)?)?),
        };
        decimal_of(lo.cast_unsigned(), hi.cast_unsigned())
    }

    pub fn places(&mut self, w: &Wit) -> Result<Places, Error> {
        if *w != Wit::Places {
            return Err(not_wit("Places", w));
        }
        let n = self.word()?;
        Places::new(n).ok_or_else(|| Error::ty(format!("{n} places is past {MAX_PLACES}")))
    }

    pub fn f64(&mut self, w: &Wit) -> Result<f64, Error> {
        let x = match self.src {
            Src::Flat(_) => match self.raw()? {
                Raw::F64(x) => f64::from_bits(x),
                r => return Err(wrong_raw("f64", r)),
            },
            Src::Mem(p) => f64::from_bits(read_i64(self.g, p)?.cast_unsigned()),
        };
        number_fits(w, x)?;
        Ok(x)
    }

    pub fn bool(&mut self, w: &Wit) -> Result<bool, Error> {
        if *w != Wit::Bool {
            return Err(not_wit("bool", w));
        }
        match self.src {
            Src::Flat(_) => Ok(self.i32_raw()? != 0),
            Src::Mem(p) => Ok(tag(self.g, p, 1)? != 0),
        }
    }

    pub fn case<'w>(&mut self, w: &'w Wit) -> Result<&'w str, Error> {
        let Wit::Enum(_, cs) = w else {
            return Err(not_wit("enum", w));
        };
        let i = match self.src {
            Src::Flat(_) => self.i32_raw()?,
            Src::Mem(p) => tag(self.g, p, tag_size(cs.len()))?,
        };
        usize::try_from(i)
            .ok()
            .and_then(|i| cs.get(i))
            .map(String::as_str)
            .ok_or_else(|| Error::ty(format!("enum position {i} past its last case")))
    }

    pub fn string(&mut self, w: &Wit) -> Result<String, Error> {
        if !matches!(w, Wit::String | Wit::Form(_)) {
            return Err(not_wit("string", w));
        }
        let (p, n) = self.pair()?;
        let text = utf8(read(self.g, p, n)?)?;
        text_fits(w, &text)?;
        Ok(text)
    }

    pub fn bytes(&mut self, w: &Wit) -> Result<Vec<u8>, Error> {
        match w {
            Wit::List(el) if **el == Wit::U8 => {
                let (p, n) = self.pair()?;
                read(self.g, p, n)
            }
            w => Err(not_wit("list<u8>", w)),
        }
    }

    pub fn handle(&mut self, w: &Wit) -> Result<u32, Error> {
        match w {
            Wit::Handle(_) => self.word(),
            w => Err(not_wit("handle", w)),
        }
    }

    pub fn func(&mut self, w: &Wit) -> Result<FuncRef, Error> {
        let Wit::Func(ft) = w else {
            return Err(not_wit("func", w));
        };
        let v = self.word()?;
        let ty = match closed(self.on.map(|on| on.tree), w) {
            Cow::Owned(Wit::Func(own)) => Arc::new(*own),
            _ => Arc::new((**ft).clone()),
        };
        if v & 3 == HOST_FN {
            let h = v >> 2;
            let f = self.g.host_fn(h).ok_or_else(|| {
                Error::ty(format!("function handle {h} was freed or never given"))
            })?;
            return Ok(FuncRef {
                ty,
                at: FnAt::Host(f),
            });
        }
        if v == 0 || v & 7 != 0 {
            return Err(Error::ty(format!("{v:#x} is not a function value")));
        }
        let prog = self
            .g
            .program()
            .ok_or_else(|| Error::ty("a function value needs a program to run it"))?;
        let call_gen = self.g.call_gen();
        let block = self.g.lifted_fn(v).and_then(|b| b.downcast::<Block>().ok());
        Ok(FuncRef {
            ty,
            at: FnAt::Guest {
                prog,
                call_gen,
                ptr: v,
                block,
            },
        })
    }

    pub fn list<X>(
        &mut self,
        w: &Wit,
        mut f: impl FnMut(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>,
    ) -> Result<Vec<X>, Error> {
        let Wit::List(el) = w else {
            return Err(not_wit("list", w));
        };
        self.items(size_align(el).0, |r| f(r, el))
    }

    pub(crate) fn items<X>(
        &mut self,
        s: u32,
        mut f: impl FnMut(&mut Reader<'_, '_>) -> Result<X, Error>,
    ) -> Result<Vec<X>, Error> {
        let (p, n) = self.pair()?;
        let span = n
            .checked_mul(s.max(1))
            .ok_or_else(|| Error::ty("list over 4 GiB"))?;
        if at(p, span)?.end > self.g.memory().len() {
            return Err(Error::ty("read past the end of memory"));
        }
        let mut out = Vec::new();
        for i in 0..n {
            out.push(f(&mut self.at(add(p, i * s)?))?);
        }
        Ok(out)
    }

    pub fn option<X>(
        &mut self,
        w: &Wit,
        f: impl FnOnce(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>,
    ) -> Result<Option<X>, Error> {
        let Wit::Option(x) = w else {
            return Err(not_wit("option", w));
        };
        match self.src {
            Src::Flat(_) => {
                if present(self.i32_raw()?)? {
                    return self.inner(|r| f(r, x)).map(Some);
                }
                for _ in 0..flat_len(x) {
                    self.raw()?;
                }
                Ok(None)
            }
            Src::Mem(p) => {
                if !present(tag(self.g, p, 1)?)? {
                    return Ok(None);
                }
                let (_, a) = size_align(x);
                f(&mut self.at(add(p, align_to(1, a))?), x).map(Some)
            }
        }
    }

    pub fn record(
        &mut self,
        w: &Wit,
        f: impl FnMut(&str, &Wit, &mut Reader<'_, '_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let fs = match w {
            Wit::Record(fs) => fs,
            Wit::Tree(_) | Wit::Node(_) => return self.tree(w, |r, w| r.record(w, f)),
            w => return Err(not_wit("record", w)),
        };
        self.fields(fs, f)
    }

    pub fn fields(
        &mut self,
        fs: &[Field],
        mut f: impl FnMut(&str, &Wit, &mut Reader<'_, '_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut names = fs.iter().map(|f| f.name.as_str());
        self.parts(fs.iter().map(|f| &f.ty), |w, r| {
            f(names.next().unwrap_or_default(), w, r)
        })
    }

    pub(crate) fn parts<'w>(
        &mut self,
        ws: impl IntoIterator<Item = &'w Wit>,
        mut f: impl FnMut(&Wit, &mut Reader<'_, '_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match self.src {
            Src::Flat(_) => self.inner(|r| ws.into_iter().try_for_each(|w| f(w, r))),
            Src::Mem(p) => {
                let mut o = Offsets::default();
                for w in ws {
                    let at = add(p, o.next(w))?;
                    f(w, &mut self.at(at))?;
                }
                Ok(())
            }
        }
    }

    pub fn tagged<X>(
        &mut self,
        w: &Wit,
        f: impl FnOnce(&str, &[Field], &mut Reader<'_, '_>) -> Result<X, Error>,
    ) -> Result<X, Error> {
        let cs = match w {
            Wit::Tagged(_, _, cs) => cs,
            Wit::Tree(_) | Wit::Node(_) => return self.tree(w, |r, w| r.tagged(w, f)),
            w => return Err(not_wit("tagged union", w)),
        };
        self.case_in(cs, |(kind, fs), r| f(kind, fs, r))
    }

    pub fn union<X>(
        &mut self,
        w: &Wit,
        f: impl FnOnce(&Kind<'_>, &Wit, &mut Reader<'_, '_>) -> Result<X, Error>,
    ) -> Result<X, Error> {
        let tree = self.on.map(|on| on.tree);
        if let Some(kind) = kind_in(tree, w) {
            return self.inner(|r| f(&kind, w, r));
        }
        match w {
            Wit::Tree(_) | Wit::Node(_) => self.tree(w, |r, w| r.union(w, f)),
            Wit::Union(kinds) => self.case_in(kinds.members(), |c, r| {
                let kind = kind_in(tree, c).ok_or_else(|| not_wit("one kind", c))?;
                f(&kind, c, r)
            }),
            w => Err(not_wit("union", w)),
        }
    }

    fn case_in<P: Payload, X>(
        &mut self,
        cs: &[P],
        f: impl FnOnce(&P, &mut Reader<'_, '_>) -> Result<X, Error>,
    ) -> Result<X, Error> {
        match self.src {
            Src::Flat(_) => {
                let i = self.i32_raw()?;
                let c = case_of(cs, i)?;
                let width = cs.iter().map(Payload::flat_len).max().unwrap_or(0);
                let mut got = [Raw::I32(0); MAX_FLAT_PARAMS];
                let Some(got) = got.get_mut(..width) else {
                    return Err(Error::ty("a union too wide to pass flat"));
                };
                for r in got.iter_mut() {
                    *r = self.raw()?;
                }
                let mut n = 0;
                c.flat_each(&mut |t| {
                    if let Some(r) = got.get_mut(n) {
                        *r = from_joined(*r, t);
                    }
                    n += 1;
                });
                let mut own = Reader {
                    g: &mut *self.g,
                    src: Src::Flat(&got[..n.min(width)]),
                    on: self.on,
                };
                f(c, &mut own)
            }
            Src::Mem(p) => {
                let (tn, off, _, _) = cases_layout(cs);
                let i = tag(self.g, p, tn)?;
                let c = case_of(cs, i)?;
                f(c, &mut self.at(add(p, off)?))
            }
        }
    }
}

enum Sink<'a> {
    Grow(&'a mut Vec<Raw>),
    Fill(&'a mut [Raw], usize),
}

impl Sink<'_> {
    fn push(&mut self, r: Raw) -> Result<(), Error> {
        match self {
            Sink::Grow(v) => v.push(r),
            Sink::Fill(s, n) => {
                *s.get_mut(*n)
                    .ok_or_else(|| Error::ty("more flat values than the call has room for"))? = r;
                *n += 1;
            }
        }
        Ok(())
    }

    fn len(&self) -> usize {
        match self {
            Sink::Grow(v) => v.len(),
            Sink::Fill(_, n) => *n,
        }
    }

    fn get_mut(&mut self, i: usize) -> Option<&mut Raw> {
        match self {
            Sink::Grow(v) => v.get_mut(i),
            Sink::Fill(s, n) if i < *n => s.get_mut(i),
            Sink::Fill(..) => None,
        }
    }
}

enum Dst<'a> {
    Flat(Sink<'a>),
    Mem(u32),
}

#[derive(Clone, Copy)]
struct Writing<'a> {
    tree: &'a Tree,
    depth: u32,
}

pub struct Writer<'a> {
    g: &'a mut dyn Memory,
    dst: Dst<'a>,
    on: Option<Writing<'a>>,
}

impl<'a> Writer<'a> {
    pub fn flat(g: &'a mut dyn Memory, out: &'a mut Vec<Raw>) -> Self {
        Writer {
            g,
            dst: Dst::Flat(Sink::Grow(out)),
            on: None,
        }
    }

    pub fn mem(g: &'a mut dyn Memory, at: u32) -> Self {
        Writer {
            g,
            dst: Dst::Mem(at),
            on: None,
        }
    }

    fn fill(g: &'a mut dyn Memory, out: &'a mut [Raw]) -> Self {
        Writer {
            g,
            dst: Dst::Flat(Sink::Fill(out, 0)),
            on: None,
        }
    }

    fn at(&mut self, at: u32) -> Writer<'_> {
        Writer {
            g: &mut *self.g,
            dst: Dst::Mem(at),
            on: self.on,
        }
    }

    pub fn tree(
        &mut self,
        w: &Wit,
        f: impl FnOnce(&Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let on = match (w, self.on) {
            (Wit::Tree(tree), on) => Writing {
                tree,
                depth: on.map_or(0, |on| on.depth),
            },
            (_, Some(on)) => on,
            (w, None) => return Err(not_wit("a type that holds itself", w)),
        };
        let def = def_of(on.tree, w)?;
        if on.depth >= MAX_DEEP {
            return Err(too_deep());
        }
        let (size, align) = size_align(def);
        let at = realloc(self.g, align, size)?;
        let mut own = Writer {
            g: &mut *self.g,
            dst: Dst::Mem(at),
            on: Some(Writing {
                depth: on.depth + 1,
                ..on
            }),
        };
        f(def, &mut own)?;
        self.word(at)
    }

    fn emit(&mut self, r: Raw, b: &[u8]) -> Result<(), Error> {
        match &mut self.dst {
            Dst::Flat(s) => s.push(r),
            Dst::Mem(p) => write(self.g, *p, b),
        }
    }

    fn word(&mut self, x: u32) -> Result<(), Error> {
        self.emit(Raw::I32(x.cast_signed()), &x.to_le_bytes())
    }

    fn pair(&mut self, a: u32, b: u32) -> Result<(), Error> {
        match &mut self.dst {
            Dst::Flat(s) => {
                s.push(Raw::I32(a.cast_signed()))?;
                s.push(Raw::I32(b.cast_signed()))
            }
            Dst::Mem(p) => {
                let p = *p;
                write(self.g, p, &a.to_le_bytes())?;
                write(self.g, add(p, 4)?, &b.to_le_bytes())
            }
        }
    }

    fn zeros(&mut self, w: &Wit) -> Result<(), Error> {
        let Dst::Flat(s) = &mut self.dst else {
            return Ok(());
        };
        let mut out = Ok(());
        flat_each(w, &mut |t| {
            if out.is_ok() {
                out = s.push(t.zero());
            }
        });
        out
    }

    pub fn s8(&mut self, w: &Wit, x: i8) -> Result<(), Error> {
        match w {
            Wit::S8 => self.emit(Raw::I32(i32::from(x)), &x.to_le_bytes()),
            w => Err(not_wit("s8", w)),
        }
    }

    pub fn s16(&mut self, w: &Wit, x: i16) -> Result<(), Error> {
        match w {
            Wit::S16 => self.emit(Raw::I32(i32::from(x)), &x.to_le_bytes()),
            w => Err(not_wit("s16", w)),
        }
    }

    pub fn u8(&mut self, w: &Wit, x: u8) -> Result<(), Error> {
        match w {
            Wit::U8 => self.emit(Raw::I32(i32::from(x)), &x.to_le_bytes()),
            w => Err(not_wit("u8", w)),
        }
    }

    pub fn u16(&mut self, w: &Wit, x: u16) -> Result<(), Error> {
        match w {
            Wit::U16 => self.emit(Raw::I32(i32::from(x)), &x.to_le_bytes()),
            w => Err(not_wit("u16", w)),
        }
    }

    pub fn u64(&mut self, w: &Wit, x: u64) -> Result<(), Error> {
        match w {
            Wit::U64 => self.emit(Raw::I64(x.cast_signed()), &x.to_le_bytes()),
            w => Err(not_wit("u64", w)),
        }
    }

    pub fn s32(&mut self, w: &Wit, x: i32) -> Result<(), Error> {
        match w {
            Wit::S32 => self.word(x.cast_unsigned()),
            w => Err(not_wit("s32", w)),
        }
    }

    pub fn u32(&mut self, w: &Wit, x: u32) -> Result<(), Error> {
        match w {
            Wit::U32 => self.word(x),
            w => Err(not_wit("u32", w)),
        }
    }

    pub fn f32(&mut self, w: &Wit, x: f32) -> Result<(), Error> {
        match w {
            Wit::F32 => self.emit(Raw::F32(x.to_bits()), &x.to_le_bytes()),
            w => Err(not_wit("f32", w)),
        }
    }

    pub fn s64(&mut self, w: &Wit, x: i64) -> Result<(), Error> {
        whole_fits(w, x)?;
        self.emit(Raw::I64(x), &x.to_le_bytes())
    }

    pub fn decimal(&mut self, w: &Wit, d: Decimal) -> Result<(), Error> {
        if *w != Wit::Decimal {
            return Err(not_wit("decimal", w));
        }
        let (lo, hi) = decimal_words(d);
        let (lo, hi) = (lo.cast_signed(), hi.cast_signed());
        match &mut self.dst {
            Dst::Flat(s) => {
                s.push(Raw::I64(lo))?;
                s.push(Raw::I64(hi))
            }
            Dst::Mem(p) => {
                let p = *p;
                write(self.g, p, &lo.to_le_bytes())?;
                write(self.g, add(p, 8)?, &hi.to_le_bytes())
            }
        }
    }

    pub fn places(&mut self, w: &Wit, n: Places) -> Result<(), Error> {
        if *w != Wit::Places {
            return Err(not_wit("Places", w));
        }
        self.word(n.get())
    }

    pub fn f64(&mut self, w: &Wit, x: f64) -> Result<(), Error> {
        number_fits(w, x)?;
        self.emit(Raw::F64(x.to_bits()), &x.to_le_bytes())
    }

    pub fn bool(&mut self, w: &Wit, x: bool) -> Result<(), Error> {
        match w {
            Wit::Bool => self.emit(Raw::I32(i32::from(x)), &[u8::from(x)]),
            w => Err(not_wit("bool", w)),
        }
    }

    pub fn case(&mut self, w: &Wit, name: &str) -> Result<(), Error> {
        let Wit::Enum(_, cs) = w else {
            return Err(not_wit("enum", w));
        };
        let i = cs
            .iter()
            .position(|c| c == name)
            .ok_or_else(|| Error::ty(format!("`{name}` is not a case of {w:?}")))?;
        let i = u32::try_from(i).map_err(|_| Error::ty("too many cases"))?;
        let n = tag_size(cs.len()) as usize;
        self.emit(Raw::I32(i.cast_signed()), &i.to_le_bytes()[..n])
    }

    pub fn string(&mut self, w: &Wit, s: &str) -> Result<(), Error> {
        text_fits(w, s)?;
        let n = u32::try_from(s.len()).map_err(|_| Error::ty("string over 4 GiB"))?;
        let p = realloc(self.g, 1, n)?;
        write(self.g, p, s.as_bytes())?;
        self.pair(p, n)
    }

    pub fn bytes(&mut self, w: &Wit, b: &[u8]) -> Result<(), Error> {
        match w {
            Wit::List(el) if **el == Wit::U8 => {
                let n = u32::try_from(b.len()).map_err(|_| Error::ty("list over 4 GiB"))?;
                let p = realloc(self.g, 1, n)?;
                write(self.g, p, b)?;
                self.pair(p, n)
            }
            w => Err(not_wit("list<u8>", w)),
        }
    }

    pub fn handle(&mut self, w: &Wit, h: u32) -> Result<(), Error> {
        match w {
            Wit::Handle(_) => self.word(h),
            w => Err(not_wit("handle", w)),
        }
    }

    pub fn func(&mut self, w: &Wit, f: &FuncRef) -> Result<(), Error> {
        let own = closed(self.on.map(|on| on.tree), w);
        let Wit::Func(ft) = &*own else {
            return Err(not_wit("func", w));
        };
        if **ft != *f.ty {
            return Err(Error::ty(format!(
                "a function of type {:?} where {:?} goes",
                f.ty, ft
            )));
        }
        self.func_at(&f.at)
    }

    pub(crate) fn func_at(&mut self, at: &FnAt) -> Result<(), Error> {
        let v = match at {
            FnAt::Host(c) => {
                let h = self.g.give_fn(c)?;
                if h > u32::MAX >> 2 {
                    return Err(Error::engine("function handles ran out"));
                }
                (h << 2) | HOST_FN
            }
            FnAt::Guest {
                prog,
                call_gen,
                ptr,
                block,
            } => {
                if self.g.program() != Some(*prog) {
                    return Err(Error::ty("a function value belongs to another program"));
                }
                match block {
                    Some(b) => {
                        self.g.held_given(true);
                        b.get().ok_or_else(|| {
                            Error::ty("the call that kept this function did not finish")
                        })?
                    }
                    None if self.g.call_gen() == *call_gen => *ptr,
                    None => {
                        return Err(Error::ty(
                            "a function value belonged to an earlier call: keep it with `cx.keep` while that call runs",
                        ));
                    }
                }
            }
        };
        self.word(v)
    }

    pub fn list<X>(
        &mut self,
        w: &Wit,
        xs: impl ExactSizeIterator<Item = X>,
        mut f: impl FnMut(X, &Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let Wit::List(el) = w else {
            return Err(not_wit("list", w));
        };
        self.items(size_align(el), xs, |x, wr| f(x, el, wr))
    }

    pub(crate) fn items<X>(
        &mut self,
        (size, align): (u32, u32),
        xs: impl ExactSizeIterator<Item = X>,
        mut f: impl FnMut(X, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let n = u32::try_from(xs.len()).map_err(|_| Error::ty("list too long"))?;
        let bytes = n
            .checked_mul(size)
            .ok_or_else(|| Error::ty("list over 4 GiB"))?;
        let p = realloc(self.g, align, bytes)?;
        for (i, x) in (0..n).zip(xs) {
            f(x, &mut self.at(add(p, i * size)?))?;
        }
        self.pair(p, n)
    }

    pub fn option<X>(
        &mut self,
        w: &Wit,
        x: Option<X>,
        f: impl FnOnce(X, &Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let Wit::Option(xw) = w else {
            return Err(not_wit("option", w));
        };
        match self.dst {
            Dst::Flat(_) => {
                self.word(u32::from(x.is_some()))?;
                match x {
                    Some(x) => f(x, xw, self),
                    None => self.zeros(xw),
                }
            }
            Dst::Mem(p) => {
                write(self.g, p, &[u8::from(x.is_some())])?;
                match x {
                    Some(x) => {
                        let (_, a) = size_align(xw);
                        f(x, xw, &mut self.at(add(p, align_to(1, a))?))
                    }
                    None => Ok(()),
                }
            }
        }
    }

    pub fn record(
        &mut self,
        w: &Wit,
        f: impl FnMut(&str, &Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let fs = match w {
            Wit::Record(fs) => fs,
            Wit::Tree(_) | Wit::Node(_) => return self.tree(w, |w, wr| wr.record(w, f)),
            w => return Err(not_wit("record", w)),
        };
        self.fields(fs, f)
    }

    pub fn fields(
        &mut self,
        fs: &[Field],
        mut f: impl FnMut(&str, &Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut names = fs.iter().map(|f| f.name.as_str());
        self.parts(fs.iter().map(|f| &f.ty), |w, wr| {
            f(names.next().unwrap_or_default(), w, wr)
        })
    }

    pub(crate) fn parts<'w>(
        &mut self,
        ws: impl IntoIterator<Item = &'w Wit>,
        mut f: impl FnMut(&Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match self.dst {
            Dst::Flat(_) => ws.into_iter().try_for_each(|w| f(w, self)),
            Dst::Mem(p) => {
                let mut o = Offsets::default();
                for w in ws {
                    let at = add(p, o.next(w))?;
                    f(w, &mut self.at(at))?;
                }
                Ok(())
            }
        }
    }

    pub fn tagged(
        &mut self,
        w: &Wit,
        kind: &str,
        f: impl FnOnce(&[Field], &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let cs = match w {
            Wit::Tagged(_, _, cs) => cs,
            Wit::Tree(_) | Wit::Node(_) => return self.tree(w, |w, wr| wr.tagged(w, kind, f)),
            w => return Err(not_wit("tagged union", w)),
        };
        let i = cs
            .iter()
            .position(|(k, _)| k == kind)
            .ok_or_else(|| Error::ty(format!("\"{kind}\" is not a kind of {w:?}")))?;
        let i = u32::try_from(i).map_err(|_| Error::ty("too many cases"))?;
        self.case_in(cs, i, |(_, fs), wr| f(fs, wr))
    }

    pub fn union(
        &mut self,
        w: &Wit,
        takes: &dyn Fn(&Kind<'_>) -> bool,
        f: impl FnOnce(&Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let tree = self.on.map(|on| on.tree);
        let own = |w: &Wit| kind_in(tree, w).is_some_and(|kind| takes(&kind));
        match w {
            w if kind_in(tree, w).is_some() => f(w, self),
            Wit::Union(kinds) => {
                let all = kinds.members();
                let Some(at) = all.iter().position(own) else {
                    return Err(Error::ty(format!("a value of no kind of {w:?}")));
                };
                if all[at + 1..].iter().any(own) {
                    return f(w, self);
                }
                let at = u32::try_from(at).map_err(|_| Error::ty("too many cases"))?;
                self.case_in(all, at, f)
            }
            Wit::Tree(_) | Wit::Node(_) => self.tree(w, |w, wr| wr.union(w, takes, f)),
            w => Err(not_wit("union", w)),
        }
    }

    fn case_in<P: Payload>(
        &mut self,
        cs: &[P],
        i: u32,
        f: impl FnOnce(&P, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let c = case_of(cs, i)?;
        match self.dst {
            Dst::Flat(_) => {
                self.word(i)?;
                let start = match &self.dst {
                    Dst::Flat(s) => s.len(),
                    Dst::Mem(_) => 0,
                };
                f(c, self)?;
                let Dst::Flat(s) = &mut self.dst else {
                    return Ok(());
                };
                for (j, t) in joined(cs).into_iter().enumerate() {
                    match s.get_mut(start + j) {
                        Some(r) => *r = to_joined(*r, t),
                        None => s.push(t.zero())?,
                    }
                }
                Ok(())
            }
            Dst::Mem(p) => {
                let (tn, off, _, _) = cases_layout(cs);
                write(self.g, p, &i.to_le_bytes()[..tn as usize])?;
                f(c, &mut self.at(add(p, off)?))
            }
        }
    }
}

enum PSrc<'s> {
    Flat(&'s [Raw]),
    Mem { base: u32, off: Offsets },
}

pub struct Params<'g, 's> {
    g: &'g mut dyn Memory,
    params: &'s [Wit],
    i: usize,
    src: PSrc<'s>,
}

impl<'g, 's> Params<'g, 's> {
    pub fn new(
        g: &'g mut dyn Memory,
        params: &'s [Wit],
        spilled: bool,
        args: &'s [Raw],
    ) -> Result<Self, Error> {
        let src = if spilled {
            PSrc::Mem {
                base: u32_of(args.first())?,
                off: Offsets::default(),
            }
        } else {
            PSrc::Flat(args)
        };
        Ok(Params {
            g,
            params,
            i: 0,
            src,
        })
    }

    pub fn next<X>(
        &mut self,
        f: impl FnOnce(&mut Reader<'_, '_>, &Wit) -> Result<X, Error>,
    ) -> Result<X, Error> {
        let params = self.params;
        let w = params
            .get(self.i)
            .ok_or_else(|| Error::ty("more values than the call takes"))?;
        self.i += 1;
        match &mut self.src {
            PSrc::Flat(rest) => {
                let mut r = Reader {
                    g: &mut *self.g,
                    src: Src::Flat(rest),
                    on: None,
                };
                let x = f(&mut r, w)?;
                if let Src::Flat(left) = r.src {
                    *rest = left;
                }
                Ok(x)
            }
            PSrc::Mem { base, off } => {
                let at = add(*base, off.next(w))?;
                f(&mut Reader::mem(&mut *self.g, at), w)
            }
        }
    }

    pub fn left(&self) -> usize {
        self.params.len().saturating_sub(self.i)
    }

    pub fn finish(self) -> Result<(), Error> {
        if self.i == self.params.len() {
            return Ok(());
        }
        Err(Error::ty(format!(
            "{} values where {} go",
            self.i,
            self.params.len()
        )))
    }
}

enum PDst<'a> {
    Flat(&'a mut Vec<Raw>),
    Mem { base: u32, off: Offsets },
}

pub struct ParamsOut<'a> {
    g: &'a mut dyn Memory,
    params: &'a [Wit],
    i: usize,
    dst: PDst<'a>,
}

impl<'a> ParamsOut<'a> {
    pub fn new(
        g: &'a mut dyn Memory,
        params: &'a [Wit],
        out: &'a mut Vec<Raw>,
    ) -> Result<Self, Error> {
        let dst = if spills(params) {
            let (size, align) = layout(params);
            let base = realloc(g, align, size)?;
            out.push(Raw::I32(base.cast_signed()));
            PDst::Mem {
                base,
                off: Offsets::default(),
            }
        } else {
            PDst::Flat(out)
        };
        Ok(ParamsOut {
            g,
            params,
            i: 0,
            dst,
        })
    }

    pub(crate) fn memory(&mut self) -> &mut dyn Memory {
        &mut *self.g
    }

    pub fn put(
        &mut self,
        f: impl FnOnce(&Wit, &mut Writer<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let params = self.params;
        let w = params
            .get(self.i)
            .ok_or_else(|| Error::ty("more values than the call takes"))?;
        self.i += 1;
        match &mut self.dst {
            PDst::Flat(out) => f(w, &mut Writer::flat(&mut *self.g, out)),
            PDst::Mem { base, off } => {
                let at = add(*base, off.next(w))?;
                f(w, &mut Writer::mem(&mut *self.g, at))
            }
        }
    }

    pub fn finish(self) -> Result<(), Error> {
        if self.i == self.params.len() {
            return Ok(());
        }
        Err(Error::ty(format!(
            "{} values where {} go",
            self.i,
            self.params.len()
        )))
    }
}

pub fn load(g: &mut dyn Memory, w: &Wit, p: u32) -> Result<Val, Error> {
    Val::lift(&mut Reader::mem(g, p), w)
}

pub fn store(g: &mut dyn Memory, w: &Wit, v: &Val, p: u32) -> Result<(), Error> {
    v.lower(w, &mut Writer::mem(g, p))
}

pub fn to_flat(g: &mut dyn Memory, w: &Wit, v: &Val, out: &mut Vec<Raw>) -> Result<(), Error> {
    v.lower(w, &mut Writer::flat(g, out))
}

pub fn from_flat(g: &mut dyn Memory, w: &Wit, raw: &[Raw]) -> Result<Val, Error> {
    Val::lift(&mut Reader::flat(g, raw), w)
}

pub fn spills(params: &[Wit]) -> bool {
    params.iter().map(flat_len).sum::<usize>() > MAX_FLAT_PARAMS
}

pub fn lift_params(
    g: &mut dyn Memory,
    params: &[Wit],
    spilled: bool,
    args: &[Raw],
) -> Result<Vec<Val>, Error> {
    let mut p = Params::new(g, params, spilled, args)?;
    let mut out = Vec::with_capacity(params.len());
    for _ in params {
        out.push(p.next(Val::lift)?);
    }
    p.finish()?;
    Ok(out)
}

pub fn lower_params(
    g: &mut dyn Memory,
    params: &[Wit],
    vals: &[Val],
    out: &mut Vec<Raw>,
) -> Result<(), Error> {
    if params.len() != vals.len() {
        return Err(Error::ty(format!(
            "{} values where {} go",
            vals.len(),
            params.len()
        )));
    }
    let mut p = ParamsOut::new(g, params, out)?;
    for v in vals {
        p.put(|w, wr| v.lower(w, wr))?;
    }
    p.finish()
}

struct Given<'v>(Option<&'v Val>);

impl Given<'_> {
    fn lower(&self, wr: &mut Writer<'_>, w: Option<&Wit>) -> Result<(), Error> {
        match (w, self.0) {
            (None, None) => Ok(()),
            (Some(w), Some(v)) => v.lower(w, wr),
            (w, v) => Err(Error::ty(format!("result {v:?} does not fit {w:?}"))),
        }
    }
}

pub fn give_result(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    v: Option<&Val>,
    args: &[Raw],
    results: &mut [Raw],
) -> Result<(), Error> {
    out_of(g, w, args, results, |wr| Given(v).lower(wr, w))
}

pub fn take_result(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    results: &[Raw],
) -> Result<Option<Val>, Error> {
    let Some(x) = w else {
        return Ok(None);
    };
    in_of(g, w, results, |r| Val::lift(r, x)).map(Some)
}

fn in_of<X>(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    results: &[Raw],
    f: impl FnOnce(&mut Reader<'_, '_>) -> Result<X, Error>,
) -> Result<X, Error> {
    match w {
        Some(x) if flat_len(x) > 1 => {
            let p = u32_of(results.first())?;
            f(&mut Reader::mem(g, p))
        }
        _ => f(&mut Reader::flat(g, results)),
    }
}

fn out_of(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    args: &[Raw],
    results: &mut [Raw],
    f: impl FnOnce(&mut Writer<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    match w {
        Some(x) if flat_len(x) > 1 => {
            let p = u32_of(args.last())?;
            f(&mut Writer::mem(g, p))
        }
        _ => f(&mut Writer::fill(g, results)),
    }
}

pub(crate) fn take<R: Ret>(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    results: &[Raw],
) -> Result<R, Error> {
    in_of(g, w, results, |r| R::lift_ret(r, w))
}

pub(crate) fn give<R: Ret>(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    v: &R,
    args: &[Raw],
    results: &mut [Raw],
) -> Result<(), Error> {
    out_of(g, w, args, results, |wr| v.lower_ret(wr, w))
}

pub(crate) enum Stash {
    Flat(Vec<Raw>),
    Mem(u32, u32),
}

pub(crate) fn stash<R: Ret>(g: &mut dyn Memory, w: Option<&Wit>, v: &R) -> Result<Stash, Error> {
    match w {
        Some(x) if flat_len(x) > 1 => {
            let (size, align) = size_align(x);
            let p = realloc(g, align, size)?;
            v.lower_ret(&mut Writer::mem(g, p), w)?;
            Ok(Stash::Mem(p, size))
        }
        _ => {
            let mut out = Vec::new();
            v.lower_ret(&mut Writer::flat(g, &mut out), w)?;
            Ok(Stash::Flat(out))
        }
    }
}

pub(crate) fn unstash(
    g: &mut dyn Memory,
    s: Stash,
    args: &[Raw],
    results: &mut [Raw],
) -> Result<(), Error> {
    match s {
        Stash::Flat(v) => {
            for (r, x) in results.iter_mut().zip(v) {
                *r = x;
            }
            Ok(())
        }
        Stash::Mem(p, n) => {
            let to = u32_of(args.last())?;
            let b = read(g, p, n)?;
            write(g, to, &b)
        }
    }
}
