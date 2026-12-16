use harness::Checker;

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
";

const PROGRAMS: [&str; 10] = [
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
