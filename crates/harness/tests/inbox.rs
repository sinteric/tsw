use wasmtime::{Caller, Engine, Extern, Linker, Module, Store, TypedFunc};

const SRC: &str = "declare function probe(f: (s: string) => i64): i64;
declare function pair(f: (a: string, b: string) => i64): i64;
declare function name(): string;
declare function echo(s: string): string;

export function size(): i64 {
  return probe((s) => s.length);
}

export function same(): i64 {
  return probe((s) => (s === \"가나 abc\" ? 1 : 0));
}

export function joined(): i64 {
  return pair((a, b) => (a + \"|\" + b === \"가나|abc\" ? 1 : 0));
}

export function named(): i64 {
  return name().length;
}

export function twice(): i64 {
  const a = name();
  const b = name();
  return a === b && a === \"가나 abc\" ? 1 : 0;
}

export function echoed(): i64 {
  return echo(\"가나 abc\") === \"가나 abc\" ? 1 : 0;
}
";

#[derive(Clone, Copy)]
enum Place {
    Inbox(i32),
    Realloc,
    At(i32),
}

struct Host {
    args: Vec<Vec<u8>>,
    place: Place,
    lens: Option<Vec<i32>>,
}

fn memory(c: &mut Caller<'_, Host>) -> wasmtime::Result<wasmtime::Memory> {
    c.get_export("memory")
        .and_then(Extern::into_memory)
        .ok_or_else(|| wasmtime::Error::msg("no memory"))
}

fn global(c: &mut Caller<'_, Host>, name: &str) -> wasmtime::Result<i32> {
    c.get_export(name)
        .and_then(Extern::into_global)
        .and_then(|g| g.get(&mut *c).i32())
        .ok_or_else(|| wasmtime::Error::msg(format!("no global `{name}`")))
}

fn realloc(c: &mut Caller<'_, Host>) -> wasmtime::Result<TypedFunc<(i32, i32, i32, i32), i32>> {
    c.get_export("cabi_realloc")
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg("no cabi_realloc"))?
        .typed(&*c)
}

fn place_args(c: &mut Caller<'_, Host>) -> wasmtime::Result<Vec<(i32, i32)>> {
    let args = c.data().args.clone();
    let lens = c.data().lens.clone();
    let mut out = Vec::new();
    let mut at = match c.data().place {
        Place::Inbox(off) => global(c, "__inbox")? + off,
        Place::At(p) => p,
        Place::Realloc => 0,
    };
    for (k, bytes) in args.iter().enumerate() {
        let len = i32::try_from(bytes.len())?;
        let p = if matches!(c.data().place, Place::Realloc) {
            realloc(c)?.call(&mut *c, (0, 0, 1, len))?
        } else {
            at
        };
        memory(c)?.write(&mut *c, usize::try_from(p)?, bytes)?;
        at += len;
        let told = lens.as_ref().map_or(len, |l| l[k]);
        out.push((p, told));
    }
    Ok(out)
}

fn kept(c: &mut Caller<'_, Host>, name: &str) -> wasmtime::Result<wasmtime::Func> {
    c.get_export(name)
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg(format!("no export `{name}`")))
}

fn call_name(n: usize) -> String {
    tsw::call_export_name(&tsw::FuncType::new(
        vec![tsw::Wit::String; n],
        Some(tsw::Wit::S64),
        false,
    ))
}

fn probe(mut c: Caller<'_, Host>, h: i32) -> wasmtime::Result<i64> {
    let a = place_args(&mut c)?;
    let f = kept(&mut c, &call_name(1))?.typed::<(i32, i32, i32), i64>(&c)?;
    f.call(&mut c, (h, a[0].0, a[0].1))
}

fn pair(mut c: Caller<'_, Host>, h: i32) -> wasmtime::Result<i64> {
    let a = place_args(&mut c)?;
    let f = kept(&mut c, &call_name(2))?.typed::<(i32, i32, i32, i32, i32), i64>(&c)?;
    f.call(&mut c, (h, a[0].0, a[0].1, a[1].0, a[1].1))
}

fn returned(c: &mut Caller<'_, Host>, area: i32) -> wasmtime::Result<()> {
    let bytes = c.data().args[0].clone();
    let len = i32::try_from(bytes.len())?;
    let told = c.data().lens.as_ref().map_or(len, |l| l[0]);
    let at = match c.data().place {
        Place::Inbox(off) => global(c, "__inbox")? + off,
        Place::At(p) => p,
        Place::Realloc => realloc(c)?.call(&mut *c, (0, 0, 1, len))?,
    };
    let m = memory(c)?;
    let p = usize::try_from(at)?;
    let room = m.data_size(&*c).saturating_sub(p);
    m.write(&mut *c, p, &bytes[..bytes.len().min(room)])?;
    let mut pair = at.to_le_bytes().to_vec();
    pair.extend(told.to_le_bytes());
    m.write(&mut *c, usize::try_from(area)?, &pair)?;
    Ok(())
}

fn echo(mut c: Caller<'_, Host>, p: i32, len: i32, area: i32) -> wasmtime::Result<()> {
    let mut got = vec![0; usize::try_from(len)?];
    memory(&mut c)?.read(&c, usize::try_from(p)?, &mut got)?;
    if got != "가나 abc".as_bytes() {
        return Err(wasmtime::Error::msg("echo got the wrong bytes"));
    }
    returned(&mut c, area)
}

fn run_with(export: &str, host: Host) -> Result<i64, String> {
    let out = tsw::compile(SRC).map_err(|e| e.to_string())?;
    let engine = Engine::default();
    let module = Module::new(&engine, &out.wasm).map_err(|e| e.to_string())?;
    let mut linker = Linker::new(&engine);
    let e = |e: wasmtime::Error| e.to_string();
    linker.func_wrap("host", "probe", probe).map_err(e)?;
    linker.func_wrap("host", "pair", pair).map_err(e)?;
    linker
        .func_wrap("host", "name", |mut c: Caller<'_, Host>, area: i32| {
            returned(&mut c, area)
        })
        .map_err(e)?;
    linker.func_wrap("host", "echo", echo).map_err(e)?;
    linker
        .func_wrap("host", "__keep", |_: Caller<'_, Host>, _: i32| {})
        .map_err(e)?;
    linker.define_unknown_imports_as_traps(&module).map_err(e)?;
    let mut store = Store::new(&engine, host);
    let inst = linker
        .instantiate(&mut store, &module)
        .map_err(|e| e.to_string())?;
    let f = inst
        .get_typed_func::<(), i64>(&mut store, export)
        .map_err(|e| e.to_string())?;
    f.call(&mut store, ()).map_err(|e| format!("{e:?}"))
}

fn host(place: Place, args: &[&[u8]]) -> Host {
    Host {
        args: args.iter().map(|a| a.to_vec()).collect(),
        place,
        lens: None,
    }
}

const TEXT: &[u8] = "가나 abc".as_bytes();

#[test]
fn an_argument_written_in_the_inbox_arrives_whole() {
    for off in [0, 1, 3, 100] {
        assert_eq!(run_with("size", host(Place::Inbox(off), &[TEXT])), Ok(6));
        assert_eq!(run_with("same", host(Place::Inbox(off), &[TEXT])), Ok(1));
    }
    assert_eq!(run_with("size", host(Place::Inbox(0), &[b""])), Ok(0));
    assert_eq!(run_with("same", host(Place::Inbox(0), &[b"abc"])), Ok(0));
}

#[test]
fn two_arguments_share_the_inbox() {
    let args: [&[u8]; 2] = ["가나".as_bytes(), b"abc"];
    assert_eq!(run_with("joined", host(Place::Inbox(0), &args)), Ok(1));
    assert_eq!(run_with("joined", host(Place::Realloc, &args)), Ok(1));
}

#[test]
fn an_argument_from_cabi_realloc_still_works() {
    assert_eq!(run_with("same", host(Place::Realloc, &[TEXT])), Ok(1));
}

#[test]
fn bad_bytes_in_the_inbox_stop_the_program() {
    for bad in [&b"\xff"[..], b"a\x80", b"\xed\xa0\x80", b"ab\xe0"] {
        assert!(
            run_with("size", host(Place::Inbox(0), &[bad])).is_err(),
            "argument {bad:?} was let through"
        );
        assert!(
            run_with("named", host(Place::Inbox(0), &[bad])).is_err(),
            "return {bad:?} was let through"
        );
    }
}

#[test]
fn an_argument_past_the_inbox_end_stops_the_program() {
    let len = i32::try_from(TEXT.len()).unwrap();
    let mut h = host(Place::Inbox(16 * 1024 - len), &[TEXT]);
    assert_eq!(run_with("size", h), Ok(6));
    h = host(Place::Inbox(16 * 1024 - len), &[TEXT]);
    h.lens = Some(vec![len + 1]);
    assert!(
        run_with("size", h).is_err(),
        "a length past the end was let through"
    );
    h = host(Place::Inbox(0), &[TEXT]);
    h.lens = Some(vec![-1]);
    assert!(
        run_with("size", h).is_err(),
        "a negative length was let through"
    );
}

#[test]
fn a_return_written_in_the_inbox_arrives_whole() {
    assert_eq!(run_with("named", host(Place::Inbox(0), &[TEXT])), Ok(6));
    assert_eq!(run_with("named", host(Place::Inbox(5), &[TEXT])), Ok(6));
    assert_eq!(run_with("twice", host(Place::Inbox(0), &[TEXT])), Ok(1));
    assert_eq!(run_with("echoed", host(Place::Inbox(0), &[TEXT])), Ok(1));
    assert_eq!(run_with("named", host(Place::Inbox(0), &[b""])), Ok(0));
}

#[test]
fn a_return_from_cabi_realloc_still_works() {
    assert_eq!(run_with("twice", host(Place::Realloc, &[TEXT])), Ok(1));
}

#[test]
fn a_return_past_the_inbox_end_stops_the_program() {
    let len = i32::try_from(TEXT.len()).unwrap();
    let end = 16 * 1024;
    assert_eq!(
        run_with("named", host(Place::Inbox(end - len), &[TEXT])),
        Ok(6)
    );
    assert_eq!(run_with("named", host(Place::Inbox(end), &[b""])), Ok(0));
    let mut h = host(Place::Inbox(end - len), &[TEXT]);
    h.lens = Some(vec![len + 1]);
    assert!(
        run_with("named", h).is_err(),
        "a return one byte past the end was let through"
    );
    h = host(Place::Inbox(0), &[TEXT]);
    h.lens = Some(vec![end + 1]);
    assert!(
        run_with("named", h).is_err(),
        "a length past the end was let through"
    );
    h = host(Place::Inbox(0), &[TEXT]);
    h.lens = Some(vec![-1]);
    assert!(
        run_with("named", h).is_err(),
        "a negative length was let through"
    );
}

#[test]
fn an_argument_below_the_inbox_is_checked_as_before() {
    assert!(
        run_with("size", host(Place::At(2), &[TEXT])).is_err(),
        "a string with no header was let through"
    );
    assert!(
        run_with("named", host(Place::At(2), &[TEXT])).is_err(),
        "a return with no header was let through"
    );
}
