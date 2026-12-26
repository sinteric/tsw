const COLORS = new Map<string, i64>([
  ["red", 1],
  ["orange", 2],
  ["yellow", 3],
  ["green", 4],
  ["blue", 5],
  ["indigo", 6],
  ["violet", 7],
  ["black", 8],
  ["white", 9],
  ["gray", 10],
]);
const NAMES = ["red", "orange", "yellow", "green", "blue", "indigo", "violet", "black", "white", "gray", "pink", "teal"];

export function numbers(n: i64): i64 {
  const m = new Map<i64, i64>();
  let s: i64 = 12345;
  for (let i = 0; i < n; i++) {
    s = (s * 1103515245 + 12345) % 2147483648;
    const k = s % n;
    m.set(k, (m.get(k) ?? 0) + 1);
  }
  let h = 17;
  for (const [k, v] of m) {
    h = (h * 31 + k * v) % 1000000007;
  }
  return h;
}

export function keys(n: i64): i64 {
  let h = 0;
  for (let i = 0; i < n; i++) {
    h += `task ${i % 1000}`.length;
  }
  return h;
}

export function words(n: i64): i64 {
  const m = new Map<string, i64>();
  for (let i = 0; i < n; i++) {
    const k = `task ${i % 1000}`;
    m.set(k, (m.get(k) ?? 0) + i);
  }
  let h = 17;
  for (const [k, v] of m) {
    h = (h * 31 + k.length * v) % 1000000007;
  }
  return h;
}

export function members(n: i64): i64 {
  const s = new Set<i64>();
  for (let i = 0; i < n; i++) {
    s.add(i * 7);
  }
  let found = 0;
  for (let i = 0; i < n; i++) {
    if (s.has(i)) {
      found++;
    }
  }
  for (let i = 0; i < n; i += 2) {
    s.delete(i * 7);
  }
  return found * 1000 + s.size;
}

export function constant(n: i64): i64 {
  let h = 0;
  for (let i = 0; i < n; i++) {
    h += COLORS.get(NAMES[i % 12]!) ?? 0;
  }
  return h;
}
