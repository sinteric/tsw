declare function loadNum(k: i64): Promise<i64>;

type Pixel = { r: u8; g: u8; b: u8; alpha: f32; tag: u16 | null };

class Meter {
  total: u32 = 0;
  peak: i16 = -32768;
  scale: f32 = 1.5;

  add(v: i16): void {
    this.total += toU32(v < 0 ? -v : v);
    if (v > this.peak) {
      this.peak = v;
    }
  }
}

function pixel(n: i64): Pixel {
  const k = toU8(n & 255);
  return { r: k, g: ~k, b: k >> 2, alpha: toF32(n) / 3, tag: n % 2 === 0 ? toU16(n & 65535) : null };
}

export function pixels(n: i64): string {
  const p = pixel(n);
  const q = { ...p, r: p.g };
  return `${p.r} ${p.g} ${p.b} ${p.alpha} ${p.tag ?? 7} ${q.r}`;
}

export function shorts(n: i64): string {
  const xs: i16[] = [];
  for (let i = 0; i < 12; i++) {
    xs.push(toI16(idiv((n + i * 7919) % 65536, 2)));
  }
  const sorted = xs.toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const small = xs.filter((x) => x < 100).map((x) => toI64(x));
  const first = sorted[0] ?? 0;
  const sum = xs.reduce((a, x) => a + toI64(x), 0);
  return `${first} ${sorted.length} ${small.length} ${sum} ${xs.includes(first)} ${xs.indexOf(first)}`;
}

export function bytes(n: i64): i64 {
  const b: u8[] = [1, 2, 3, 250];
  b[0] = toU8(n & 127);
  b[1] += 3;
  const c = [...b, 9];
  let acc: u64 = 0;
  for (const x of c) {
    acc = acc * 256 + toU64(x);
  }
  return toI64(acc >> 8);
}

export function wraps(n: i64): i64 {
  let a: u8 = 250;
  a += toU8(n & 3);
  let s: i8 = 120;
  s++;
  const big: u64 = 18446744073709551615;
  const t: u32 = 4294967295;
  return toI64(a) + toI64(s) + toI64(big >> 60) + toI64(t >> 31) + toI64(idiv(t, toU32(n & 7)));
}

export function singles(x: f64): string {
  const v = toF32(x);
  const w: f32 = 0.1;
  const r = Math.sqrt(v * v + w);
  const m = Math.max(v, w);
  return `${v} ${w} ${r} ${m} ${Math.round(v)} ${toF64(v) - x} ${v / 3}`;
}

export function meter(n: i64): string {
  const m = new Meter();
  for (let i = 0; i < 5; i++) {
    m.add(toI16((n * (i + 1)) % 30000));
  }
  m.scale = m.scale * toF32(m.total);
  return `${m.total} ${m.peak} ${m.scale}`;
}

export function kept(n: i64): i64 {
  const k: u16 = toU16(n & 1023);
  const f = (x: u16): u16 => x + k;
  return toI64(f(7)) + toI64([toU16(1), toU16(2)].map(f)[1] ?? 0);
}

export async function waits(k: i64): Promise<string> {
  const a: f32 = toF32(k) / 7;
  const b: u8 = toU8(k & 255);
  const c: i16 = -5;
  const got = await loadNum(k);
  return `${a} ${b} ${c} ${got}`;
}

export function converts(x: f64, n: i64): string {
  return `${toI8(x)} ${toU16(x)} ${toI32(n)} ${toF32(n)} ${toU64(n)}`;
}
