declare function later(f: () => i64): void;
declare function loadNum(n: i64): Promise<i64>;

interface Row {
  id: i64;
  note?: string;
  size: number | null;
}

type Mode = "fast" | "slow";

export function levels(n: i64, x: number, s: string, b: boolean): void {
  console.log("log", n, x, s, b);
  console.info("info");
  console.warn(x);
  console.error();
  console.debug("", "", s);
}

export function missing(n: i64, x: number): i64 {
  const row: Row = n % 2 === 0 ? { id: n, size: null } : { id: n, note: `n${n}`, size: x };
  console.log(row.id, row.note, row.size, null);
  const mode: Mode | null = n > 2 ? "fast" : n > 0 ? "slow" : null;
  const on: boolean | null = n > 2 ? n > 5 : null;
  console.log(mode, on, `${n}%d %s`, 7);
  return row.id;
}

export function numbers(n: i64, x: number): void {
  const small = toI16(n);
  const single = toF32(n) / 3;
  const amount = decimal("1.50").mul(toDecimal(n));
  console.log(small, single, amount, x / 0, -0, 1e21, masked(n));
}

function masked(n: i64): i64 {
  return n | 255;
}

export function failures(n: i64): i64 {
  try {
    if (n > 2) throw new Error(`over ${n}`);
    console.log("fine", n);
  } catch (e) {
    console.error("failed", e);
    if (e instanceof Error) console.error(e, e.message);
  } finally {
    console.log("done");
  }
  assert(n < 10);
  console.log("after");
  return n;
}

export function each(n: i64): void {
  const names = ["a", "b", "c"];
  names.forEach((name, i) => console.log(i, name));
  names.map((name) => `${name}${n}`).forEach((name) => console.info(name));
  later((): i64 => {
    console.warn("later", n);
    return n;
  });
}

export async function waits(n: i64): Promise<i64> {
  console.log("before", n);
  const v = await loadNum(n);
  console.log("got", v);
  return v;
}
