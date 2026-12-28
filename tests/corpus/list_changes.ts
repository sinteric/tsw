declare function loadNum(id: i64): Promise<i64>;

type P = { x: i64; tags: string[] };

export function grid(n: i64): string {
  const k = n % 5 < 0 ? 0 : n % 5;
  const cells = Array.from({ length: k }, (_, i) => Array.from({ length: 2 }, () => i));
  const zeros = new Array<i64>(k).fill(0);
  const names: (string | null)[] = new Array(k).fill(null);
  const seen: boolean[] = new Array(k).fill(false);
  const ns: number[] = new Array(3).fill(1);
  ns[0] = 0.5;
  zeros[0 + 0] = zeros[0] ?? 0;
  return `${cells.map((c) => c.join("")).join("/")} ${zeros.join()} ${names.length} ${seen.join()} ${ns.join()}`;
}

export function copied(): string {
  const ps: P[] = Array.from({ length: 2 }, (_, i) => ({ x: i, tags: [] }));
  ps[0]?.tags.push("a");
  const qs = Array.from(ps);
  const names = Array.from(ps, (p) => p.tags.join() + "!");
  return `${qs.length} ${names.join(" ")} ${ps.findLast((p) => p.tags.at(0) != null)?.x ?? -1}`;
}

export function wideConcat(): number {
  const xs = [1, 2];
  const ys = [3];
  const zs: number[] = xs.concat(ys);
  return zs.reduce((a, b) => a + b, 0) / 4;
}

export function wideParts(): string {
  const xs = [1, 2];
  xs.unshift(0.5);
  xs.splice(1, 0, 1.25);
  let best = xs.pop() ?? 0;
  best += 0.5;
  return `${xs.join()} ${best}`;
}

export function wideAt(): string {
  const xs = [1, 2];
  const last = xs.at(-1) ?? 0;
  const ks = [last, 1.5];
  const m = [0, 0, 0].with(1, 0.5);
  return ks.concat([1]).join() + m.join();
}

export function wideMade(n: i64): string {
  const totals = new Array(3).fill(0);
  totals[1] += 0.5;
  totals[2] = n;
  const made = Array.from({ length: 2 }, () => 0);
  made[0] = 1.5;
  return totals.join() + made.join();
}

export function callbacks(n: i64): string {
  let k = 0;
  const made = Array.from({ length: 3 }, () => {
    k += 1;
    return k * n;
  });
  let sum = 0;
  made.findLast((x) => {
    sum += x;
    return false;
  });
  const names = ["a", null, "b"];
  const base: readonly i64[] = [1, 2];
  const both = [made, base].flat();
  Array.from(both, (x) => {
    sum += x;
    return x;
  });
  return `${k} ${sum} ${names.map((x) => x ?? "?").join("")} ${both.join()}`;
}

export function wholeSums(n: i64): number {
  const xs = [n, 2];
  const t: number = xs.reduce((s, x) => s + x, 0);
  const u: number = xs.reduce((s, x) => s + x / 2, 0);
  const v: number = xs.reduceRight((s, x) => s + x, 0);
  return t + u + v;
}

export function changedInside(n: i64): string {
  const xs = [1, 2, 3, 4];
  const seen: i64[] = [];
  const last = xs.findLast((x) => {
    seen.push(x);
    if (x === 3) {
      xs.splice(3, 1);
    }
    return x === n;
  });
  const ys = [1, 2, 3];
  const twice = ys.flatMap((y) => {
    if (y < 3) {
      ys.push(y + 10);
    }
    return [y, y * 2];
  });
  const right = ys.reduceRight((t, y) => {
    ys.pop();
    return t + y;
  }, 0);
  return `${seen.join()} ${last ?? -1} ${twice.join()} ${ys.join()} ${right}`;
}

export function thrownInside(n: i64): string {
  const xs = [1, 2, 3];
  try {
    const ys = xs.flatMap((x) => {
      if (x === n) {
        throw new Error(`at ${x}`);
      }
      return [x];
    });
    return ys.join();
  } catch (e) {
    return String(e);
  }
}

export async function awaited(id: i64): Promise<string> {
  const xs = [1, 2, 3];
  xs.unshift(id);
  const n = await loadNum(id);
  xs.splice(1, 1, n, n);
  return xs.concat([n]).join();
}
function said(n: i64): i64 {
  console.log(`said ${n}`);
  return n;
}
export function lengthBeforeValue(n: i64): i64 {
  return new Array(said(n) - 2).fill(said(1)).length;
}
export function lengthAsNumber(n: number): i64 {
  return new Array<string>(n * 2).fill("a").length;
}
