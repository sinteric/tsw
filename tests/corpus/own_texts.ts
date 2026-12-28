class Mark {
  constructor(
    readonly a: i64,
    readonly log: string[] = [],
  ) {}
  toString() {
    this.log.push(`m${this.a}`);
    return `M${this.a}`;
  }
}

class Pair {
  constructor(
    readonly x: Mark,
    readonly y: Mark | null = null,
  ) {}
  toString(): string {
    return `(${this.x}, ${this.y ?? "none"})`;
  }
}

export function marked(): string {
  const m = new Mark(1);
  return (
    `${m} and ${m}` +
    String(m) +
    [new Mark(2), m].map(String).join("+") +
    m.log.join() +
    `${new Pair(m)}${new Pair(m, m)}`
  );
}

interface Named {
  toString(): string;
  id: i64;
}
const show = (n: Named): string => `<${n}>`;

class Named1 {
  id = 3;
  toString(): string {
    return "q" + `${this.id}`;
  }
}

export function named(): string {
  return show(new Named1()) + show({ id: 1, toString: () => "lit" });
}

class E1 extends Error {
  code = 7;
  toString(): string {
    return `E1 ${this.message} ${this.code}`;
  }
}

class E2 extends E1 {
  extra = "z";
}

class E3 extends Error {}

class E4 extends E3 {
  toString() {
    return "four " + this.message;
  }
}

function made(i: i64): Error {
  return i === 0
    ? new E1("a")
    : i === 1
      ? new E2("b")
      : i === 2
        ? new E3("c")
        : i === 3
          ? new E4("d")
          : new Error("e");
}

export function thrown(): string {
  let out = "";
  for (let i = 0; i < 5; i++) {
    out += `${made(i)};`;
    try {
      throw made(i);
    } catch (e) {
      out += String(e) + `|`;
      if (e instanceof Error) out += `${e}!`;
      if (e instanceof E3) out += `${e}?`;
    }
  }
  return out;
}

export function anything(): string {
  const u: unknown[] = [new Mark(4), new E4("u"), new E2("v"), new E3("w"), 1, "s"];
  return u.map(String).join();
}

class Box<T> {
  constructor(readonly v: T) {}
  toString(): string {
    return `G ${this.v}`;
  }
}

export function boxed(): string {
  return `${new Box("a")} ${new Box(1)}` + `${new Box(1.5)}`;
}

function join<T>(xs: T[]): string {
  return xs.map((x) => `${x}`).join("/");
}

export function joined(): string {
  return join([new Mark(1), new Mark(2)]) + join([1, 2]);
}

function p(i: i64): Mark | string | i64 | boolean {
  return i === 0 ? new Mark(1) : i === 1 ? "s" : i === 2 ? 5 : true;
}

function q(i: i64): Error | string {
  return i === 0 ? new E1("a") : i === 1 ? "s" : new Error("b");
}

export function mixed(): string {
  let out = "";
  for (let i = 0; i < 4; i++) out += `${p(i)},${String(q(i))};`;
  return out;
}

function r(i: i64): Mark | null {
  return i > 0 ? new Mark(i) : null;
}

export function missing(): string {
  return `${r(0) ?? "none"} ${r(3) ?? "none"} ${r(0) ?? 1.5}`;
}

export function looked(): string {
  const m = new Map<string, Mark>([["a", new Mark(4)]]);
  return `${m.get("a") ?? "-"}${m.get("b") ?? "-"}`;
}
type D = Temporal.PlainDate | string;

export function dated(): string {
  const d: D[] = [Temporal.PlainDate.from("2026-01-02"), "x"];
  return d.map((x) => `${x}`).join();
}

class Told {
  constructor(
    readonly f: i64,
    readonly all: Told[] = [],
  ) {}
  toString(): string {
    if (this.f === 7) throw new Error("seven");
    this.all.push(this);
    return `<${this.f}>`;
  }
}
interface Said {
  toString(): string;
  id: i64;
}
export function joined_own(n: i64): string {
  const seen: Told[] = [];
  const all = [new Told(1, seen), new Told(n, seen)];
  let out = "";
  try {
    out = all.join("+");
  } catch (e) {
    out = "!" + (e as Error).message;
  }
  return out + seen.length.toString() + all.toReversed().join();
}
export function joined_kinds(): string {
  const ns: Said[] = [
    { id: 1, toString: () => "lit" },
    { id: 2, toString: () => "b" },
  ];
  const es = [new Error("a"), new RangeError("b")];
  const ds = [Temporal.PlainDate.from("2026-01-02")];
  const ms: (string | Told)[] = ["x", new Told(3)];
  return ns.join(" ") + es.join() + ds.join() + ms.map((m) => `${m}`).join();
}
export function joined_growing(): string {
  const all: Told[] = [];
  for (let i = 0; i < 3; i++) all.push(new Told(i, all));
  return all.join() + all.length.toString();
}
