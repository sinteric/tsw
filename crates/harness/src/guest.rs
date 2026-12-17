use tsw_host::canon::{Flat, FlatType, Guest};
use wasmtime::{AsContextMut, Caller, Extern, Instance, Store, Val as W, ValType};

type Res<T> = wasmtime::Result<T>;

fn bad(m: impl Into<String>) -> wasmtime::Error {
    wasmtime::Error::msg(m.into())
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
    let p = f.call(&mut cx, (0, 0, align.cast_signed(), size.cast_signed()))?;
    Ok(p.cast_unsigned())
}

pub struct InCaller<'a, 'b, T: 'static>(pub &'a mut Caller<'b, T>);

impl<T> InCaller<'_, '_, T> {
    fn parts(&mut self) -> Res<(wasmtime::Memory, wasmtime::Func)> {
        let m = self.0.get_export("memory");
        let r = self.0.get_export("cabi_realloc");
        parts(m, r)
    }
}

impl<T> Guest for InCaller<'_, '_, T> {
    type Error = wasmtime::Error;

    fn read(&mut self, at: u32, n: u32) -> Result<Vec<u8>, wasmtime::Error> {
        let (m, _) = self.parts()?;
        read_in(&mut *self.0, m, at, n)
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), wasmtime::Error> {
        let (m, _) = self.parts()?;
        m.write(&mut *self.0, at as usize, bytes)?;
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, wasmtime::Error> {
        let (_, r) = self.parts()?;
        realloc_in(&mut *self.0, r, align, size)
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
    type Error = wasmtime::Error;

    fn read(&mut self, at: u32, n: u32) -> Result<Vec<u8>, wasmtime::Error> {
        let (m, _) = self.parts()?;
        read_in(&mut *self.store, m, at, n)
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), wasmtime::Error> {
        let (m, _) = self.parts()?;
        m.write(&mut *self.store, at as usize, bytes)?;
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, wasmtime::Error> {
        let (_, r) = self.parts()?;
        realloc_in(&mut *self.store, r, align, size)
    }
}

pub fn to_wasmtime(flat: &[Flat]) -> Vec<W> {
    flat.iter()
        .map(|f| match *f {
            Flat::I32(x) => W::I32(x),
            Flat::I64(x) => W::I64(x),
            Flat::F64(x) => W::F64(x.to_bits()),
        })
        .collect()
}

pub fn from_wasmtime(vals: &[W]) -> Res<Vec<Flat>> {
    vals.iter()
        .map(|v| match v {
            W::I32(x) => Ok(Flat::I32(*x)),
            W::I64(x) => Ok(Flat::I64(*x)),
            W::F64(b) => Ok(Flat::F64(f64::from_bits(*b))),
            v => Err(bad(format!("{v:?} has no flat type in tsw"))),
        })
        .collect()
}

pub fn val_type(t: FlatType) -> ValType {
    match t {
        FlatType::I32 => ValType::I32,
        FlatType::I64 => ValType::I64,
        FlatType::F64 => ValType::F64,
    }
}
