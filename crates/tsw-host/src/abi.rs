use std::sync::Arc;

use tsw::Wit;

pub use crate::engine::{Raw, RawTy};
use crate::error::Error;
use crate::val::{FuncRef, Val};

pub const MAX_FLAT_PARAMS: usize = 16;

pub trait Memory {
    fn memory(&mut self) -> &mut [u8];
    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, Error>;

    fn program(&mut self) -> Option<u64> {
        None
    }
}

fn align_to(n: u32, a: u32) -> u32 {
    n.checked_next_multiple_of(a).unwrap_or(u32::MAX)
}

fn add(p: u32, o: u32) -> Result<u32, Error> {
    p.checked_add(o)
        .ok_or_else(|| Error::ty("address past 4 GiB"))
}

fn tag_of(b: &[u8]) -> u32 {
    b.iter().rev().fold(0u32, |a, x| a << 8 | u32::from(*x))
}

pub fn flat(w: &Wit, out: &mut Vec<RawTy>) {
    flat_each(w, &mut |t| out.push(t));
}

fn flat_each(w: &Wit, out: &mut impl FnMut(RawTy)) {
    match w {
        Wit::S64 => out(RawTy::I64),
        Wit::F64 => out(RawTy::F64),
        Wit::F32 => out(RawTy::F32),
        Wit::S32 | Wit::U32 => out(RawTy::I32),
        Wit::String | Wit::List(_) => {
            out(RawTy::I32);
            out(RawTy::I32);
        }
        Wit::Record(fs) => {
            for (_, f) in fs {
                flat_each(f, out);
            }
        }
        Wit::Option(x) => {
            out(RawTy::I32);
            flat_each(x, out);
        }
        Wit::Bool | Wit::Handle(_) | Wit::Func | Wit::Enum(..) => out(RawTy::I32),
        Wit::Variant(cs) => {
            out(RawTy::I32);
            for t in joined(cs) {
                out(t);
            }
        }
    }
}

