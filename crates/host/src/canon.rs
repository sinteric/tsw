use std::fmt;

use tsw::Wit;

pub const MAX_FLAT_PARAMS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    S64(i64),
    F64(f64),
    Bool(bool),
    Str(String),
    List(Vec<Val>),
    Record(Vec<(String, Val)>),
    Opt(Option<Box<Val>>),
    Handle(i32),
}

impl Val {
    pub fn field(&self, name: &str) -> Option<&Val> {
        match self {
            Val::Record(fs) => fs.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn s64(&self) -> Option<i64> {
        match self {
            Val::S64(x) => Some(*x),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flat {
    I32(i32),
    I64(i64),
    F64(f64),
}

impl Flat {
    pub fn i32(self) -> Option<i32> {
        match self {
            Flat::I32(x) => Some(x),
            _ => None,
        }
    }

    pub fn i64(self) -> Option<i64> {
        match self {
            Flat::I64(x) => Some(x),
            _ => None,
        }
    }

    pub fn f64(self) -> Option<f64> {
        match self {
            Flat::F64(x) => Some(x),
            _ => None,
        }
    }

    pub fn zero(t: FlatType) -> Flat {
        match t {
            FlatType::I32 => Flat::I32(0),
            FlatType::I64 => Flat::I64(0),
            FlatType::F64 => Flat::F64(0.0),
        }
    }

    pub fn ty(self) -> FlatType {
        match self {
            Flat::I32(_) => FlatType::I32,
            Flat::I64(_) => FlatType::I64,
            Flat::F64(_) => FlatType::F64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatType {
    I32,
    I64,
    F64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbiError(pub String);

impl fmt::Display for AbiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AbiError {}

fn bad(m: impl Into<String>) -> AbiError {
    AbiError(m.into())
}

pub trait Guest {
    type Error: From<AbiError>;

    fn read(&mut self, at: u32, n: u32) -> Result<Vec<u8>, Self::Error>;
    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), Self::Error>;
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, Self::Error>;
}

fn align_to(n: u32, a: u32) -> u32 {
    n.div_ceil(a) * a
}

pub fn flat(w: &Wit) -> Vec<FlatType> {
    match w {
        Wit::S64 => vec![FlatType::I64],
        Wit::F64 => vec![FlatType::F64],
        Wit::String | Wit::List(_) => vec![FlatType::I32, FlatType::I32],
        Wit::Record(fs) => fs.iter().flat_map(|(_, f)| flat(f)).collect(),
        Wit::Option(x) => {
            let mut v = vec![FlatType::I32];
            v.extend(flat(x));
            v
        }
        Wit::Bool | Wit::Handle(_) | Wit::Func | Wit::Enum(..) => vec![FlatType::I32],
    }
}

pub fn size_align(w: &Wit) -> (u32, u32) {
    match w {
        Wit::S64 | Wit::F64 => (8, 8),
        Wit::Bool => (1, 1),
        Wit::Enum(_, cs) if cs.len() <= 256 => (1, 1),
        Wit::Enum(..) => (2, 2),
        Wit::String | Wit::List(_) => (8, 4),
        Wit::Record(fs) => {
            let (mut s, mut a) = (0, 1);
            for (_, f) in fs {
                let (fs, fa) = size_align(f);
                s = align_to(s, fa) + fs;
                a = a.max(fa);
            }
            (align_to(s, a), a)
        }
        Wit::Option(x) => {
            let (s, a) = size_align(x);
            (align_to(align_to(1, a) + s, a), a)
        }
        Wit::Handle(_) | Wit::Func => (4, 4),
    }
}

fn offsets<'w>(ws: impl Iterator<Item = &'w Wit>) -> (u32, u32, Vec<u32>) {
    let (mut s, mut a, mut out) = (0, 1, vec![]);
    for w in ws {
        let (fs, fa) = size_align(w);
        s = align_to(s, fa);
        out.push(s);
        s += fs;
        a = a.max(fa);
    }
    (align_to(s, a), a, out)
}

fn word<G: Guest>(g: &mut G, at: u32) -> Result<u32, G::Error> {
    let b = g.read(at, 4)?;
    let b: [u8; 4] = b.try_into().map_err(|_| bad("short read"))?;
    Ok(u32::from_le_bytes(b))
}

fn pair<G: Guest>(g: &mut G, at: u32) -> Result<(u32, u32), G::Error> {
    Ok((word(g, at)?, word(g, at + 4)?))
}

fn byte<G: Guest>(g: &mut G, at: u32) -> Result<u8, G::Error> {
    let b = g.read(at, 1)?;
    Ok(*b.first().ok_or_else(|| bad("short read"))?)
}

pub fn load<G: Guest>(g: &mut G, w: &Wit, at: u32) -> Result<Val, G::Error> {
    Ok(match w {
        Wit::S64 => {
            let b = g.read(at, 8)?;
            Val::S64(i64::from_le_bytes(
                b.try_into().map_err(|_| bad("short read"))?,
            ))
        }
        Wit::F64 => {
            let b = g.read(at, 8)?;
            Val::F64(f64::from_le_bytes(
                b.try_into().map_err(|_| bad("short read"))?,
            ))
        }
        Wit::Bool => Val::Bool(byte(g, at)? != 0),
        Wit::Enum(_, cs) => {
            let b = g.read(at, size_align(w).0)?;
            let i = b.iter().rev().fold(0usize, |a, x| a << 8 | usize::from(*x));
            case(cs, i)?
        }
        Wit::String => {
            let (p, n) = pair(g, at)?;
            string(g, p, n)?
        }
        Wit::List(el) => {
            let (p, n) = pair(g, at)?;
            list(g, el, p, n)?
        }
        Wit::Record(fs) => {
            let (_, _, offs) = offsets(fs.iter().map(|(_, f)| f));
            let mut out = vec![];
            for ((name, f), o) in fs.iter().zip(offs) {
                out.push((name.clone(), load(g, f, at + o)?));
            }
            Val::Record(out)
        }
        Wit::Option(x) => match byte(g, at)? {
            0 => Val::Opt(None),
            1 => {
                let po = align_to(1, size_align(x).1);
                Val::Opt(Some(Box::new(load(g, x, at + po)?)))
            }
            d => return Err(bad(format!("option discriminant {d}")).into()),
        },
        Wit::Handle(_) | Wit::Func => Val::Handle(word(g, at)?.cast_signed()),
    })
}

fn string<G: Guest>(g: &mut G, p: u32, n: u32) -> Result<Val, G::Error> {
    let b = g.read(p, n)?;
    Ok(Val::Str(
        String::from_utf8(b).map_err(|e| bad(format!("string is not UTF-8: {e}")))?,
    ))
}

fn list<G: Guest>(g: &mut G, el: &Wit, p: u32, n: u32) -> Result<Val, G::Error> {
    let size = size_align(el).0;
    let mut out = vec![];
    for i in 0..n {
        out.push(load(g, el, p + i * size)?);
    }
    Ok(Val::List(out))
}

pub fn store<G: Guest>(g: &mut G, w: &Wit, v: &Val, at: u32) -> Result<(), G::Error> {
    match (w, v) {
        (Wit::S64, Val::S64(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::F64, Val::F64(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::Bool, Val::Bool(b)) => g.write(at, &[u8::from(*b)]),
        (Wit::Enum(_, cs), Val::Str(x)) => {
            let i = case_index(cs, x)?;
            let n = size_align(w).0 as usize;
            g.write(at, &i.to_le_bytes()[..n])
        }
        (Wit::String, Val::Str(s)) => {
            let (p, n) = put_str(g, s)?;
            g.write(at, &p.to_le_bytes())?;
            g.write(at + 4, &n.to_le_bytes())
        }
        (Wit::List(el), Val::List(xs)) => {
            let (p, n) = put_list(g, el, xs)?;
            g.write(at, &p.to_le_bytes())?;
            g.write(at + 4, &n.to_le_bytes())
        }
        (Wit::Record(fs), Val::Record(vs)) => {
            if fs.len() != vs.len() {
                return Err(bad(format!("{} fields where {} go", vs.len(), fs.len())).into());
            }
            let (_, _, offs) = offsets(fs.iter().map(|(_, f)| f));
            for (((name, f), o), (vn, x)) in fs.iter().zip(offs).zip(vs) {
                if name != vn {
                    return Err(bad(format!("field {vn} where {name} goes")).into());
                }
                store(g, f, x, at + o)?;
            }
            Ok(())
        }
        (Wit::Option(x), Val::Opt(o)) => {
            g.write(at, &[u8::from(o.is_some())])?;
            match o {
                Some(v) => store(g, x, v, at + align_to(1, size_align(x).1)),
                None => Ok(()),
            }
        }
        (Wit::Handle(_) | Wit::Func, Val::Handle(h)) => g.write(at, &h.to_le_bytes()),
        (w, v) => Err(bad(format!("{v:?} is not a {w:?}")).into()),
    }
}

fn length(n: usize) -> Result<u32, AbiError> {
    u32::try_from(n).map_err(|_| bad(format!("{n} is too long to cross")))
}

fn put_str<G: Guest>(g: &mut G, s: &str) -> Result<(u32, u32), G::Error> {
    let n = length(s.len())?;
    let p = g.realloc(1, n)?;
    g.write(p, s.as_bytes())?;
    Ok((p, n))
}

fn put_list<G: Guest>(g: &mut G, el: &Wit, xs: &[Val]) -> Result<(u32, u32), G::Error> {
    let (size, align) = size_align(el);
    let n = length(xs.len())?;
    let bytes = n
        .checked_mul(size)
        .ok_or_else(|| bad(format!("a list of {n} is too long to cross")))?;
    let p = g.realloc(align, bytes)?;
    for (i, x) in (0..n).zip(xs) {
        store(g, el, x, p + i * size)?;
    }
    Ok((p, n))
}

pub fn fit(w: &Wit, v: Val) -> Result<Val, AbiError> {
    Ok(match (w, v) {
        (Wit::Record(fs), Val::Record(mut vs)) => {
            let mut out = vec![];
            for (name, f) in fs {
                let at = vs
                    .iter()
                    .position(|(n, _)| n == name)
                    .ok_or_else(|| bad(format!("no field {name}")))?;
                let (n, x) = vs.swap_remove(at);
                out.push((n, fit(f, x)?));
            }
            Val::Record(out)
        }
        (Wit::List(el), Val::List(xs)) => Val::List(
            xs.into_iter()
                .map(|x| fit(el, x))
                .collect::<Result<_, _>>()?,
        ),
        (Wit::Option(x), Val::Opt(Some(v))) => Val::Opt(Some(Box::new(fit(x, *v)?))),
        (_, v) => v,
    })
}

fn addr(p: u32) -> Flat {
    Flat::I32(p.cast_signed())
}

pub fn to_flat<G: Guest>(g: &mut G, w: &Wit, v: &Val, out: &mut Vec<Flat>) -> Result<(), G::Error> {
    match (w, v) {
        (Wit::S64, Val::S64(x)) => out.push(Flat::I64(*x)),
        (Wit::F64, Val::F64(x)) => out.push(Flat::F64(*x)),
        (Wit::Bool, Val::Bool(b)) => out.push(Flat::I32(i32::from(*b))),
        (Wit::Enum(_, cs), Val::Str(x)) => out.push(addr(case_index(cs, x)?)),
        (Wit::String, Val::Str(s)) => {
            let (p, n) = put_str(g, s)?;
            out.extend([addr(p), addr(n)]);
        }
        (Wit::List(el), Val::List(xs)) => {
            let (p, n) = put_list(g, el, xs)?;
            out.extend([addr(p), addr(n)]);
        }
        (Wit::Record(fs), Val::Record(vs)) => {
            for ((_, f), (_, x)) in fs.iter().zip(vs) {
                to_flat(g, f, x, out)?;
            }
        }
        (Wit::Option(x), Val::Opt(o)) => {
            out.push(Flat::I32(i32::from(o.is_some())));
            match o {
                Some(v) => to_flat(g, x, v, out)?,
                None => out.extend(flat(x).into_iter().map(Flat::zero)),
            }
        }
        (Wit::Handle(_) | Wit::Func, Val::Handle(h)) => out.push(Flat::I32(*h)),
        (w, v) => return Err(bad(format!("{v:?} is not a {w:?}")).into()),
    }
    Ok(())
}

fn next<'a>(it: &mut impl Iterator<Item = &'a Flat>) -> Result<Flat, AbiError> {
    it.next().copied().ok_or_else(|| bad("too few flat values"))
}

fn i32_of(v: Flat) -> Result<u32, AbiError> {
    v.i32()
        .map(i32::cast_unsigned)
        .ok_or_else(|| bad("want i32"))
}

pub fn from_flat<'a, G: Guest>(
    g: &mut G,
    w: &Wit,
    it: &mut impl Iterator<Item = &'a Flat>,
) -> Result<Val, G::Error> {
    Ok(match w {
        Wit::S64 => Val::S64(next(it)?.i64().ok_or_else(|| bad("want i64"))?),
        Wit::F64 => Val::F64(next(it)?.f64().ok_or_else(|| bad("want f64"))?),
        Wit::Bool => Val::Bool(i32_of(next(it)?)? != 0),
        Wit::Enum(_, cs) => case(cs, i32_of(next(it)?)? as usize)?,
        Wit::String => {
            let p = i32_of(next(it)?)?;
            let n = i32_of(next(it)?)?;
            string(g, p, n)?
        }
        Wit::List(el) => {
            let p = i32_of(next(it)?)?;
            let n = i32_of(next(it)?)?;
            list(g, el, p, n)?
        }
        Wit::Record(fs) => {
            let mut out = vec![];
            for (name, f) in fs {
                out.push((name.clone(), from_flat(g, f, it)?));
            }
            Val::Record(out)
        }
        Wit::Option(x) => match i32_of(next(it)?)? {
            0 => {
                for _ in flat(x) {
                    next(it)?;
                }
                Val::Opt(None)
            }
            1 => Val::Opt(Some(Box::new(from_flat(g, x, it)?))),
            d => return Err(bad(format!("option discriminant {d}")).into()),
        },
        Wit::Handle(_) | Wit::Func => Val::Handle(i32_of(next(it)?)?.cast_signed()),
    })
}

fn flat_len(ws: &[Wit]) -> usize {
    ws.iter().map(|w| flat(w).len()).sum()
}

pub fn lift_args<G: Guest>(g: &mut G, params: &[Wit], args: &[Flat]) -> Result<Vec<Val>, G::Error> {
    if flat_len(params) > MAX_FLAT_PARAMS {
        let p = i32_of(*args.first().ok_or_else(|| bad("no tuple pointer"))?)?;
        let (_, _, offs) = offsets(params.iter());
        return params
            .iter()
            .zip(offs)
            .map(|(w, o)| load(g, w, p + o))
            .collect();
    }
    let mut it = args.iter();
    params.iter().map(|w| from_flat(g, w, &mut it)).collect()
}

pub fn lower_args<G: Guest>(
    g: &mut G,
    params: &[Wit],
    vals: &[Val],
) -> Result<Vec<Flat>, G::Error> {
    if flat_len(params) > MAX_FLAT_PARAMS {
        let (size, align, offs) = offsets(params.iter());
        let p = g.realloc(align, size)?;
        for ((w, v), o) in params.iter().zip(vals).zip(offs) {
            store(g, w, v, p + o)?;
        }
        return Ok(vec![addr(p)]);
    }
    let mut out = vec![];
    for (w, v) in params.iter().zip(vals) {
        to_flat(g, w, v, &mut out)?;
    }
    Ok(out)
}

pub fn import_types(params: &[Wit], result: Option<&Wit>) -> (Vec<FlatType>, Vec<FlatType>) {
    let mut p: Vec<FlatType> = params.iter().flat_map(flat).collect();
    if p.len() > MAX_FLAT_PARAMS {
        p = vec![FlatType::I32];
    }
    let r = result.map_or_default(flat);
    if r.len() > 1 {
        p.push(FlatType::I32);
        return (p, vec![]);
    }
    (p, r)
}

pub fn give_result<G: Guest>(
    g: &mut G,
    w: Option<&Wit>,
    v: &Val,
    args: &[Flat],
    results: &mut [Flat],
) -> Result<(), G::Error> {
    let Some(w) = w else {
        return Ok(());
    };
    if flat(w).len() > 1 {
        let p = i32_of(*args.last().ok_or_else(|| bad("no return pointer"))?)?;
        return store(g, w, v, p);
    }
    let mut out = vec![];
    to_flat(g, w, v, &mut out)?;
    for (r, x) in results.iter_mut().zip(out) {
        *r = x;
    }
    Ok(())
}

pub fn take_result<G: Guest>(
    g: &mut G,
    w: Option<&Wit>,
    results: &[Flat],
) -> Result<Option<Val>, G::Error> {
    let Some(w) = w else {
        return Ok(None);
    };
    if flat(w).len() > 1 {
        let p = i32_of(*results.first().ok_or_else(|| bad("no result pointer"))?)?;
        return load(g, w, p).map(Some);
    }
    from_flat(g, w, &mut results.iter()).map(Some)
}

fn case(cs: &[String], i: usize) -> Result<Val, AbiError> {
    cs.get(i)
        .map(|c| Val::Str(c.clone()))
        .ok_or_else(|| bad(format!("enum case {i} of {}", cs.len())))
}

fn case_index(cs: &[String], x: &str) -> Result<u32, AbiError> {
    cs.iter()
        .position(|c| c == x)
        .and_then(|i| u32::try_from(i).ok())
        .ok_or_else(|| bad(format!("{x:?} is not one of {cs:?}")))
}
