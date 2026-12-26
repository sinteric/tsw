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

type Level = "low" | "mid" | "high" | "urgent";

const HOURS: Record<Level, i64> = { low: 72, mid: 24, high: 8, urgent: 1 };
const LEVELS: Level[] = ["low", "mid", "high", "urgent"];

export function record(n: i64): i64 {
  const r: Record<string, i64> = {};
  for (let i = 0; i < n; i++) {
    const k = `task ${i % 1000}`;
    r[k] = (r[k] ?? 0) + i;
  }
  let h = 17;
  for (const [k, v] of Object.entries(r)) {
    h = (h * 31 + k.length * v) % 1000000007;
  }
  return h;
}

export function union(n: i64): i64 {
  const spent: Record<Level, i64> = { low: 0, mid: 0, high: 0, urgent: 0 };
  for (let i = 0; i < n; i++) {
    const level = LEVELS[i % 4] ?? "low";
    spent[level] += HOURS[level];
  }
  return Object.values(spent).reduce((a, b) => a * 3 + b, 0);
}
