use tsw::Wit;
use tsw_host::abi::{self, Memory, Raw, RawTy};
use wasmtime::{AsContextMut, Caller, Extern, Instance, Store, Val as W, ValType};

pub use tsw_host::Val;
pub use tsw_host::abi::{MAX_FLAT_PARAMS, size_align};

type Res<T> = wasmtime::Result<T>;

fn bad(m: impl Into<String>) -> wasmtime::Error {
    wasmtime::Error::msg(m.into())
}

fn lifted<T>(r: Result<T, tsw_host::Error>) -> Res<T> {
    r.map_err(|e| bad(e.to_string()))
}

fn host_err(e: &wasmtime::Error) -> tsw_host::Error {
    tsw_host::Error::host(e.to_string())
}

pub trait Read {
    fn field(&self, name: &str) -> Option<&Val>;
    fn s64(&self) -> i64;
    fn text(&self) -> &str;
}

impl Read for Val {
    fn field(&self, name: &str) -> Option<&Val> {
        match self {
            Val::Record(fs) => fs.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    fn s64(&self) -> i64 {
        match self {
            Val::S64(x) => *x,
            _ => 0,
        }
    }

    fn text(&self) -> &str {
        match self {
            Val::String(s) | Val::Enum(s) => s,
            _ => "",
        }
    }
}

pub trait Guest {
    fn read(&mut self, at: u32, n: u32) -> Res<Vec<u8>>;
    fn write(&mut self, at: u32, bytes: &[u8]) -> Res<()>;
    fn realloc(&mut self, align: u32, size: u32) -> Res<u32>;
}

fn span(at: u32, n: u32) -> std::ops::Range<usize> {
    at as usize..at as usize + n as usize
}

impl<M: Memory> Guest for M {
    fn read(&mut self, at: u32, n: u32) -> Res<Vec<u8>> {
        self.memory()
            .get(span(at, n))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| bad("read past the end of memory"))
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Res<()> {
        let n = u32::try_from(bytes.len())?;
        self.memory()
            .get_mut(span(at, n))
            .ok_or_else(|| bad("write past the end of memory"))?
            .copy_from_slice(bytes);
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Res<u32> {
        let p = lifted(Memory::realloc(
            self,
            align.cast_signed(),
            size.cast_signed(),
        ))?;
        Ok(p.cast_unsigned())
    }
}

fn call_realloc(
    mut cx: impl AsContextMut,
    f: Option<Extern>,
    align: i32,
    size: i32,
) -> Result<i32, tsw_host::Error> {
    let f = f
        .and_then(Extern::into_func)
        .ok_or_else(|| tsw_host::Error::host("no cabi_realloc"))?;
    let f = f
        .typed::<(i32, i32, i32, i32), i32>(&cx)
        .map_err(|e| host_err(&e))?;
    f.call(&mut cx, (0, 0, align, size))
        .map_err(|e| host_err(&e))
}

pub struct InCaller<'a, 'b, T: 'static>(pub &'a mut Caller<'b, T>);

impl<T> Memory for InCaller<'_, '_, T> {
    fn memory(&mut self) -> &mut [u8] {
        match self.0.get_export("memory").and_then(Extern::into_memory) {
            Some(m) => m.data_mut(&mut *self.0),
            None => &mut [],
        }
    }

    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, tsw_host::Error> {
        let f = self.0.get_export("cabi_realloc");
        call_realloc(&mut *self.0, f, align, size)
    }
}

pub struct InStore<'a, T: 'static> {
    pub store: &'a mut Store<T>,
    pub inst: Instance,
}

impl<T> Memory for InStore<'_, T> {
    fn memory(&mut self) -> &mut [u8] {
        match self
            .inst
            .get_export(&mut *self.store, "memory")
            .and_then(Extern::into_memory)
        {
            Some(m) => m.data_mut(&mut *self.store),
            None => &mut [],
        }
    }

    fn realloc(&mut self, align: i32, size: i32) -> Result<i32, tsw_host::Error> {
        let f = self.inst.get_export(&mut *self.store, "cabi_realloc");
        call_realloc(&mut *self.store, f, align, size)
    }
}

fn raw(w: &W) -> Res<Raw> {
    Ok(match w {
        W::I32(x) => Raw::I32(*x),
        W::I64(x) => Raw::I64(*x),
        W::F32(b) => Raw::F32(*b),
        W::F64(b) => Raw::F64(*b),
        w => return Err(bad(format!("{w:?} is not a flat value"))),
    })
}

fn raws<'a>(ws: impl IntoIterator<Item = &'a W>) -> Res<Vec<Raw>> {
    ws.into_iter().map(raw).collect()
}

fn wasm(r: Raw) -> W {
    match r {
        Raw::I32(x) => W::I32(x),
        Raw::I64(x) => W::I64(x),
        Raw::F32(b) => W::F32(b),
        Raw::F64(b) => W::F64(b),
    }
}

fn val_type(t: RawTy) -> ValType {
    match t {
        RawTy::I32 => ValType::I32,
        RawTy::I64 => ValType::I64,
        RawTy::F32 => ValType::F32,
        RawTy::F64 => ValType::F64,
    }
}

pub fn flat(w: &Wit) -> Vec<ValType> {
    let mut out = vec![];
    abi::flat(w, &mut out);
    out.into_iter().map(val_type).collect()
}

pub fn load(g: &mut impl Memory, w: &Wit, at: u32) -> Res<Val> {
    lifted(abi::load(g, w, at))
}

pub fn store(g: &mut impl Memory, w: &Wit, v: &Val, at: u32) -> Res<()> {
    lifted(abi::store(g, w, v, at))
}

pub fn to_flat(g: &mut impl Memory, w: &Wit, v: &Val, out: &mut Vec<W>) -> Res<()> {
    let mut rs = vec![];
    lifted(abi::to_flat(g, w, v, &mut rs))?;
    out.extend(rs.into_iter().map(wasm));
    Ok(())
}

pub fn from_flat<'a>(
    g: &mut impl Memory,
    w: &Wit,
    it: impl IntoIterator<Item = &'a W>,
) -> Res<Val> {
    let rs = raws(it)?;
    lifted(abi::from_flat(g, w, None, &mut rs.iter()))
}

fn func_as_handle(w: &Wit) -> Wit {
    match w {
        Wit::Func => Wit::Handle("func".into()),
        w => w.clone(),
    }
}

pub fn lift_args(g: &mut impl Memory, params: &[Wit], args: &[W]) -> Res<Vec<Val>> {
    let params: Vec<Wit> = params.iter().map(func_as_handle).collect();
    let rs = raws(args)?;
    lifted(abi::lift_params(g, &params, abi::spills(&params), &[], &rs))
}

pub fn lower_args(g: &mut impl Memory, params: &[Wit], vals: &[Val]) -> Res<Vec<W>> {
    let mut rs = vec![];
    lifted(abi::lower_params(g, params, vals, &mut rs))?;
    Ok(rs.into_iter().map(wasm).collect())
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
    g: &mut impl Memory,
    w: Option<&Wit>,
    v: &Val,
    args: &[W],
    results: &mut [W],
) -> Res<()> {
    let rs = raws(args)?;
    let mut out = vec![Raw::I32(0); results.len()];
    lifted(abi::give_result(g, w, w.map(|_| v), &rs, &mut out))?;
    for (r, x) in results.iter_mut().zip(out) {
        *r = wasm(x);
    }
    Ok(())
}

pub fn take_result(g: &mut impl Memory, w: Option<&Wit>, results: &[W]) -> Res<Option<Val>> {
    let rs = raws(results)?;
    lifted(abi::take_result(g, w, &rs))
}
