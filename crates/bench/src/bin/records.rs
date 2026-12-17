const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/records.ts");
const ROWS: i64 = 10_000;
const RUNS: usize = 41;
const ROW_SIZE: usize = 24;

macro_rules! engine {
    ($name:ident, $e:ident, $instantiate:ident) => {
        mod $name {
            use std::time::Instant;

            use $e::{Caller, Engine, Extern, Linker, Module, Store, TypedFunc};

            use super::ROW_SIZE;

            type Realloc = TypedFunc<(i32, i32, i32, i32), i32>;

            pub(crate) struct Host {
                names: Vec<String>,
                realloc: Option<Realloc>,
                memory: Option<$e::Memory>,
            }

            fn memory(c: &mut Caller<'_, Host>) -> $e::Memory {
                if let Some(m) = c.data().memory {
                    return m;
                }
                let m = c.get_export("memory").and_then(Extern::into_memory).unwrap();
                c.data_mut().memory = Some(m);
                m
            }

            fn realloc(c: &mut Caller<'_, Host>) -> Realloc {
                if let Some(f) = c.data().realloc.clone() {
                    return f;
                }
                let f: Realloc = c
                    .get_export("cabi_realloc")
                    .and_then(Extern::into_func)
                    .unwrap()
                    .typed(&*c)
                    .unwrap();
                c.data_mut().realloc = Some(f.clone());
                f
            }

            fn put(c: &mut Caller<'_, Host>, at: usize, bytes: &[u8]) {
                let m = memory(c);
                m.data_mut(&mut *c)[at..at + bytes.len()].copy_from_slice(bytes);
            }

            fn rows(mut c: Caller<'_, Host>, n: i64, ret: i32) {
                let r = realloc(&mut c);
                let n = n as usize;
                let block = r
                    .call(&mut c, (0, 0, 8, (ROW_SIZE * n) as i32))
                    .unwrap() as usize;
                let names = std::mem::take(&mut c.data_mut().names);
                for (i, name) in names.iter().enumerate().take(n) {
                    let len = name.len();
                    let q = r.call(&mut c, (0, 0, 1, len as i32)).unwrap() as u32;
                    put(&mut c, q as usize, name.as_bytes());
                    let mut row = [0u8; ROW_SIZE];
                    row[..8].copy_from_slice(&(i as i64).to_le_bytes());
                    row[8..12].copy_from_slice(&q.to_le_bytes());
                    row[12..16].copy_from_slice(&(len as u32).to_le_bytes());
                    row[16] = u8::from(i % 2 == 0);
                    put(&mut c, block + ROW_SIZE * i, &row);
                }
                c.data_mut().names = names;
                let mut out = [0u8; 8];
                out[..4].copy_from_slice(&(block as u32).to_le_bytes());
                out[4..].copy_from_slice(&(n as u32).to_le_bytes());
                put(&mut c, ret as usize, &out);
            }

            fn word(d: &[u8], at: usize) -> usize {
                u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize
            }

            fn total(mut c: Caller<'_, Host>, p: i32, n: i32) -> i64 {
                let m = memory(&mut c);
                let d = m.data(&c);
                let mut s = 0i64;
                for i in 0..n as usize {
                    let at = p as usize + ROW_SIZE * i;
                    let id = i64::from_le_bytes(d[at..at + 8].try_into().unwrap());
                    let (q, len) = (word(d, at + 8), word(d, at + 12));
                    let name = std::str::from_utf8(&d[q..q + len]).unwrap();
                    s += id + name.encode_utf16().count() as i64 + i64::from(d[at + 16]);
                }
                s
            }

            fn point(mut c: Caller<'_, Host>, k: i64, ret: i32) {
                let mut out = [0u8; 16];
                out[..8].copy_from_slice(&k.to_le_bytes());
                out[8..].copy_from_slice(&(k * 2).to_le_bytes());
                put(&mut c, ret as usize, &out);
            }

            pub(crate) fn make(wasm: &[u8], export: &str, n: i64) -> Box<dyn FnMut() -> (f64, i64)> {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let mut l = Linker::<Host>::new(&engine);
                l.func_wrap("host", "rows", rows).unwrap();
                l.func_wrap("host", "total", total).unwrap();
                l.func_wrap("host", "point", point).unwrap();
                l.func_wrap("host", "num", |_: Caller<'_, Host>, k: i64| k).unwrap();
                let names = (0..n).map(|i| format!("Task {i}")).collect();
                let mut store = Store::new(&engine, Host { names, realloc: None, memory: None });
                let inst = l.$instantiate(&mut store, &module).unwrap();
                let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
                let f: TypedFunc<i64, i64> = inst.get_typed_func(&mut store, export).unwrap();
                Box::new(move || {
                    reset.call(&mut store, ()).unwrap();
                    let t = Instant::now();
                    let out = f.call(&mut store, n).unwrap();
                    (t.elapsed().as_secs_f64() * 1000.0, out)
                })
            }
        }
    };
}

engine!(jit, wasmtime, instantiate);
engine!(interp, wasmi, instantiate_and_start);

const VARIANTS: [(&str, &str); 5] = [
    ("fromHost", "host returns a list of rows"),
    ("toHost", "wasm builds rows, passes the list"),
    ("buildOnly", "wasm builds and reads rows, no host"),
    ("points", "one {x, y} result per call"),
    ("nums", "two i64 results per row, baseline"),
];

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let opts = tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..Default::default()
    };
    let wasm = tsw::compile_with(&src, &opts).unwrap().wasm;
    println!("== {ROWS} rows, ms per call, fastest of {RUNS}, runs interleaved");
    println!("{:<40}{:>10}{:>10}", "", "wasmi", "wasmtime");
    let mut want = None;
    for (export, label) in VARIANTS {
        let mut runs = [
            interp::make(&wasm, export, ROWS),
            jit::make(&wasm, export, ROWS),
        ];
        let mut best = [f64::INFINITY; 2];
        let mut seen = None;
        for _ in 0..RUNS {
            for (b, run) in best.iter_mut().zip(runs.iter_mut()) {
                let (ms, r) = run();
                assert!(seen.is_none_or(|s| s == r), "{export}: every run agrees");
                seen = Some(r);
                *b = b.min(ms);
            }
        }
        if matches!(export, "fromHost" | "toHost" | "buildOnly") {
            assert!(want.is_none_or(|w| Some(w) == seen), "{export}: same rows");
            want = seen;
        }
        println!("{label:<40}{:>10.3}{:>10.3}", best[0], best[1]);
    }
}
