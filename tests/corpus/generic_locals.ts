type Row = { id: i64; name: string };

declare function loadNum(k: i64): Promise<i64>;

function around<T>(xs: T[], show: (x: T) => string): string {
  const last = <U,>(ys: U[]): U | null => ys[ys.length - 1];
  const beside = <U,>(y: U, x: T): string => `${xs.length}${show(x)}`;
  function shadowed<T>(x: T): T[] {
    return [x, x];
  }
  const x = last(xs);
  if (x === null) {
    return "none";
  }
  return `${beside("a", x)} ${beside(1, x)} ${shadowed("s").length} ${shadowed(xs).length}`;
}

class Shop {
  private rows: Row[] = [];
  private asked: i64 = 0;
  constructor(rows: Row[]) {
    this.rows = rows;
  }
  told(): string {
    const by = <K extends keyof Row>(k: K, x: Row[K]): i64 => {
      this.asked += 1;
      return this.rows.filter((r) => r[k] === x).length;
    };
    return `${by("id", 1)} ${by("name", "b")} ${by("name", "c")} ${this.asked}`;
  }
}

export function plain(n: i64): string {
  const id = <T,>(x: T): T => x;
  function twice<T>(x: T): T[] {
    return [x, x];
  }
  const inner = <T,>(x: T): i64 => twice(x).length + n;
  return `${id("a")} ${id(n)} ${twice(id(true)).join()} ${inner("a")} ${inner(1.5)}`;
}

export function captures(n: i64): string {
  let calls = 0;
  const seen: string[] = [];
  const note = <T,>(x: T, show: (x: T) => string): T => {
    calls += 1;
    seen.push(show(x));
    return x;
  };
  const a = note(n, (x) => `#${x}`);
  const b = note("b", (x) => x);
  const all = [1, 2].map((x) => note(x + a, (x) => `${x}`));
  const later = () => note(a, (x) => `${x}!`) + n;
  return `${a}${b} ${all.join()} ${later()} ${calls} ${seen.join("|")}`;
}

export function itself(n: i64): string {
  const steps: i64[] = [];
  function deep<T>(x: T, left: i64): T[] {
    steps.push(left);
    return left <= 0 ? [] : [x, ...deep<T>(x, left - 1)];
  }
  function free<T>(x: T, left: i64): i64 {
    return left <= 0 ? 0 : 1 + free("other", left - 1);
  }
  return `${deep("a", 3).join("")} ${deep(n, 2).length} ${steps.join()} ${free(1, 4)}`;
}

export function narrowed(n: i64): i64 {
  const row: Row | null = n > 0 ? { id: n, name: "r" } : null;
  if (row === null) {
    return -1;
  }
  const add = <T extends { id: i64 }>(x: T): i64 => x.id + row.id;
  return add(row) + add({ id: 5, more: "x" });
}

export function loops(n: i64): string {
  const out: string[] = [];
  for (let i = 0; i < 3; i++) {
    const at = i * n;
    const put = <T extends string | i64>(x: T): void => {
      out.push(typeof x === "string" ? `${at}${x}` : `${x}:${at}`);
    };
    put("a");
    put(i);
  }
  return out.join();
}

export function nested(n: i64): string {
  const outer = <T,>(x: T, show: (x: T) => string): string => {
    const inner = <U,>(y: U, x: T): string => `${n}${show(x)}`;
    return inner("a", x) + inner(1, x);
  };
  return outer("t", (x) => x) + outer(n, (x) => `${x * 2}`);
}

export function generics(n: i64): string {
  return `${around([n, 2], (x) => `${x}`)} ${around(["a"], (x) => x)} ${around<Row>([], (r) => r.name)}`;
}

export function shops(n: i64): string {
  return new Shop([{ id: n, name: "a" }, { id: 1, name: "b" }]).told();
}

export function hoisted(n: i64): string {
  return `${first([n, 2]) ?? 0} ${first(["a"]) ?? "-"}`;
  function first<T>(xs: T[]): T | null {
    return n > 100 ? null : xs[0];
  }
}

export function stops(n: i64): i64 {
  function stop<T>(x: T): never {
    throw new Error(`stopped ${n}`);
  }
  try {
    if (n > 1) {
      stop("a");
    }
    return n;
  } catch (e) {
    return -n;
  }
}

export async function waits(n: i64): Promise<string> {
  const plain = async <T,>(x: T): Promise<T> => {
    await loadNum(1);
    return x;
  };
  let total = 0;
  const kept = async <T,>(x: T, left: i64): Promise<T> => {
    const got = await loadNum(2);
    total += got + n;
    if (left > 0) {
      return await kept(x, left - 1);
    }
    return x;
  };
  const a = await plain("a");
  const b = await plain(n);
  const c = await kept("c", 2);
  const d = await kept({ id: 1 }, 0);
  return `${a}${b}${c}${d.id} ${total}`;
}
