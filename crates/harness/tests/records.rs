use harness::canon::{self, Guest, Val};
use harness::{Checker, Export, Mode, Outcome, Runner, Scalar, Value};
use tsw::Wit;

const DECLS: &str = "type Point = { x: i64; y: i64 };
type Row = { id: i64; name: string; done: boolean };
type Style = { size: i64; color: string; bold: boolean; tag: string | null };
declare class Signal<T> { get(): T; set(v: T): void; }
declare function signal<T>(v: T): Signal<T>;
declare function point(k: i64): Point;
declare function rows(n: i64): Row[];
declare function loadRows(n: i64): Promise<Row[]>;
declare function total(rs: Row[]): i64;
declare function half(k: i64): i64 | null;
declare function orZero(v: i64 | null): i64;
declare function many(a: Row, b: Row, c: Row, d: Row, e: Row, f: Row): i64;
declare function echoRows(rs: Row[]): Row[];
declare function paintAt(f: (p: Point) => i64): i64;
declare function styleOf(f: (k: i64) => Style): i64;
declare function snap(v: f32): f32;
";

const PROGRAMS: [&str; 11] = [
    "export function f(k: i64): i64 {
  const p = point(k);
  return p.x * 3 + p.y;
}",
    "export function f(n: i64): i64 {
  const rs = rows(n);
  let s = rs.length * 1000;
  for (const r of rs) {
    s = s + r.id + r.name.length + (r.done ? 7 : 0);
  }
  return s;
}",
    "export function f(n: i64): i64 {
  const rs = rows(n);
  rs.push({ id: n, name: \"끝\", done: false });
  return total(rs) + total([]);
}",
    "export function f(n: i64): i64 {
  const rs = echoRows(rows(n));
  const back = echoRows(rs);
  return total(back) * 10 + back.length;
}",
    "export function f(k: i64): i64 {
  const h = half(k);
  const a = h ?? -1;
  return a * 100 + orZero(h) + orZero(null) + orZero(k);
}",
    "export function f(n: i64): i64 {
  const r = (i: i64): Row => ({ id: n + i, name: \"x\", done: i % 2 === 0 });
  return many(r(1), r(2), r(3), r(4), r(5), r(6));
}",
    "export function f(n: i64): i64 {
  return paintAt((p) => p.x * n + p.y);
}",
    "export function f(n: i64): i64 {
  return styleOf((k) => ({
    size: k + n,
    color: k === 1 ? \"red\" : \"푸른\",
    bold: k === 2,
    tag: k === 1 ? null : `t${n}`,
  }));
}",
    "export function f(n: i64): i64 {
  const s = signal<Row[]>([]);
  const a = s.get();
  a.push({ id: n, name: \"a\", done: true });
  const before = s.get().length;
  s.set(a);
  const b = s.get();
  const first = b[0];
  if (first !== null) {
    first.id = 99;
  }
  const again = s.get()[0];
  let id = -5;
  if (again !== null) {
    id = again.id;
  }
  return before * 1000 + id + total(s.get());
}",
    "export async function f(n: i64): Promise<i64> {
  const rs = await loadRows(n);
  let s = 0;
  for (const r of rs) {
    s = s + r.id * (r.done ? 2 : 1) + r.name.length;
  }
  return s + rs.length;
}",
    "export function f(n: i64): f64 {
  return snap(1e38) + snap(-3.4e38) + snap(1.3);
}",
];

#[test]
fn records_and_lists_cross_like_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for p in PROGRAMS {
        let src = format!("{DECLS}\n{p}\n");
        if let Err(m) = c.check(&src) {
            panic!(
                "{}\n--- source ---\n{}\n--- js ---\n{}",
                m.what, m.src, m.js
            );
        }
    }
}

#[test]
fn a_namespaced_async_import_takes_its_shaped_result() {
    let src = "type Row = { id: i64; name: string; done: boolean };
declare namespace ui {
  function loadRows(n: i64): Promise<Row[]>;
}
export async function f(n: i64): Promise<i64> {
  const rs = await ui.loadRows(n);
  let s = 0;
  for (const r of rs) {
    s = s + r.id;
  }
  return s + rs.length;
}
";
    let out = tsw::compile(src).expect("compiles");
    let runner = Runner::new().expect("wasmtime starts");
    let mut prog = runner.load_with(&out.wasm, &out.interface).expect("links");
    let ex = Export {
        name: "f".into(),
        params: vec![Scalar::I64],
        ret: Scalar::I64,
        is_async: true,
    };
    for mode in [Mode::Ready, Mode::Suspend] {
        let got = prog.call(&ex, &[Value::I64(3)], mode);
        assert!(matches!(got, Ok(Outcome::Value(Value::I64(36)))), "{got:?}");
    }
}

struct Mem(Vec<u8>, u32);

impl Guest for Mem {
    fn read(&mut self, at: u32, n: u32) -> wasmtime::Result<Vec<u8>> {
        Ok(self.0[at as usize..(at + n) as usize].to_vec())
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> wasmtime::Result<()> {
        self.0[at as usize..at as usize + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    fn realloc(&mut self, align: u32, size: u32) -> wasmtime::Result<u32> {
        let at = self.1.div_ceil(align) * align;
        self.1 = at + size;
        Ok(at)
    }
}

#[test]
fn a_variant_crosses_in_memory_and_flat() {
    let w = Wit::Variant(vec![Wit::String, Wit::S64, Wit::F32]);
    let mut g = Mem(vec![0; 256], 64);
    for v in [
        Val::Variant(0, Box::new(Val::Str("가a".into()))),
        Val::Variant(1, Box::new(Val::S64(-7))),
        Val::Variant(2, Box::new(Val::F32(1.5))),
    ] {
        canon::store(&mut g, &w, &v, 0).expect("stores");
        assert_eq!(canon::load(&mut g, &w, 0).expect("loads"), v);
        let mut flat = vec![];
        canon::to_flat(&mut g, &w, &v, &mut flat).expect("flattens");
        assert_eq!(flat.len(), canon::flat(&w).len());
        let back = canon::from_flat(&mut g, &w, &mut flat.iter()).expect("lifts");
        assert_eq!(back, v);
    }
    canon::store(&mut g, &w, &Val::Variant(1, Box::new(Val::S64(9))), 0).expect("stores");
    assert_eq!(g.0[0], 1);
    assert_eq!(&g.0[8..16], &9i64.to_le_bytes());
    assert!(canon::store(&mut g, &w, &Val::Variant(3, Box::new(Val::S64(1))), 0).is_err());
}
