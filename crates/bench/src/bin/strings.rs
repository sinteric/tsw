const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/strings.ts");
const ROWS: i64 = 10_000;
const RUNS: usize = 41;

fn title(i: i64, k: i64) -> String {
    if k > 0 && i % k == 0 {
        format!("우유 사기 {i} MILK")
    } else {
        format!("Task {i}: Buy Milk and Bread")
    }
}

macro_rules! engine {
    ($name:ident, $e:ident, $instantiate:ident) => {
        mod $name {
            use std::time::Instant;

            use $e::{Caller, Engine, Extern, Linker, Module, Store, TypedFunc};

            type Realloc = TypedFunc<(i32, i32, i32, i32), i32>;
            type Row = TypedFunc<(i32, i32, i32, i32), i64>;

            pub(crate) struct Host {
                inbox: bool,
                titles: Vec<String>,
                realloc: Option<Realloc>,
                row: Option<Row>,
                at: i32,
            }

            fn memory(c: &mut Caller<'_, Host>) -> $e::Memory {
                c.get_export("memory").and_then(Extern::into_memory).unwrap()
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

            fn lower(mut c: Caller<'_, Host>, p: i32) -> i32 {
                let m = memory(&mut c);
                let at = p as usize;
                let d = m.data(&c);
                let len = u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
                let low = std::str::from_utf8(&d[at + 4..at + 4 + len])
                    .unwrap()
                    .to_lowercase();
                let n = low.len();
                if c.data().inbox {
                    let q = c.data().at as usize;
                    let d = m.data_mut(&mut c);
                    d[q..q + 4].copy_from_slice(&(n as u32).to_le_bytes());
                    d[q + 4..q + 4 + n].copy_from_slice(low.as_bytes());
                    return q as i32;
                }
                let q = realloc(&mut c).call(&mut c, (0, 0, 1, n as i32)).unwrap();
                let at = q as usize;
                m.data_mut(&mut c)[at..at + n].copy_from_slice(low.as_bytes());
                q - 4
            }

            fn row(mut c: Caller<'_, Host>, i: i64) -> i32 {
                let m = memory(&mut c);
                let t = std::mem::take(&mut c.data_mut().titles);
                let b = t[i as usize].as_bytes();
                let n = b.len();
                let q = if c.data().inbox {
                    let q = c.data().at as usize;
                    let d = m.data_mut(&mut c);
                    d[q..q + 4].copy_from_slice(&(n as u32).to_le_bytes());
                    d[q + 4..q + 4 + n].copy_from_slice(b);
                    q as i32
                } else {
                    let q = realloc(&mut c).call(&mut c, (0, 0, 1, n as i32)).unwrap();
                    let at = q as usize;
                    m.data_mut(&mut c)[at..at + n].copy_from_slice(b);
                    q - 4
                };
                c.data_mut().titles = t;
                q
            }

            fn rows(mut c: Caller<'_, Host>, h: i32) -> i64 {
                let m = memory(&mut c);
                let fns = c
                    .get_export("__fns")
                    .and_then(Extern::into_global)
                    .and_then(|g| g.get(&mut c).i32())
                    .unwrap();
                let row = match c.data().row.clone() {
                    Some(f) => f,
                    None => {
                        let f: Row = c
                            .get_export("[fn]rows.f")
                            .and_then(Extern::into_func)
                            .unwrap()
                            .typed(&c)
                            .unwrap();
                        c.data_mut().row = Some(f.clone());
                        f
                    }
                };
                let titles = std::mem::take(&mut c.data_mut().titles);
                let mut out = 0;
                for t in &titles {
                    let n = t.len();
                    let p = if c.data().inbox {
                        c.data().at
                    } else {
                        realloc(&mut c).call(&mut c, (0, 0, 1, n as i32)).unwrap()
                    };
                    let at = p as usize;
                    m.data_mut(&mut c)[at..at + n].copy_from_slice(t.as_bytes());
                    out += row.call(&mut c, (fns, h, p, n as i32)).unwrap();
                }
                c.data_mut().titles = titles;
                out
            }

            pub(crate) fn make(
                wasm: &[u8],
                export: &str,
                inbox: bool,
                n: i64,
                k: i64,
            ) -> Box<dyn FnMut() -> (f64, i64)> {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let mut l = Linker::<Host>::new(&engine);
                l.func_wrap("host", "lower", lower).unwrap();
                l.func_wrap("host", "rows", rows).unwrap();
                l.func_wrap("host", "row", row).unwrap();
                let titles = (0..n).map(|i| super::title(i, k)).collect();
                let host = Host { inbox, titles, realloc: None, row: None, at: 0 };
                let mut store = Store::new(&engine, host);
                let inst = l.$instantiate(&mut store, &module).unwrap();
                let at = inst
                    .get_global(&mut store, "__inbox")
                    .and_then(|g| g.get(&mut store).i32())
                    .unwrap();
                store.data_mut().at = at;
                let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
                let f: TypedFunc<(i64, i64), i64> = inst.get_typed_func(&mut store, export).unwrap();
                Box::new(move || {
                    reset.call(&mut store, ()).unwrap();
                    let t = Instant::now();
                    let out = f.call(&mut store, (n, k)).unwrap();
                    (t.elapsed().as_secs_f64() * 1000.0, out)
                })
            }
        }
    };
}

engine!(jit, wasmtime, instantiate);
engine!(interp, wasmi, instantiate_and_start);

const SETS: [(i64, &str); 3] = [(0, "ASCII only"), (10, "1 in 10 Korean"), (1, "all Korean")];
const VARIANTS: [(&str, &str); 4] = [
    ("returnLength", "host returns a title, wasm reads length"),
    ("argLength", "host passes a title, wasm reads length"),
    ("hostLower", "host lower() returns each title"),
    ("hostRows", "host passes each title to a kept fn"),
];

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let wasm = tsw::compile(&src).unwrap().wasm;
    println!(
        "== {ROWS} strings from the host into wasm, ms per call, fastest of {RUNS}, runs interleaved"
    );
    for (k, set) in SETS {
        println!("-- {set}");
        println!("{:<44}{:>16}{:>16}", "", "wasmi", "wasmtime");
        println!(
            "{:<44}{:>8}{:>8}{:>8}{:>8}",
            "", "realloc", "inbox", "realloc", "inbox"
        );
        for (export, label) in VARIANTS {
            let mut runs = [
                interp::make(&wasm, export, false, ROWS, k),
                interp::make(&wasm, export, true, ROWS, k),
                jit::make(&wasm, export, false, ROWS, k),
                jit::make(&wasm, export, true, ROWS, k),
            ];
            let mut best = [f64::INFINITY; 4];
            let mut seen = None;
            for _ in 0..RUNS {
                for (b, run) in best.iter_mut().zip(runs.iter_mut()) {
                    let (ms, r) = run();
                    assert!(seen.is_none_or(|s| s == r), "{export}: every run agrees");
                    seen = Some(r);
                    *b = b.min(ms);
                }
            }
            println!(
                "{label:<44}{:>8.2}{:>8.2}{:>8.2}{:>8.2}",
                best[0], best[1], best[2], best[3]
            );
        }
    }
}
