type Mode = "auto" | "none";
type Size = Mode | number;
type Pt = { x: number; y: number };
class Cat {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
  say(): string {
    return "meow " + this.name;
  }
}

class Dog {
  name: string;
  age: number;
  constructor(name: string) {
    this.name = name;
    this.age = 3;
  }
}

type Pet = Cat | Dog;
type Anything = string | number | boolean | Pt | i64[] | ((n: i64) => i64) | null;

const SIZES: Size[] = ["auto", 1, 2.5, "none", -3];
const TABLE: { name: string; size: Size; pick: string | string[] | null }[] = [
  { name: "a", size: "auto", pick: ["x", "y"] },
  { name: "b", size: 4, pick: "z" },
  { name: "c", size: "none", pick: null },
];

function px(s: Size): string {
  if (s === "auto") return "auto!";
  if (typeof s === "number") return s.toFixed(1) + "px";
  return s;
}

function pet(p: Pet): string {
  if (p instanceof Cat) return p.say();
  return p.name + p.age.toString();
}

function what(a: Anything): string {
  if (a == null) return "nothing";
  if (typeof a === "function") return "f" + a(4).toString();
  if (typeof a === "object") {
    if (Array.isArray(a)) return "l" + a.length.toString();
    return "p" + a.x.toString();
  }
  if (typeof a !== "string" && typeof a !== "number") return a ? "T" : "F";
  return `${typeof a}${a}`;
}

export function constants(n: i64): string {
  let out = "";
  for (const s of SIZES) out += px(s) + ";";
  for (const t of TABLE) {
    out += t.name + px(t.size);
    const p = t.pick;
    if (p !== null) out += typeof p === "string" ? p : p.join("+");
  }
  return out;
}

export function classes(n: i64): string {
  const pets: Pet[] = [new Cat("tom"), new Dog("rex")];
  return pets.map(pet).join(",");
}

export function everyKind(n: i64): string {
  const all: Anything[] = ["s", 1.5, true, false, { x: 3, y: 4 }, [n, n, n], (k) => k * n, null, n];
  return all.map(what).join(" ");
}

export function keys(n: i64): string {
  const m = new Map<string | number, i64>();
  m.set("1", 1);
  m.set(1, 2);
  m.set(0, 3);
  m.set(-0, 4);
  m.set(0 / 0, 5);
  m.set(0 / 0, 6);
  for (let i = 0; i < 20; i++) m.set(i, i);
  for (let i = 0; i < 20; i++) m.set(`${i}`, i * 2);
  let out = "";
  for (const [k, v] of m) out += `${typeof k}:${k}=${v} `;
  const s = new Set<string | i64>(["a", 1, "a", 1, n]);
  return out + s.size.toString() + s.has(n).toString() + s.has("b").toString();
}

export function equality(n: i64): string {
  const a: string | number = n > 2 ? "x" : 5;
  const b: string | number = n > 1 ? "x" : 5;
  const c: string | number | null = n > 0 ? b : null;
  return `${a === b} ${a !== b} ${a === "x"} ${5 === a} ${c === a} ${c !== a} ${c === 5}`;
}

function first<T>(xs: T[], or: T): T {
  return xs.length > 0 ? xs[0]! : or;
}

export function generic(n: i64): string {
  const f = first<string | number>([], n);
  const g = first<string | number>(["q", 1], n);
  return `${f} ${g}`;
}

export function changedInLoop(n: i64): string {
  let v: string | number | boolean = "a";
  let out = "";
  for (let i = 0; i < 5; i++) {
    if (typeof v === "string") {
      out += v + ".";
      v = i;
    } else if (typeof v === "number") {
      out += v.toFixed(2);
      v = i > 2;
    } else {
      out += v ? "Y" : "N";
      v = "b" + out;
    }
  }
  return out;
}

function late(on: boolean): string | number {
  return on ? "yes" : 0.5;
}

export function returned(n: i64): string {
  const x = late(n > 1);
  switch (typeof x) {
    case "string":
      return x.toUpperCase();
    case "number":
      return x.toFixed(3);
  }
}

export function lists(n: i64): string {
  const all: (string | number)[] = ["a", 1, 2.5, "b"];
  all.push(n);
  const t = all.map((x) => typeof x);
  return all.join(",") + t.join(",") + all.includes("b").toString() + all.indexOf(2.5).toString();
}

type Held = (() => i64) | readonly i64[] | null;

const HELD: readonly Held[] = [null, [1]];

export function word_of_nothing(n: i64): string {
  const v: Held = HELD[n] ?? null;
  const few: (() => i64) | string | null = n > 5 ? "a" : null;
  const maybe = HELD.find((x) => typeof x === "function");
  return `${typeof v} ${typeof few} ${typeof maybe}`;
}
