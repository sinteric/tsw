declare class Item {
  price(): i64;
  stock(): i64;
}

declare function getNum(k: i64): i64;
declare function paintNow(f: (x: i64) => i64): i64;
declare function paintItem(k: i64, f: (it: Item) => i64): i64;
declare function later(f: () => i64): void;
declare function laterWith(f: (x: i64) => i64): void;
declare function laterText(f: () => string): void;
declare function laterVoid(f: () => void): void;
declare function paintText(f: (s: string) => i64): i64;
declare function laterHear(f: (s: string) => string): void;

type Line = { name: string; qty: i64 };

function add(a: i64, b: i64): i64 {
  return a + b;
}

function twice(x: i64): i64 {
  return x * 2;
}

function total(lines: readonly Readonly<Line>[]): i64 {
  return lines.reduce((s, l) => s + l.qty, 0);
}

export function paintCaptures(n: i64): i64 {
  const base = n * 10;
  return paintNow((x) => x + base);
}

export function paintTop(n: i64): i64 {
  return paintNow(twice) + n;
}

export function paintBlock(n: i64): i64 {
  const lim = n;
  return paintNow((x: i64): i64 => {
    if (x > lim) {
      return x * 100;
    }
    let t = 0;
    for (let i = 0; i < x; i++) {
      t += i;
    }
    return t;
  });
}

export function paintOverflow(n: i64): i64 {
  const big = 9223372036854775000;
  return paintNow((x) => big + x * n);
}

export function paintNested(n: i64): i64 {
  const xs = [n, n + 1, n + 2];
  return paintNow((x) => xs.map((v) => v * x).reduce((a, b) => a + b, 0));
}

export function paintTwiceInOne(n: i64): i64 {
  const a = paintNow((x) => x + n);
  const b = paintNow((x) => x - n);
  return a + b;
}

export function itemPainter(k: i64): i64 {
  const extra = k;
  return paintItem(k, (it) => it.price() * it.stock() + extra);
}

export function keepOne(n: i64): i64 {
  const item = n * 3;
  later(() => add(item, 1));
  return n;
}

export function keepMany(n: i64): i64 {
  for (let i = 0; i < 3; i++) {
    const at = i + n;
    later(() => at * at);
  }
  laterWith((x) => x + n);
  laterWith(twice);
  return 0;
}

export function keepText(n: i64): i64 {
  const who = `user ${n}`;
  const x = 1.5;
  laterText(() => `${who} has ${x * 2.0}`);
  return 1;
}

export function keepObject(n: i64): i64 {
  const lines: Line[] = [
    { name: "a", qty: n },
    { name: "b", qty: n + 4 },
  ];
  const first = lines[0] ?? { name: "none", qty: 0 };
  later(() => total(lines) + first.qty);
  laterText(() => lines.map((l) => l.name).reduce((a, b) => a + b, ""));
  return lines.length;
}

export function keepShared(n: i64): i64 {
  const lines: Line[] = [
    { name: "a", qty: n },
    { name: "b", qty: 2 },
  ];
  later(() => total(lines));
  later(() => total(lines) * 10);
  later(() => lines.length + n);
  later(() => total(lines) + 100);
  return 4;
}

export function keepSeesEnd(n: i64): i64 {
  const xs: i64[] = [];
  later(() => xs.length);
  for (let i = 0; i < n; i++) {
    xs.push(i);
  }
  return 0;
}

export function keepTrap(n: i64): i64 {
  const lim = n;
  later(() => {
    assert(lim < 5);
    return lim;
  });
  later(() => lim + 1);
  return 0;
}

export function keepChain(n: i64): i64 {
  const k = n;
  laterVoid(() => {
    const j = k + 1;
    later(() => j * 7);
    laterVoid(() => {
      later(() => getNum(j));
    });
  });
  return k;
}

export function keepFromPainter(n: i64): i64 {
  return paintNow((x) => {
    const y = x + n;
    later(() => y);
    return y;
  });
}

export function keepNullable(n: i64): i64 {
  const xs = [n, 2];
  const got = xs[n];
  const s: string | null = n > 2 ? `big ${n}` : null;
  later(() => got ?? -1);
  laterText(() => s ?? "small");
  return 0;
}

export function keepInLoopBody(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const v = i;
    sum += v;
    later(() => v + 100);
  }
  return sum;
}

export function trapBeforeKeep(n: i64): i64 {
  const k = n;
  later(() => k);
  assert(n < 3);
  return k;
}

class Counter {
  step: i64;
  constructor(step: i64) {
    this.step = step;
  }
  arm(): void {
    const s = this.step;
    later(() => s * 3);
  }
}

export function fromMethod(n: i64): i64 {
  const c = new Counter(n);
  c.arm();
  return n;
}

export function paintTextLength(n: i64): i64 {
  return paintText((s) => s.length * n);
}

export function paintTextCompare(n: i64): i64 {
  const want = "가나 abc";
  return paintText((s: string): i64 => {
    if (s === want) {
      return n;
    }
    if (s === "") {
      return n * 100;
    }
    return -1;
  });
}

export function paintTextJoin(n: i64): i64 {
  const tag = `#${n}`;
  return paintText((s) => {
    const joined = s + tag + s;
    laterText(() => joined);
    later(() => joined.length);
    return joined.length;
  });
}

export function hearEcho(n: i64): i64 {
  laterHear((s) => s);
  return n;
}

export function hearJoin(n: i64): i64 {
  const who = `user ${n}`;
  laterHear((s) => `${who}: [${s}] ${s.length}`);
  laterHear((s: string): string => (s === "" ? "empty" : s + "!" + who));
  return n;
}

function shout(s: string): string {
  return s + s;
}

export function hearTop(n: i64): i64 {
  laterHear(shout);
  return n;
}

export function hearKeeps(n: i64): i64 {
  const base = n;
  laterHear((s) => {
    const t = s + "?";
    later(() => t.length + base);
    laterText(() => t + t);
    return t;
  });
  return 0;
}
