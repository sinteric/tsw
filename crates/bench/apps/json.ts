type Row = { id: i64; name: string; price: number; done: boolean; tags: string[] };

function row(i: i64): Row {
  return { id: i, name: `Order ${i} 주문`, price: toF64(i) + 0.25, done: i % 2 === 0, tags: ["new", "paid"] };
}

export function text(n: i64): string {
  return JSON.stringify(Array.from({ length: n }, (_, i) => row(i)));
}
export function numbers(n: i64): string {
  return JSON.stringify(Array.from({ length: n }, (_, i) => (toF64(i) + 0.5) / 7));
}
export function write(n: i64): i64 {
  return text(n).length;
}
export function writeNumbers(n: i64): i64 {
  return numbers(n).length;
}
export function read(t: string): i64 {
  const rows = parseJson<Row[]>(t);
  return rows.ok ? rows.value.length : -1;
}
export function readNumbers(t: string): i64 {
  const xs = parseJson<number[]>(t);
  return xs.ok ? xs.value.length : -1;
}
