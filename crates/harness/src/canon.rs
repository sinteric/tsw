use tsw::Wit;
use wasmtime::{AsContextMut, Caller, Extern, Instance, Store, Val as W, ValType};

pub const MAX_FLAT_PARAMS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    S64(i64),
    F64(f64),
    S32(i32),
    U32(u32),
    F32(f32),
    Bool(bool),
    Str(String),
    List(Vec<Val>),
    Record(Vec<(String, Val)>),
    Opt(Option<Box<Val>>),
    Handle(i32),
    Variant(u32, Box<Val>),
}

impl Val {
    pub fn field(&self, name: &str) -> Option<&Val> {
        match self {
            Val::Record(fs) => fs.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn s64(&self) -> i64 {
        match self {
            Val::S64(x) => *x,
            _ => 0,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Val::Str(s) => s,
            _ => "",
        }
    }
}

type Res<T> = wasmtime::Result<T>;

fn bad(m: impl Into<String>) -> wasmtime::Error {
    wasmtime::Error::msg(m.into())
}

pub trait Guest {
    fn read(&mut self, at: u32, n: u32) -> Res<Vec<u8>>;
    fn write(&mut self, at: u32, bytes: &[u8]) -> Res<()>;
    fn realloc(&mut self, align: u32, size: u32) -> Res<u32>;
}

fn parts(mem: Option<Extern>, realloc: Option<Extern>) -> Res<(wasmtime::Memory, wasmtime::Func)> {
    let m = mem
        .and_then(Extern::into_memory)
        .ok_or_else(|| bad("no memory"))?;
    let r = realloc
        .and_then(Extern::into_func)
        .ok_or_else(|| bad("no cabi_realloc"))?;
    Ok((m, r))
}

fn read_in(mut cx: impl AsContextMut, m: wasmtime::Memory, at: u32, n: u32) -> Res<Vec<u8>> {
    let mut buf = vec![0; n as usize];
    m.read(&mut cx, at as usize, &mut buf)?;
    Ok(buf)
}

fn realloc_in(mut cx: impl AsContextMut, r: wasmtime::Func, align: u32, size: u32) -> Res<u32> {
    let f = r.typed::<(i32, i32, i32, i32), i32>(&cx)?;
    let p = f.call(&mut cx, (0, 0, align as i32, size as i32))?;
    Ok(p as u32)
}

impl<T> Guest for Caller<'_, T> {
    fn read(&mut self, at: u32, n: u32) -> Res<Vec<u8>> {
        let (m, _) = parts(self.get_export("memory"), self.get_export("cabi_realloc"))?;
        read_in(self, m, at, n)
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Res<()> {
        let (m, _) = parts(self.get_export("memory"), self.get_export("cabi_realloc"))?;
        m.write(self, at as usize, bytes)?;
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Res<u32> {
        let (_, r) = parts(self.get_export("memory"), self.get_export("cabi_realloc"))?;
        realloc_in(self, r, align, size)
    }
}

pub struct InStore<'a, T: 'static> {
    pub store: &'a mut Store<T>,
    pub inst: Instance,
}

impl<T> InStore<'_, T> {
    fn parts(&mut self) -> Res<(wasmtime::Memory, wasmtime::Func)> {
        let m = self.inst.get_export(&mut *self.store, "memory");
        let r = self.inst.get_export(&mut *self.store, "cabi_realloc");
        parts(m, r)
    }
}

impl<T> Guest for InStore<'_, T> {
    fn read(&mut self, at: u32, n: u32) -> Res<Vec<u8>> {
        let (m, _) = self.parts()?;
        read_in(&mut *self.store, m, at, n)
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Res<()> {
        let (m, _) = self.parts()?;
        m.write(&mut *self.store, at as usize, bytes)?;
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Res<u32> {
        let (_, r) = self.parts()?;
        realloc_in(&mut *self.store, r, align, size)
    }
}

fn align_to(n: u32, a: u32) -> u32 {
    n.div_ceil(a) * a
}

pub fn flat(w: &Wit) -> Vec<ValType> {
    match w {
        Wit::S64 => vec![ValType::I64],
        Wit::F64 => vec![ValType::F64],
        Wit::F32 => vec![ValType::F32],
        Wit::S32 | Wit::U32 => vec![ValType::I32],
        Wit::String | Wit::List(_) => vec![ValType::I32, ValType::I32],
        Wit::Record(fs) => fs.iter().flat_map(|(_, f)| flat(f)).collect(),
        Wit::Option(x) => {
            let mut v = vec![ValType::I32];
            v.extend(flat(x));
            v
        }
        Wit::Bool | Wit::Handle(_) | Wit::Func | Wit::Enum(..) => vec![ValType::I32],
        Wit::Variant(cs) => {
            let mut join: Vec<u8> = vec![];
            for c in cs {
                for (j, v) in flat(c).iter().enumerate() {
                    let k = match v {
                        ValType::I64 => 1,
                        ValType::F32 => 2,
                        ValType::F64 => 3,
                        _ => 0,
                    };
                    match join.get(j) {
                        None => join.push(k),
                        Some(w) if *w == k => {}
                        Some(w) => join[j] = if *w + k == 2 && *w != 1 { 0 } else { 1 },
                    }
                }
            }
            let mut out = vec![ValType::I32];
            out.extend(join.into_iter().map(|k| match k {
                1 => ValType::I64,
                2 => ValType::F32,
                3 => ValType::F64,
                _ => ValType::I32,
            }));
            out
        }
    }
}

fn tag_size(n: usize) -> u32 {
    match n {
        0..=256 => 1,
        257..=65536 => 2,
        _ => 4,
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
        Wit::Variant(cs) => {
            let tag = tag_size(cs.len());
            let (mut ps, mut pa) = (0, 1);
            for c in cs {
                let (s, a) = size_align(c);
                ps = ps.max(s);
                pa = pa.max(a);
            }
            let a = pa.max(tag);
            (align_to(align_to(tag, pa) + ps, a), a)
        }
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

fn word(g: &mut impl Guest, at: u32) -> Res<u32> {
    let b = g.read(at, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn pair(g: &mut impl Guest, at: u32) -> Res<(u32, u32)> {
    Ok((word(g, at)?, word(g, at + 4)?))
}

pub fn load(g: &mut impl Guest, w: &Wit, at: u32) -> Res<Val> {
    Ok(match w {
        Wit::S64 => {
            let b = g.read(at, 8)?;
            Val::S64(i64::from_le_bytes(b.try_into().map_err(|_| bad("short"))?))
        }
        Wit::F64 => {
            let b = g.read(at, 8)?;
            Val::F64(f64::from_le_bytes(b.try_into().map_err(|_| bad("short"))?))
        }
        Wit::S32 => Val::S32(word(g, at)? as i32),
        Wit::U32 => Val::U32(word(g, at)?),
        Wit::F32 => Val::F32(f32::from_bits(word(g, at)?)),
        Wit::Bool => Val::Bool(g.read(at, 1)?[0] != 0),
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
        Wit::Option(x) => match g.read(at, 1)?[0] {
            0 => Val::Opt(None),
            1 => {
                let po = align_to(1, size_align(x).1);
                Val::Opt(Some(Box::new(load(g, x, at + po)?)))
            }
            d => return Err(bad(format!("option discriminant {d}"))),
        },
        Wit::Handle(_) | Wit::Func => Val::Handle(word(g, at)? as i32),
        Wit::Variant(cs) => {
            let tag = tag_size(cs.len());
            let b = g.read(at, tag)?;
            let i = b.iter().rev().fold(0u32, |a, x| a << 8 | u32::from(*x));
            let c = arm(cs, i)?;
            Val::Variant(i, Box::new(load(g, c, at + payload_at(cs))?))
        }
    })
}

fn arm(cs: &[Wit], i: u32) -> Res<&Wit> {
    usize::try_from(i)
        .ok()
        .and_then(|i| cs.get(i))
        .ok_or_else(|| bad(format!("variant case {i} of {}", cs.len())))
}

fn payload_at(cs: &[Wit]) -> u32 {
    let a = cs.iter().map(|c| size_align(c).1).max().unwrap_or(1);
    align_to(tag_size(cs.len()), a)
}

fn widen(v: &W, to: &ValType) -> Res<W> {
    Ok(match (v, to) {
        (W::I32(x), ValType::I64) => W::I64(i64::from(*x as u32)),
        (W::F32(x), ValType::I32) => W::I32(*x as i32),
        (W::F32(x), ValType::I64) => W::I64(i64::from(*x)),
        (W::F64(x), ValType::I64) => W::I64(*x as i64),
        (W::I32(_), ValType::I32)
        | (W::I64(_), ValType::I64)
        | (W::F32(_), ValType::F32)
        | (W::F64(_), ValType::F64) => *v,
        _ => return Err(bad(format!("{v:?} does not widen to {to:?}"))),
    })
}

fn narrow(v: &W, to: &ValType) -> Res<W> {
    Ok(match (v, to) {
        (W::I64(x), ValType::I32) => W::I32(*x as i32),
        (W::I32(x), ValType::F32) => W::F32(*x as u32),
        (W::I64(x), ValType::F32) => W::F32(*x as u32),
        (W::I64(x), ValType::F64) => W::F64(*x as u64),
        (W::I32(_), ValType::I32)
        | (W::I64(_), ValType::I64)
        | (W::F32(_), ValType::F32)
        | (W::F64(_), ValType::F64) => *v,
        _ => return Err(bad(format!("{v:?} does not narrow to {to:?}"))),
    })
}

fn string(g: &mut impl Guest, p: u32, n: u32) -> Res<Val> {
    let b = g.read(p, n)?;
    Ok(Val::Str(
        String::from_utf8(b).map_err(|e| bad(format!("string is not UTF-8: {e}")))?,
    ))
}

fn list(g: &mut impl Guest, el: &Wit, p: u32, n: u32) -> Res<Val> {
    let size = size_align(el).0;
    let mut out = vec![];
    for i in 0..n {
        out.push(load(g, el, p + i * size)?);
    }
    Ok(Val::List(out))
}

pub fn store(g: &mut impl Guest, w: &Wit, v: &Val, at: u32) -> Res<()> {
    match (w, v) {
        (Wit::S64, Val::S64(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::F64, Val::F64(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::S32, Val::S32(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::U32, Val::U32(x)) => g.write(at, &x.to_le_bytes()),
        (Wit::F32, Val::F32(x)) => g.write(at, &x.to_le_bytes()),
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
                return Err(bad(format!("{} fields where {} go", vs.len(), fs.len())));
            }
            let (_, _, offs) = offsets(fs.iter().map(|(_, f)| f));
            for (((name, f), o), (vn, x)) in fs.iter().zip(offs).zip(vs) {
                if name != vn {
                    return Err(bad(format!("field {vn} where {name} goes")));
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
        (Wit::Variant(cs), Val::Variant(i, x)) => {
            let c = arm(cs, *i)?;
            let n = tag_size(cs.len()) as usize;
            g.write(at, &i.to_le_bytes()[..n])?;
            store(g, c, x, at + payload_at(cs))
        }
        (w, v) => Err(bad(format!("{v:?} is not a {w:?}"))),
    }
}

fn put_str(g: &mut impl Guest, s: &str) -> Res<(u32, u32)> {
    let n = u32::try_from(s.len())?;
    let p = g.realloc(1, n)?;
    g.write(p, s.as_bytes())?;
    Ok((p, n))
}

fn put_list(g: &mut impl Guest, el: &Wit, xs: &[Val]) -> Res<(u32, u32)> {
    let (size, align) = size_align(el);
    let n = u32::try_from(xs.len())?;
    let p = g.realloc(align, n * size)?;
    for (i, x) in (0..n).zip(xs) {
        store(g, el, x, p + i * size)?;
    }
    Ok((p, n))
}

pub fn fit(w: &Wit, v: Val) -> Res<Val> {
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
        (Wit::List(el), Val::List(xs)) => {
            Val::List(xs.into_iter().map(|x| fit(el, x)).collect::<Res<_>>()?)
        }
        (Wit::Option(x), Val::Opt(Some(v))) => Val::Opt(Some(Box::new(fit(x, *v)?))),
        (_, v) => v,
    })
}

pub fn to_flat(g: &mut impl Guest, w: &Wit, v: &Val, out: &mut Vec<W>) -> Res<()> {
    match (w, v) {
        (Wit::S64, Val::S64(x)) => out.push(W::I64(*x)),
        (Wit::F64, Val::F64(x)) => out.push(W::F64(x.to_bits())),
        (Wit::S32, Val::S32(x)) => out.push(W::I32(*x)),
        (Wit::U32, Val::U32(x)) => out.push(W::I32(*x as i32)),
        (Wit::F32, Val::F32(x)) => out.push(W::F32(x.to_bits())),
        (Wit::Bool, Val::Bool(b)) => out.push(W::I32(i32::from(*b))),
        (Wit::Enum(_, cs), Val::Str(x)) => out.push(W::I32(case_index(cs, x)? as i32)),
        (Wit::String, Val::Str(s)) => {
            let (p, n) = put_str(g, s)?;
            out.extend([W::I32(p as i32), W::I32(n as i32)]);
        }
        (Wit::List(el), Val::List(xs)) => {
            let (p, n) = put_list(g, el, xs)?;
            out.extend([W::I32(p as i32), W::I32(n as i32)]);
        }
        (Wit::Record(fs), Val::Record(vs)) => {
            for ((_, f), (_, x)) in fs.iter().zip(vs) {
                to_flat(g, f, x, out)?;
            }
        }
        (Wit::Option(x), Val::Opt(o)) => {
            out.push(W::I32(i32::from(o.is_some())));
            match o {
                Some(v) => to_flat(g, x, v, out)?,
                None => out.extend(flat(x).into_iter().map(zero)),
            }
        }
        (Wit::Handle(_) | Wit::Func, Val::Handle(h)) => out.push(W::I32(*h)),
        (Wit::Variant(cs), Val::Variant(i, x)) => {
            let c = arm(cs, *i)?;
            let joined = flat(w);
            let mut own = vec![];
            to_flat(g, c, x, &mut own)?;
            out.push(W::I32(*i as i32));
            for (j, t) in joined.into_iter().enumerate().skip(1) {
                out.push(match own.get(j - 1) {
                    Some(v) => widen(v, &t)?,
                    None => zero(t),
                });
            }
        }
        (w, v) => return Err(bad(format!("{v:?} is not a {w:?}"))),
    }
    Ok(())
}

fn zero(t: ValType) -> W {
    match t {
        ValType::I64 => W::I64(0),
        ValType::F64 => W::F64(0),
        ValType::F32 => W::F32(0),
        _ => W::I32(0),
    }
}

fn next<'a>(it: &mut impl Iterator<Item = &'a W>) -> Res<&'a W> {
    it.next().ok_or_else(|| bad("too few flat values"))
}

fn i32_of(v: &W) -> Res<u32> {
    v.i32().map(|x| x as u32).ok_or_else(|| bad("want i32"))
}

pub fn from_flat<'a>(
    g: &mut impl Guest,
    w: &Wit,
    it: &mut impl Iterator<Item = &'a W>,
) -> Res<Val> {
    Ok(match w {
        Wit::Variant(cs) => {
            let i = i32_of(next(it)?)?;
            let c = arm(cs, i)?;
            let mut slots = vec![];
            for _ in 1..flat(w).len() {
                slots.push(next(it)?);
            }
            let own = flat(c)
                .iter()
                .zip(slots)
                .map(|(t, v)| narrow(v, t))
                .collect::<Res<Vec<W>>>()?;
            Val::Variant(i, Box::new(from_flat(g, c, &mut own.iter())?))
        }
        Wit::S64 => Val::S64(next(it)?.i64().ok_or_else(|| bad("want i64"))?),
        Wit::F64 => Val::F64(next(it)?.f64().ok_or_else(|| bad("want f64"))?),
        Wit::S32 => Val::S32(i32_of(next(it)?)? as i32),
        Wit::U32 => Val::U32(i32_of(next(it)?)?),
        Wit::F32 => Val::F32(next(it)?.f32().ok_or_else(|| bad("want f32"))?),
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
            d => return Err(bad(format!("option discriminant {d}"))),
        },
        Wit::Handle(_) | Wit::Func => Val::Handle(i32_of(next(it)?)? as i32),
    })
}

pub fn lift_args(g: &mut impl Guest, params: &[Wit], args: &[W]) -> Res<Vec<Val>> {
    let n: usize = params.iter().map(|w| flat(w).len()).sum();
    if n > MAX_FLAT_PARAMS {
        let p = i32_of(args.first().ok_or_else(|| bad("no tuple pointer"))?)?;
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

pub fn lower_args(g: &mut impl Guest, params: &[Wit], vals: &[Val]) -> Res<Vec<W>> {
    let n: usize = params.iter().map(|w| flat(w).len()).sum();
    if n > MAX_FLAT_PARAMS {
        let (size, align, offs) = offsets(params.iter());
        let p = g.realloc(align, size)?;
        for ((w, v), o) in params.iter().zip(vals).zip(offs) {
            store(g, w, v, p + o)?;
        }
        return Ok(vec![W::I32(p as i32)]);
    }
    let mut out = vec![];
    for (w, v) in params.iter().zip(vals) {
        to_flat(g, w, v, &mut out)?;
    }
    Ok(out)
}

pub fn import_types(params: &[Wit], result: Option<&Wit>) -> (Vec<ValType>, Vec<ValType>) {
    let mut p: Vec<ValType> = params.iter().flat_map(flat).collect();
    if p.len() > MAX_FLAT_PARAMS {
        p = vec![ValType::I32];
    }
    let r = result.map_or_default(flat);
    if r.len() > 1 {
        p.push(ValType::I32);
        return (p, vec![]);
    }
    (p, r)
}

pub fn give_result(
    g: &mut impl Guest,
    w: Option<&Wit>,
    v: &Val,
    args: &[W],
    results: &mut [W],
) -> Res<()> {
    let Some(w) = w else {
        return Ok(());
    };
    if flat(w).len() > 1 {
        let p = i32_of(args.last().ok_or_else(|| bad("no return pointer"))?)?;
        return store(g, w, v, p);
    }
    let mut out = vec![];
    to_flat(g, w, v, &mut out)?;
    for (r, x) in results.iter_mut().zip(out) {
        *r = x;
    }
    Ok(())
}

pub fn take_result(g: &mut impl Guest, w: Option<&Wit>, results: &[W]) -> Res<Option<Val>> {
    let Some(w) = w else {
        return Ok(None);
    };
    if flat(w).len() > 1 {
        let p = i32_of(results.first().ok_or_else(|| bad("no result pointer"))?)?;
        return load(g, w, p).map(Some);
    }
    from_flat(g, w, &mut results.iter()).map(Some)
}

fn case(cs: &[String], i: usize) -> Res<Val> {
    cs.get(i)
        .map(|c| Val::Str(c.clone()))
        .ok_or_else(|| bad(format!("enum case {i} of {}", cs.len())))
}

fn case_index(cs: &[String], x: &str) -> Res<u32> {
    cs.iter()
        .position(|c| c == x)
        .map(|i| i as u32)
        .ok_or_else(|| bad(format!("{x:?} is not one of {cs:?}")))
}