fn joined(cs: &[Wit]) -> Vec<RawTy> {
    let mut out: Vec<RawTy> = Vec::new();
    let mut one = Vec::new();
    for c in cs {
        one.clear();
        flat(c, &mut one);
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

fn variant_layout(cs: &[Wit]) -> (u32, u32, u32, u32) {
    let tag = tag_size(cs.len());
    let (mut ps, mut pa) = (0, 1);
    for c in cs {
        let (s, a) = size_align(c);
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

fn case_of(cs: &[Wit], i: u32) -> Result<&Wit, Error> {
    usize::try_from(i)
        .ok()
        .and_then(|i| cs.get(i))
        .ok_or_else(|| Error::ty(format!("variant case {i} past its last case")))
}

pub fn flat_len(w: &Wit) -> usize {
    match w {
        Wit::String | Wit::List(_) => 2,
        Wit::Record(fs) => fs.iter().map(|(_, f)| flat_len(f)).sum(),
        Wit::Option(x) => 1 + flat_len(x),
        Wit::Variant(cs) => 1 + cs.iter().map(flat_len).max().unwrap_or(0),
        Wit::S32
        | Wit::U32
        | Wit::S64
        | Wit::F32
        | Wit::F64
        | Wit::Bool
        | Wit::Handle(_)
        | Wit::Func
        | Wit::Enum(..) => 1,
    }
}

pub fn size_align(w: &Wit) -> (u32, u32) {
    match w {
        Wit::S64 | Wit::F64 => (8, 8),
        Wit::S32 | Wit::U32 | Wit::F32 => (4, 4),
        Wit::Bool => (1, 1),
        Wit::Enum(_, cs) => {
            let n = tag_size(cs.len());
            (n, n)
        }
        Wit::String | Wit::List(_) => (8, 4),
        Wit::Record(fs) => layout(fs.iter().map(|(_, f)| f)).0,
        Wit::Option(x) => {
            let (s, a) = size_align(x);
            (align_to(align_to(1, a).saturating_add(s), a), a)
        }
        Wit::Handle(_) | Wit::Func => (4, 4),
        Wit::Variant(cs) => {
            let (_, _, s, a) = variant_layout(cs);
            (s, a)
        }
    }
}

fn layout<'a>(fields: impl Iterator<Item = &'a Wit>) -> ((u32, u32), Vec<u32>) {
    let (mut s, mut a) = (0, 1);
    let mut offs = Vec::new();
    for f in fields {
        let (fs, fa) = size_align(f);
        s = align_to(s, fa);
        offs.push(s);
        s = s.saturating_add(fs);
        a = a.max(fa);
    }
    ((align_to(s, a), a), offs)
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
    let b = read(g, p, 4)?;
    let b: [u8; 4] = b.try_into().map_err(|_| Error::ty("short read"))?;
    Ok(u32::from_le_bytes(b))
}

pub(crate) fn read_i64(g: &mut dyn Memory, p: u32) -> Result<i64, Error> {
    let b = read(g, p, 8)?;
    let b: [u8; 8] = b.try_into().map_err(|_| Error::ty("short read"))?;
    Ok(i64::from_le_bytes(b))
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

fn case_index(w: &Wit, cs: &[String], name: &str) -> Result<u32, Error> {
    let i = cs
        .iter()
        .position(|c| c == name)
        .ok_or_else(|| Error::ty(format!("`{name}` is not a case of {w:?}")))?;
    u32::try_from(i).map_err(|_| Error::ty("too many cases"))
}

fn case(cs: &[String], i: u32) -> Result<Val, Error> {
    usize::try_from(i)
        .ok()
        .and_then(|i| cs.get(i))
        .map(|c| Val::Enum(c.clone()))
        .ok_or_else(|| Error::ty(format!("enum position {i} past its last case")))
}

fn string(g: &mut dyn Memory, p: u32, n: u32) -> Result<Val, Error> {
    let b = read(g, p, n)?;
    String::from_utf8(b)
        .map(Val::String)
        .map_err(|e| Error::ty(format!("string is not UTF-8: {e}")))
}

fn list(g: &mut dyn Memory, el: &Wit, p: u32, n: u32) -> Result<Val, Error> {
    let (s, _) = size_align(el);
    let span = n
        .checked_mul(s.max(1))
        .ok_or_else(|| Error::ty("list over 4 GiB"))?;
    let r = at(p, span)?;
    if r.end > g.memory().len() {
        return Err(Error::ty("read past the end of memory"));
    }
    let mut out = Vec::new();
    for i in 0..n {
        out.push(load(g, el, add(p, i * s)?)?);
    }
    Ok(Val::List(out))
}

fn present(d: u32) -> Result<bool, Error> {
    match d {
        0 => Ok(false),
        1 => Ok(true),
        d => Err(Error::ty(format!("option discriminant {d} is not 0 or 1"))),
    }
}

pub fn load(g: &mut dyn Memory, w: &Wit, p: u32) -> Result<Val, Error> {
    Ok(match w {
        Wit::S32 => Val::S32(word(g, p)?.cast_signed()),
        Wit::U32 => Val::U32(word(g, p)?),
        Wit::F32 => Val::F32(f32::from_bits(word(g, p)?)),
        Wit::S64 => Val::S64(read_i64(g, p)?),
        Wit::F64 => Val::F64(f64::from_bits(read_i64(g, p)?.cast_unsigned())),
        Wit::Bool => Val::Bool(read(g, p, 1)?.first().is_some_and(|b| *b != 0)),
        Wit::Enum(_, cs) => {
            let b = read(g, p, size_align(w).0)?;
            case(cs, tag_of(&b))?
        }
        Wit::String => {
            let (q, n) = (word(g, p)?, word(g, add(p, 4)?)?);
            string(g, q, n)?
        }
        Wit::List(el) => {
            let (q, n) = (word(g, p)?, word(g, add(p, 4)?)?);
            list(g, el, q, n)?
        }
        Wit::Record(fs) => {
            let (_, offs) = layout(fs.iter().map(|(_, f)| f));
            let mut out = Vec::new();
            for ((name, f), o) in fs.iter().zip(offs) {
                out.push((name.clone(), load(g, f, add(p, o)?)?));
            }
            Val::Record(out)
        }
        Wit::Option(x) => {
            if present(tag_of(&read(g, p, 1)?))? {
                let (_, a) = size_align(x);
                Val::Option(Some(Box::new(load(g, x, add(p, align_to(1, a))?)?)))
            } else {
                Val::Option(None)
            }
        }
        Wit::Handle(_) => Val::Handle(word(g, p)?),
        Wit::Func => return Err(Error::ty("a function cannot sit in memory")),
        Wit::Variant(cs) => {
            let (tag, off, _, _) = variant_layout(cs);
            let i = tag_of(&read(g, p, tag)?);
            Val::Variant(i, Box::new(load(g, case_of(cs, i)?, add(p, off)?)?))
        }
    })
}

fn put_str(g: &mut dyn Memory, s: &str) -> Result<(u32, u32), Error> {
    let n = u32::try_from(s.len()).map_err(|_| Error::ty("string over 4 GiB"))?;
    let p = realloc(g, 1, n)?;
    write(g, p, s.as_bytes())?;
    Ok((p, n))
}

fn put_list(g: &mut dyn Memory, el: &Wit, xs: &[Val]) -> Result<(u32, u32), Error> {
    let (size, align) = size_align(el);
    let n = u32::try_from(xs.len()).map_err(|_| Error::ty("list too long"))?;
    let bytes = n
        .checked_mul(size)
        .ok_or_else(|| Error::ty("list over 4 GiB"))?;
    let p = realloc(g, align, bytes)?;
    for (i, x) in (0..n).zip(xs) {
        store(g, el, x, add(p, i * size)?)?;
    }
    Ok((p, n))
}

fn field<'a>(vs: &'a [(String, Val)], name: &str) -> Result<&'a Val, Error> {
    vs.iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
        .ok_or_else(|| Error::ty(format!("no field `{name}`")))
}

fn mismatch(w: &Wit, v: &Val) -> Error {
    Error::ty(format!("{v:?} does not fit {w:?}"))
}

pub fn store(g: &mut dyn Memory, w: &Wit, v: &Val, p: u32) -> Result<(), Error> {
    match (w, v) {
        (Wit::S32, Val::S32(x)) => write(g, p, &x.to_le_bytes()),
        (Wit::U32, Val::U32(x)) => write(g, p, &x.to_le_bytes()),
        (Wit::F32, Val::F32(x)) => write(g, p, &x.to_le_bytes()),
        (Wit::S64, Val::S64(x)) => write(g, p, &x.to_le_bytes()),
        (Wit::F64, Val::F64(x)) => write(g, p, &x.to_le_bytes()),
        (Wit::Bool, Val::Bool(b)) => write(g, p, &[u8::from(*b)]),
        (Wit::Enum(_, cs), Val::Enum(x)) => {
            let i = case_index(w, cs, x)?;
            let n = size_align(w).0 as usize;
            write(g, p, &i.to_le_bytes()[..n])
        }
        (Wit::String, Val::String(s)) => {
            let (q, n) = put_str(g, s)?;
            write(g, p, &q.to_le_bytes())?;
            write(g, add(p, 4)?, &n.to_le_bytes())
        }
        (Wit::List(el), Val::List(xs)) => {
            let (q, n) = put_list(g, el, xs)?;
            write(g, p, &q.to_le_bytes())?;
            write(g, add(p, 4)?, &n.to_le_bytes())
        }
        (Wit::Record(fs), Val::Record(vs)) if fs.len() == vs.len() => {
            let (_, offs) = layout(fs.iter().map(|(_, f)| f));
            for ((name, f), o) in fs.iter().zip(offs) {
                store(g, f, field(vs, name)?, add(p, o)?)?;
            }
            Ok(())
        }
        (Wit::Option(x), Val::Option(o)) => {
            write(g, p, &[u8::from(o.is_some())])?;
            match o {
                Some(v) => {
                    let (_, a) = size_align(x);
                    store(g, x, v, add(p, align_to(1, a))?)
                }
                None => Ok(()),
            }
        }
        (Wit::Handle(_), Val::Handle(h)) => write(g, p, &h.to_le_bytes()),
        (Wit::Variant(cs), Val::Variant(i, x)) => {
            let (tag, off, _, _) = variant_layout(cs);
            let c = case_of(cs, *i)?;
            write(g, p, &i.to_le_bytes()[..tag as usize])?;
            store(g, c, x, add(p, off)?)
        }
        _ => Err(mismatch(w, v)),
    }
}

fn zeros(w: &Wit, out: &mut Vec<Raw>) {
    let mut tys = Vec::new();
    flat(w, &mut tys);
    out.extend(tys.into_iter().map(RawTy::zero));
}

pub fn to_flat(g: &mut dyn Memory, w: &Wit, v: &Val, out: &mut Vec<Raw>) -> Result<(), Error> {
    match (w, v) {
        (Wit::S32, Val::S32(x)) => out.push(Raw::I32(*x)),
        (Wit::U32, Val::U32(x)) => out.push(Raw::I32(x.cast_signed())),
        (Wit::F32, Val::F32(x)) => out.push(Raw::F32(x.to_bits())),
        (Wit::S64, Val::S64(x)) => out.push(Raw::I64(*x)),
        (Wit::F64, Val::F64(x)) => out.push(Raw::F64(x.to_bits())),
        (Wit::Bool, Val::Bool(b)) => out.push(Raw::I32(i32::from(*b))),
        (Wit::Enum(_, cs), Val::Enum(x)) => {
            out.push(Raw::I32(case_index(w, cs, x)?.cast_signed()));
        }
        (Wit::String, Val::String(s)) => {
            let (p, n) = put_str(g, s)?;
            out.extend([Raw::I32(p.cast_signed()), Raw::I32(n.cast_signed())]);
        }
        (Wit::List(el), Val::List(xs)) => {
            let (p, n) = put_list(g, el, xs)?;
            out.extend([Raw::I32(p.cast_signed()), Raw::I32(n.cast_signed())]);
        }
        (Wit::Record(fs), Val::Record(vs)) if fs.len() == vs.len() => {
            for (name, f) in fs {
                to_flat(g, f, field(vs, name)?, out)?;
            }
        }
        (Wit::Option(x), Val::Option(o)) => {
            out.push(Raw::I32(i32::from(o.is_some())));
            match o {
                Some(v) => to_flat(g, x, v, out)?,
                None => zeros(x, out),
            }
        }
        (Wit::Handle(_), Val::Handle(h)) => out.push(Raw::I32(h.cast_signed())),
        (Wit::Func, Val::Func(f)) => {
            if g.program() != Some(f.prog) {
                return Err(Error::ty("a function value belongs to another program"));
            }
            out.push(Raw::I32(f.h));
        }
        (Wit::Variant(cs), Val::Variant(i, x)) => {
            let c = case_of(cs, *i)?;
            out.push(Raw::I32(i.cast_signed()));
            let at = out.len();
            to_flat(g, c, x, out)?;
            for (j, t) in joined(cs).into_iter().enumerate() {
                match out.get_mut(at + j) {
                    Some(r) => *r = to_joined(*r, t),
                    None => out.push(t.zero()),
                }
            }
        }
        _ => return Err(mismatch(w, v)),
    }
    Ok(())
}

fn next<'a>(it: &mut impl Iterator<Item = &'a Raw>) -> Result<Raw, Error> {
    it.next()
        .copied()
        .ok_or_else(|| Error::ty("too few flat values"))
}

fn i32_of(r: Raw) -> Result<u32, Error> {
    u32_of(Some(&r))
}

pub fn from_flat<'a>(
    g: &mut dyn Memory,
    w: &Wit,
    func: Option<&Arc<str>>,
    it: &mut impl Iterator<Item = &'a Raw>,
) -> Result<Val, Error> {
    Ok(match w {
        Wit::S32 => Val::S32(i32_of(next(it)?)?.cast_signed()),
        Wit::U32 => Val::U32(i32_of(next(it)?)?),
        Wit::F32 => match next(it)? {
            Raw::F32(x) => Val::F32(f32::from_bits(x)),
            r => return Err(Error::ty(format!("want f32, got {r:?}"))),
        },
        Wit::S64 => match next(it)? {
            Raw::I64(x) => Val::S64(x),
            r => return Err(Error::ty(format!("want i64, got {r:?}"))),
        },
        Wit::F64 => match next(it)? {
            Raw::F64(x) => Val::F64(f64::from_bits(x)),
            r => return Err(Error::ty(format!("want f64, got {r:?}"))),
        },
        Wit::Bool => Val::Bool(i32_of(next(it)?)? != 0),
        Wit::Enum(_, cs) => case(cs, i32_of(next(it)?)?)?,
        Wit::String => {
            let (p, n) = (i32_of(next(it)?)?, i32_of(next(it)?)?);
            string(g, p, n)?
        }
        Wit::List(el) => {
            let (p, n) = (i32_of(next(it)?)?, i32_of(next(it)?)?);
            list(g, el, p, n)?
        }
        Wit::Record(fs) => {
            let mut out = Vec::new();
            for (name, f) in fs {
                out.push((name.clone(), from_flat(g, f, None, it)?));
            }
            Val::Record(out)
        }
        Wit::Option(x) => {
            if present(i32_of(next(it)?)?)? {
                Val::Option(Some(Box::new(from_flat(g, x, None, it)?)))
            } else {
                for _ in 0..flat_len(x) {
                    next(it)?;
                }
                Val::Option(None)
            }
        }
        Wit::Handle(_) => Val::Handle(i32_of(next(it)?)?),
        Wit::Func => {
            let export = func
                .cloned()
                .ok_or_else(|| Error::ty("a function value with no export to run it"))?;
            Val::Func(FuncRef {
                prog: g
                    .program()
                    .ok_or_else(|| Error::ty("a function value needs a program to run it"))?,
                export,
                h: i32_of(next(it)?)?.cast_signed(),
            })
        }
        Wit::Variant(cs) => {
            let i = i32_of(next(it)?)?;
            let c = case_of(cs, i)?;
            let width = cs.iter().map(flat_len).max().unwrap_or(0);
            let mut got = [Raw::I32(0); MAX_FLAT_PARAMS];
            let Some(got) = got.get_mut(..width) else {
                return Err(Error::ty("a variant too wide to pass flat"));
            };
            for r in got.iter_mut() {
                *r = next(it)?;
            }
            let mut n = 0;
            flat_each(c, &mut |t| {
                if let Some(r) = got.get_mut(n) {
                    *r = from_joined(*r, t);
                }
                n += 1;
            });
            let v = from_flat(g, c, None, &mut got[..n.min(width)].iter())?;
            Val::Variant(i, Box::new(v))
        }
    })
}

