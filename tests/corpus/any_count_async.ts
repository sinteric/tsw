declare function loadNum(id: i64): Promise<i64>;
declare function later(f: () => i64): void;

type Task = (label: string, ...ids: i64[]) => Promise<string>;
interface Sink {
  write(...parts: string[]): i64;
}
class Buffer implements Sink {
  lines: string[] = [];
  add: (...n: i64[]) => i64 = (a = 1, ...b) => a + b.length;
  write(...parts: string[]): i64 {
    this.lines.push(parts.join("+"));
    return this.lines.length;
  }
}
async function one(label: string, id: i64 = 4): Promise<string> {
  return `${label}${await loadNum(id)}`;
}
const TASKS: Record<string, Task> = {
  one,
  all: async (label, ...ids) => {
    const got: i64[] = [];
    for (const id of ids) got.push(await loadNum(id));
    return `${label}:${got.join("/")}`;
  },
  none: async () => "none",
  plain: async (label) => label,
};
export async function tasks(n: i64): Promise<string> {
  const out: string[] = [];
  for (const task of Object.values(TASKS)) {
    out.push(await task("a"), await task("b", n), await task("c", n, 2, 3));
  }
  return out.join(" ");
}
export function sinks(n: i64): string {
  const b = new Buffer();
  const all: Sink[] = [b, { write: (...parts) => parts.length }, { write: () => 9 }];
  const got = all.map((s) => `${s.write()}${s.write("a", `${n}`)}`);
  return `${got.join(",")} ${b.lines.join(";")} ${b.add()} ${b.add(n)} ${b.add(n, 1, 2)}`;
}
export function kept(n: i64): i64 {
  const add: (...xs: i64[]) => i64 = (a = 7, b = 10, ...more) => n + a + b * more.length;
  later(() => add() + add(1) + add(1, 2, 3, 4));
  return add(5, 6, 7);
}
export function spread(n: i64): string {
  const xs = Array.from({ length: n % 5 }, (_, i) => i);
  const show: (...xs: i64[]) => string = (a = -1, b = -2) => `${a}:${b}`;
  const f: ((...xs: i64[]) => string) | null = n % 2 === 0 ? show : null;
  return `${show(...xs)} ${show(9, ...xs)} ${f?.(1, ...xs) ?? "no"}`;
}
const top: (...xs: i64[]) => string = (a = -3, b = -4) => `${a}:${b}`;
const wait: (...ids: i64[]) => Promise<i64> = async (a = 1, b = 2) => (await loadNum(a)) + b;
export function typed(n: i64): string {
  const xs = Array.from({ length: n % 4 }, (_, i) => i + n);
  return `${top()} ${top(1)} ${top(...xs)} ${top(8, ...xs)}`;
}
export async function typedWait(n: i64): Promise<i64> {
  const xs = Array.from({ length: n % 4 }, (_, i) => i + n);
  const near: (...ids: i64[]) => Promise<i64> = async (a = 1, b = 2) => (await loadNum(a)) * b;
  return (await wait(...xs)) + (await wait(5)) + (await near(...xs, 4)) + (await near());
}
