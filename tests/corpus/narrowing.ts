type Size = "small" | "medium" | "large";
type Item = { name: string; count: i64; note: string | null; size: Size; next: i64 | null };
type Shape = { kind: "box"; w: i64; h: i64 } | { kind: "dot"; at: i64 } | { kind: "text"; body: string };

function sizeOf(n: i64): Size {
  if (n % 3 === 0) {
    return "small";
  }
  return n % 3 === 1 ? "medium" : "large";
}

function item(n: i64): Item {
  return {
    name: n % 4 === 0 ? "" : `i${n}`,
    count: n % 3,
    note: n % 2 === 0 ? null : n % 5 === 0 ? "" : `n${n}`,
    size: sizeOf(n),
    next: n % 3 === 0 ? null : n % 7,
  };
}

function shape(n: i64): Shape {
  if (n % 3 === 0) {
    return { kind: "box", w: n, h: 2 };
  }
  return n % 3 === 1 ? { kind: "dot", at: n } : { kind: "text", body: `t${n}` };
}

function clear(it: Item): void {
  it.note = "z";
  it.next = null;
}

function near(n: i64): i64 {
  return n % 50;
}

export function truth(n: i64): string {
  const it = item(near(n));
  let out = "";
  if (it.name) {
    out += "a";
  }
  if (!it.count) {
    out += "b";
  }
  if (it.note !== null) {
    out += it.note;
  }
  if (it.next === null) {
    out += "c";
  }
  while (it.count) {
    it.count -= it.count > 0 ? 1 : -1;
    out += "d";
  }
  return out + (it.name && it.note !== null ? it.note : "-");
}

export function sides(n: i64): string {
  const it = item(near(n));
  const name = it.name || "none";
  const note = (it.note ?? it.name) || "nothing";
  const next = (it.next ?? it.count) || 9;
  const both = it.name && it.note;
  const last = (it.next ?? it.count) || near(n);
  return `${name} ${note} ${next} ${both ?? "null"} ${last} ${it.note === null} ${!!it.count}`;
}

export function floats(x: f64): string {
  const y = x || 1.5;
  const z = x && x * 2;
  return `${y} ${z} ${x ? "t" : "f"} ${!(x - x)}`;
}

export function equals(n: i64): string {
  const a = item(near(n));
  const b = item(near(n) + 5);
  let out = `${a.note === b.note} ${a.next === b.next} ${a.note === "n1"} ${b.next === 1} ${a.note !== a.name}`;
  if (a.note === "n1") {
    out += `${a.note.length}`;
  }
  if (a.next == null) {
    out += " n";
  }
  if (b.note != null && b.next !== null) {
    out += ` ${b.note} ${b.next + 1}`;
  }
  if (a.note === b.name) {
    out += a.note;
  }
  return out;
}

export function present(n: i64): i64 {
  const xs = [n % 7, n % 5];
  const it = item(near(n));
  let sum = xs[0]! + xs[1]!;
  if (it.next !== null) {
    sum += it.next!;
  }
  return sum;
}

export function absent(n: i64): i64 {
  return item(near(n)).next!;
}

export function leaves(n: i64): string {
  const it = item(near(n));
  if (it.note === null || it.note === "") {
    return "none";
  }
  if (it.size !== "small" && it.count > 0) {
    return `${it.size} ${it.note}`;
  }
  const s = shape(near(n));
  if (s.kind === "text" || (s.kind === "box" && s.w > 9)) {
    return s.kind === "box" ? `${s.w}` : s.body;
  }
  return s.kind === "dot" ? `${s.at}` : `${s.h}`;
}

export function changed(n: i64): string {
  const it = item(near(n));
  if (it.note === null) {
    return "null";
  }
  clear(it);
  return it.note || "empty";
}

export function spots(n: i64): string {
  const xs: (string | null)[] = [item(near(n)).note, "b"];
  let out = "";
  if (xs[0] !== null) {
    out += `${xs[0].length}`;
  }
  xs[0] = "new";
  out += xs[0];
  for (let i = 0; i < 3; i++) {
    const at = i;
    if (xs[at] !== null) {
      out += xs[at];
    }
  }
  return out;
}

export function rounds(n: i64): string {
  let last: string | null = null;
  let out = "";
  for (let i = 0; i < 6; i++) {
    if (last !== null) {
      out += last;
    }
    const note: string | null = item(near(n) + i).note;
    if (note === null) {
      continue;
    }
    last = note;
    if (i > 4) {
      break;
    }
  }
  return `${out}/${last ?? "none"}`;
}

export function kept(n: i64): i64 {
  let from = item(near(n)).next;
  if (n % 2 === 0) {
    from = 3;
  }
  if (from === null) {
    return 0;
  }
  return [1, 2, 3].map((x) => x * from).reduce((a, b) => a + b, 0);
}

export function sizes(n: i64): string {
  const s = sizeOf(near(n));
  switch (s) {
    case "small":
      return s;
    case "medium":
      return `${s}!`;
    default:
      return `${s}${s.length}`;
  }
}

export function lists(n: i64): string {
  const marks = [n % 2, n % 3, 1].map((x) => (x > 0 ? "yes" : "no"));
  const ones = [n % 2, n % 3].map((x) => (x > 0 ? 1 : 0));
  const back: string[] = marks;
  back.push("more");
  const pick = () => (n > 3 ? "big" : "small");
  let word = pick();
  word += pick() === "big" ? "!" : "?";
  return `${marks.join(",")} ${ones[0] ?? 7} ${word} ${marks.includes("no")}`;
}

export function order(n: i64): string {
  let out = "";
  const say = (s: string, b: boolean): boolean => {
    out += s;
    return b;
  };
  const x = (say("a", n > 0) && say("b", n > 5)) || say("c", n > 9);
  const y = say("d", x) || (say("e", n < 3) && say("f", true));
  return `${out} ${x} ${y}`;
}
