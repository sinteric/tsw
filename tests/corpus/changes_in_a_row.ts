type Box = { n: i64; m: i64 | null; next: Box | null };
class Count {
  #n: i64 | null = 1;
  up(): i64 {
    this.#n! += 2;
    return this.#n!++;
  }
  set n(v: i64) {
    this.#n = v * 2;
  }
  get n(): i64 {
    return this.#n ?? -1;
  }
}
export function row(n: i64): string {
  let a = 0;
  let b = 0;
  let c = 0.5;
  a = b = n;
  c = a = b += 2;
  const xs: i64[] = [1, 2, 3];
  let i = 0;
  xs[i++] = xs[i++] = xs[i] = i + 10;
  const box: Box = { n: 1, m: null, next: null };
  box.n = box.m = a - 1;
  const count = new Count();
  const back = (box.n = count.n = 7);
  let s: string | null = null;
  let t = "";
  t = s ??= "none";
  t += s = "some";
  let list: [i64, i64] = [0, 0];
  let first = 0;
  let second = 0;
  [first, second] = list = [n, n + 1];
  return `${a} ${b} ${c} ${xs.join(",")} ${i} ${box.n} ${box.m} ${count.n} ${back} ${t} ${first} ${second} ${list[1]}`;
}
export function lines(n: i64): i64 {
  const head: Box = { n: 0, m: null, next: null };
  let last = head;
  for (let i = 1; i < 5; i++) last = last.next = { n: i * n, m: i, next: null };
  let sum = 0;
  for (let at: Box | null = head; at; at = at.next) sum += at.n;
  return sum;
}
export function there(n: i64): string {
  const xs: (i64 | null)[] = [n, null, 3];
  const grid: number[][] = [[1, 2], [3]];
  const box: Box = { n: 1, m: n, next: null };
  const r: Record<string, i64> = { a: 1 };
  let k: i64 | null = n;
  xs[0]! += 2;
  grid[0]![1]! *= 1.5;
  const old = grid[1]![0]!--;
  box.m!++;
  r["a"]! -= 4;
  k! += 1;
  const next = ++(k!);
  const count = new Count();
  return `${xs[0] ?? 0} ${xs[2] ?? 0} ${grid[0]!.join()} ${grid[1]!.join()} ${old} ${box.m ?? 0} ${r["a"] ?? 0} ${k ?? 0} ${next} ${count.up()} ${count.n}`;
}
export function missing(n: i64): i64 {
  const xs: (i64 | null)[] = [n, null];
  const box: Box = { n: 1, m: n > 2 ? n : null, next: null };
  const r: Record<string, i64> = { a: 1 };
  let k: i64 | null = n === 3 ? null : n;
  if (n === 4) xs[1]! += 1;
  if (n === 5) r["b"]!++;
  if (n === 6) xs[2]! += 1;
  box.m! += 1;
  k! += 1;
  return k! + (box.m ?? 0);
}
