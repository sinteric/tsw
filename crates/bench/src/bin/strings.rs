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
            type Row = TypedFunc<(i32, i32, i32), i64>;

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

            fn give(c: &mut Caller<'_, Host>, bytes: &[u8], area: i32) {
                let m = memory(c);
                let n = bytes.len();
                let q = if c.data().inbox {
                    c.data().at
                } else {
                    realloc(c).call(&mut *c, (0, 0, 1, n as i32)).unwrap()
                };
                let d = m.data_mut(&mut *c);
                d[q as usize..q as usize + n].copy_from_slice(bytes);
                let a = area as usize;
                d[a..a + 4].copy_from_slice(&q.to_le_bytes());
                d[a + 4..a + 8].copy_from_slice(&(n as u32).to_le_bytes());
            }

            fn lower(mut c: Caller<'_, Host>, p: i32, len: i32, area: i32) {
                let m = memory(&mut c);
                let at = p as usize;
                let low = std::str::from_utf8(&m.data(&c)[at..at + len as usize])
                    .unwrap()
                    .to_lowercase();
                give(&mut c, low.as_bytes(), area);
            }

            fn row(mut c: Caller<'_, Host>, i: i64, area: i32) {
                let t = std::mem::take(&mut c.data_mut().titles);
                give(&mut c, t[i as usize].as_bytes(), area);
                c.data_mut().titles = t;
            }

            fn rows(mut c: Caller<'_, Host>, h: i32) -> i64 {
                let m = memory(&mut c);
                let row = match c.data().row.clone() {
                    Some(f) => f,
                    None => {
                        let f: Row = c
                            .get_export(&super::row_call())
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
                    out += row.call(&mut c, (h, p, n as i32)).unwrap();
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
                l.func_wrap("host", "__keep", |_: Caller<'_, Host>, _: i32| {}).unwrap();
                l.func_wrap("host", &super::row_host(), |_: Caller<'_, Host>, _: i32, _: i32, _: i32| -> i64 {
                    panic!("the bench gives no function values")
                })
                .unwrap();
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

fn row_type() -> tsw::FuncType {
    tsw::FuncType::new(vec![tsw::Wit::String], Some(tsw::Wit::S64), false)
}

fn row_call() -> String {
    tsw::call_export_name(&row_type())
}

fn row_host() -> String {
    tsw::call_host_name(&row_type())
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
    let opts = tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..Default::default()
    };
    let wasm = tsw::compile_with(&src, &opts).unwrap().wasm;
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
