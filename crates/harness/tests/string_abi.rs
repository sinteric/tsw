use wasmtime::{Caller, Engine, Extern, Instance, Linker, Module, Store, TypedFunc};

const SRC: &str = "declare function probe(f: (s: string) => i64): i64;

export function size(): i64 {
  return probe((s) => s.length);
}

export function same(): i64 {
  return probe((s) => (s === \"가나 abc\" ? 1 : 0));
}
";

struct Host {
    bytes: Vec<u8>,
    shrink_from: Option<i32>,
    grow_to: Option<i32>,
}

fn memory(c: &mut Caller<'_, Host>) -> wasmtime::Result<wasmtime::Memory> {
    c.get_export("memory")
        .and_then(Extern::into_memory)
        .ok_or_else(|| wasmtime::Error::msg("no memory"))
}

fn realloc(c: &mut Caller<'_, Host>) -> wasmtime::Result<TypedFunc<(i32, i32, i32, i32), i32>> {
    c.get_export("cabi_realloc")
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg("no cabi_realloc"))?
        .typed(&*c)
}

fn probe(mut c: Caller<'_, Host>, h: i32) -> wasmtime::Result<i64> {
    let bytes = c.data().bytes.clone();
    let len = i32::try_from(bytes.len())?;
    let r = realloc(&mut c)?;
    let p = match (c.data().shrink_from, c.data().grow_to) {
        (Some(big), _) => {
            let p = r.call(&mut c, (0, 0, 1, big))?;
            let q = r.call(&mut c, (p, big, 1, len))?;
            assert_eq!(p, q, "a shrink keeps the place");
            q
        }
        (None, Some(small)) => {
            let p = r.call(&mut c, (0, 0, 1, small))?;
            let head = usize::try_from(small)?;
            memory(&mut c)?.write(&mut c, usize::try_from(p)?, &bytes[..head])?;
            let q = r.call(&mut c, (p, small, 1, len))?;
            memory(&mut c)?.write(&mut c, usize::try_from(q)? + head, &bytes[head..])?;
            q
        }
        (None, None) => r.call(&mut c, (0, 0, 1, len))?,
    };
    if c.data().grow_to.is_none() {
        memory(&mut c)?.write(&mut c, usize::try_from(p)?, &bytes)?;
    }
    let name = tsw::call_export_name(&tsw::FuncType::new(
        vec![tsw::Wit::String],
        Some(tsw::Wit::S64),
        false,
    ));
    let f = c
        .get_export(&name)
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg(format!("no {name}")))?
        .typed::<(i32, i32, i32), i64>(&c)?;
    f.call(&mut c, (h, p, len))
}

fn run_with(export: &str, host: Host) -> Result<i64, String> {
    let out = tsw::compile(SRC).map_err(|e| e.to_string())?;
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).map_err(|e| e.to_string())?;
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap("host", "probe", probe)
        .map_err(|e| e.to_string())?;
    linker
        .func_wrap("host", "__keep", |_: Caller<'_, Host>, _: i32| {})
        .map_err(|e| e.to_string())?;
    linker
        .define_unknown_imports_as_traps(&module)
        .map_err(|e| e.to_string())?;
    let mut store = Store::new(&engine, host);
    let inst: Instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| e.to_string())?;
    let f = inst
        .get_typed_func::<(), i64>(&mut store, export)
        .map_err(|e| e.to_string())?;
    f.call(&mut store, ()).map_err(|e| format!("{e:?}"))
}

fn plain(bytes: &[u8]) -> Host {
    Host {
        bytes: bytes.to_vec(),
        shrink_from: None,
        grow_to: None,
    }
}

#[test]
fn valid_text_arrives_whole() {
    assert_eq!(run_with("size", plain("가나 abc".as_bytes())), Ok(6));
    assert_eq!(run_with("same", plain("가나 abc".as_bytes())), Ok(1));
    assert_eq!(run_with("same", plain(b"abc")), Ok(0));
    assert_eq!(run_with("size", plain(b"")), Ok(0));
    assert_eq!(run_with("size", plain("😀".as_bytes())), Ok(2));
    assert_eq!(
        run_with(
            "size",
            plain("\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}".as_bytes())
        ),
        Ok(9)
    );
}

#[test]
fn bad_bytes_stop_the_program() {
    for bad in [
        &b"\xff"[..],
        b"a\x80",
        b"\xc0\x80",
        b"\xc1\xbf",
        b"\xe0\x80\x80",
        b"\xed\xa0\x80",
        b"\xf0\x80\x80\x80",
        b"\xf4\x90\x80\x80",
        b"\xf5\x80\x80\x80",
        b"\xe0\xa0",
        b"ab\xe0",
        b"\xe0\xa0a",
    ] {
        assert!(
            run_with("size", plain(bad)).is_err(),
            "{bad:?} was let through"
        );
    }
}

#[test]
fn realloc_shrinks_in_place_and_grows_by_copy() {
    let shrink = Host {
        bytes: "가나 abc".as_bytes().to_vec(),
        shrink_from: Some(64),
        grow_to: None,
    };
    assert_eq!(run_with("same", shrink), Ok(1));
    let grow = Host {
        bytes: "가나 abc".as_bytes().to_vec(),
        shrink_from: None,
        grow_to: Some(3),
    };
    assert_eq!(run_with("same", grow), Ok(1));
}

const EXPORTS: &str = "export function shout(s: string): string {
  return s.toUpperCase() + \"!\";
}
";

fn shout(bytes: &[u8]) -> Result<String, String> {
    let out = tsw::compile(EXPORTS).map_err(|e| e.to_string())?;
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).map_err(|e| e.to_string())?;
    let linker = Linker::new(&engine);
    let mut store = Store::new(&engine, ());
    let inst: Instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| e.to_string())?;
    let e = |e: wasmtime::Error| format!("{e:?}");
    let realloc = inst
        .get_typed_func::<(i32, i32, i32, i32), i32>(&mut store, "cabi_realloc")
        .map_err(e)?;
    let f = inst
        .get_typed_func::<(i32, i32), i32>(&mut store, "shout")
        .map_err(e)?;
    let m = inst.get_memory(&mut store, "memory").ok_or("no memory")?;
    let len = i32::try_from(bytes.len()).map_err(|e| e.to_string())?;
    let p = realloc.call(&mut store, (0, 0, 1, len)).map_err(e)?;
    m.write(
        &mut store,
        usize::try_from(p).map_err(|e| e.to_string())?,
        bytes,
    )
    .map_err(|e| e.to_string())?;
    let area = f.call(&mut store, (p, len)).map_err(e)?;
    let mut pair = [0u8; 8];
    m.read(
        &store,
        usize::try_from(area).map_err(|e| e.to_string())?,
        &mut pair,
    )
    .map_err(|e| e.to_string())?;
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let mut text = vec![0u8; word(&pair[4..])];
    m.read(&store, word(&pair[..4]), &mut text)
        .map_err(|e| e.to_string())?;
    String::from_utf8(text).map_err(|e| e.to_string())
}

#[test]
fn an_export_takes_and_returns_a_pointer_and_length() {
    assert_eq!(shout("가나 abc".as_bytes()), Ok("가나 ABC!".to_owned()));
    assert_eq!(shout(b""), Ok("!".to_owned()));
    assert!(shout(b"a\x80").is_err(), "bad bytes were let through");
}
