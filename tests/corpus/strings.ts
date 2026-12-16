declare function loadNum(k: i64): Promise<i64>;

type Row = { label: string; n: i64 };

class Counter {
  label: string = "Count";
  n: i64 = 0;

  add(k: i64): void {
    this.n += k;
    this.label += "!";
  }

  show(): string {
    return `${this.label}: ${this.n}`;
  }
}

export function count(n: i64): string {
  return `Count: ${n}`;
}

export function join(a: i64, b: i64): string {
  const left = "a=" + `${a}`;
  return left + ", " + `b=${b}` + "";
}

export function flags(on: boolean): string {
  return `${on}/${!on}`;
}

export function float(x: f64): string {
  return `x is ${x}, half is ${x / 2.0}, neg ${-x}`;
}

export function empty(): string {
  return ``;
}

export function plain(): string {
  return `no values`;
}

export function grow(n: i64): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s += `${i},`;
  }
  return s;
}

export function same(n: i64): boolean {
  const a = `n${n}`;
  const b = "n" + `${n}`;
  return a === b && a !== "x" && "" === ``;
}

export function differ(n: i64): boolean {
  return `${n}` === `${n + 1}`;
}

export function units(n: i64): i64 {
  const s = `é😀a${n}`;
  return s.length + "".length + "abc".length;
}

export function rows(n: i64): string {
  const xs: Row[] = [];
  for (let i = 0; i < n; i++) {
    xs.push({ label: `row ${i}`, n: i * 2 });
  }
  let out = "";
  for (let i = 0; i < xs.length; i++) {
    const r = xs[i];
    if (r !== null) {
      out += r.label + "=" + `${r.n};`;
    }
  }
  return out;
}

export function counter(n: i64): string {
  const c = new Counter();
  c.add(n);
  c.add(2);
  return c.show();
}

export function edges(): string {
  const big = 9223372036854775807;
  const small = -9223372036854775807 - 1;
  return `${big} ${small} ${0} ${-1}`;
}

export function floats(): string {
  return `${0.1 + 0.2} ${1e21} ${1e-7} ${123456789012345680000.0} ${0.000001} ${-0.0} ${1.0 / 0.0} ${-1.0 / 0.0} ${0.0 / 0.0} ${5e-324} ${1.7976931348623157e308}`;
}

export function pick(k: i64): string {
  const names: string[] = ["zero", "one", "two"];
  return names[k % 3] ?? "none";
}

export async function later(k: i64): Promise<string> {
  const before = `before ${k}`;
  const v = await loadNum(k);
  const mid = before + ` got ${v}`;
  const w = await loadNum(v);
  return mid + ` then ${w}`;
}
