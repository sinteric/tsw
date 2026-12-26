declare function loadNum(id: i64): Promise<i64>;
type Row = { id: i64; name?: string; note: string | null; done?: boolean; size?: "s" | "m"; next?: Row; ratio: f64 };
function row(n: i64): Row {
  if (n % 3 === 0) {
    return { id: n, note: null, ratio: 0 };
  }
  if (n % 3 === 1) {
    return { id: n, name: "", note: "x", done: true, size: "m", ratio: 1.5 };
  }
  return { id: n, name: "row", note: "", done: false, next: { id: 9, note: null, ratio: 2 }, ratio: -1 };
}
function shown(r: Row): string {
  return `${r.id} ${r.name ?? "-"} ${r.note ?? "~"} ${r.done ?? false} ${r.size ?? "?"} ${r.next?.id ?? -1} ${r.ratio}`;
}
export function fields(n: i64): string {
  const r = row(n);
  r.name ??= "named";
  r.note ??= "noted";
  r.done &&= n > 3;
  r.size ??= "s";
  r.ratio ||= 7;
  r.id &&= r.id * 2;
  const size: "s" | "m" = r.size;
  return `${shown(r)} ${size} ${r.name.length} ${r.note.length}`;
}
export function locals(n: i64): string {
  let a: i64 | null = n > 1 ? n : null;
  a ??= 40;
  let b = n;
  b ||= 5;
  let c = `${n}`;
  c &&= c + "!";
  let d = false;
  d ||= n > 2;
  let e = 0;
  e ||= 0.5;
  return `${a + 1} ${b} ${c} ${d} ${e}`;
}
class Log {
  text: string = "";
  last?: Row;
  hit(s: string): i64 {
    this.text += s;
    return this.text.length;
  }
  keep(n: i64): Row {
    this.last ??= row(n);
    this.last.next ??= row(n + 1);
    return this.last;
  }
}
export function once(n: i64): string {
  const log = new Log();
  const at = (i: i64): i64 => {
    log.hit(`${i}`);
    return i;
  };
  const xs: (i64 | null)[] = [null, 0, n];
  xs[at(0)] ??= log.hit("a");
  xs[at(1)] ??= log.hit("b");
  xs[at(2)] ??= log.hit("c");
  const ys = [0, n, 3];
  ys[at(0)] ??= log.hit("d");
  if (ys[at(1)] !== null) ys[at(1)] = log.hit("e");
  const rows = [row(n), row(n + 1)];
  rows[at(1)]!.name ??= `f${log.hit("f")}`;
  rows[0]!.next ??= rows[1]!;
  const same = log.keep(n);
  same.id = 77;
  return `${log.text} ${xs.map((x) => `${x ?? -1}`).join(",")} ${ys[0] ?? -1} ${ys[1] ?? -1} ${shown(rows[0]!)} ${shown(rows[1]!)} ${shown(log.keep(n + 1))}`;
}
export function moved(n: i64): string {
  let r = row(n);
  const first = r;
  const swap = (): string => {
    r = row(n + 1);
    return "late";
  };
  r.name ??= swap();
  return shown(first) + shown(r);
}
export async function waits(n: i64): Promise<i64> {
  let a: i64 | null = n > 2 ? n : null;
  a ??= await loadNum(n);
  let b = n;
  b &&= await loadNum(a);
  return a * 100 + b;
}
export function tests(n: i64): string {
  const all: Row[] = [];
  for (let i = 0; i < n; i++) {
    all.push(row(i));
  }
  const done = all.filter((r) => r.done);
  const named = all.filter((r) => r.name != null && r.note !== null);
  const last = all.find((r) => r.next);
  const at = all.findIndex((r) => r.name != null);
  const any = all.some((r) => {
    if (r.id > 1) {
      return r.done;
    }
    return r.next?.note != null;
  });
  const every = all.every((r) => r.ratio || r.id % 2);
  return `${done.length} ${named.length} ${last?.id ?? -1} ${at} ${any} ${every}`;
}