pub fn spills(params: &[Wit]) -> bool {
    params.iter().map(flat_len).sum::<usize>() > MAX_FLAT_PARAMS
}

pub fn lift_params(
    g: &mut dyn Memory,
    params: &[Wit],
    spilled: bool,
    funcs: &[Option<Arc<str>>],
    args: &[Raw],
) -> Result<Vec<Val>, Error> {
    if spilled {
        let p = u32_of(args.first())?;
        let (_, offs) = layout(params.iter());
        return params
            .iter()
            .zip(offs)
            .map(|(w, o)| load(g, w, add(p, o)?))
            .collect();
    }
    let mut it = args.iter();
    params
        .iter()
        .enumerate()
        .map(|(i, w)| from_flat(g, w, funcs.get(i).and_then(Option::as_ref), &mut it))
        .collect()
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
    if spills(params) {
        let ((size, align), offs) = layout(params.iter());
        let p = realloc(g, align, size)?;
        for ((w, v), o) in params.iter().zip(vals).zip(offs) {
            store(g, w, v, add(p, o)?)?;
        }
        out.push(Raw::I32(p.cast_signed()));
        return Ok(());
    }
    for (w, v) in params.iter().zip(vals) {
        to_flat(g, w, v, out)?;
    }
    Ok(())
}

pub fn give_result(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    v: Option<&Val>,
    args: &[Raw],
    results: &mut [Raw],
) -> Result<(), Error> {
    let (w, v) = match (w, v) {
        (None, None) => return Ok(()),
        (Some(w), Some(v)) => (w, v),
        (w, v) => return Err(Error::ty(format!("result {v:?} does not fit {w:?}"))),
    };
    if flat_len(w) > 1 {
        let p = u32_of(args.last())?;
        return store(g, w, v, p);
    }
    let mut out = Vec::with_capacity(1);
    to_flat(g, w, v, &mut out)?;
    for (r, x) in results.iter_mut().zip(out) {
        *r = x;
    }
    Ok(())
}

pub fn take_result(
    g: &mut dyn Memory,
    w: Option<&Wit>,
    results: &[Raw],
) -> Result<Option<Val>, Error> {
    let Some(w) = w else {
        return Ok(None);
    };
    if flat_len(w) > 1 {
        let p = u32_of(results.first())?;
        return load(g, w, p).map(Some);
    }
    from_flat(g, w, None, &mut results.iter()).map(Some)
}
