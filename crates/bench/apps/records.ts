type Row = { id: i64; name: string; done: boolean };
type Point = { x: i64; y: i64 };

declare function rows(n: i64): Row[];
declare function total(rs: Row[]): i64;
declare function point(k: i64): Point;
declare function num(k: i64): i64;

function build(n: i64): Row[] {
  const rs: Row[] = [];
  for (let i = 0; i < n; i++) {
    rs.push({ id: i, name: `Task ${i}`, done: i % 2 === 0 });
  }
  return rs;
}

export function fromHost(n: i64): i64 {
  let s = 0;
  for (const r of rows(n)) {
    s += r.id + r.name.length + (r.done ? 1 : 0);
  }
  return s;
}

export function toHost(n: i64): i64 {
  return total(build(n));
}

export function buildOnly(n: i64): i64 {
  let s = 0;
  for (const r of build(n)) {
    s += r.id + r.name.length + (r.done ? 1 : 0);
  }
  return s;
}

export function points(n: i64): i64 {
  let s = 0;
  for (let i = 0; i < n; i++) {
    const p = point(i);
    s += p.x + p.y;
  }
  return s;
}

export function nums(n: i64): i64 {
  let s = 0;
  for (let i = 0; i < n; i++) {
    s += num(i) + num(i);
  }
  return s;
}
