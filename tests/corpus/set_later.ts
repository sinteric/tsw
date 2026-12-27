declare function askLater(k: i64): Promise<i64>;

type Spot = { x: i64; y: i64 };

export function days(n: i64): string {
  let day: string;
  let weight: number, spot: Spot;
  if (n % 3 === 0) {
    day = "mon";
    weight = 1;
    spot = { x: 1, y: 2 };
  } else if (n % 3 === 1) {
    day = "tue";
    weight = 2.5;
    spot = { x: 3, y: 4 };
  } else {
    return "none";
  }
  spot.x += 1;
  return `${day} ${weight} ${spot.x}`;
}

export function chosen(n: i64): string {
  let name: string;
  let all: i64[];
  switch (n % 4) {
    case 0:
      name = "zero";
      all = [];
      break;
    case 1:
    case 2:
      name = "few";
      all = [1, 2];
      break;
    default:
      name = "many";
      all = [1, 2, 3];
  }
  all.push(9);
  return `${name} ${all.length}`;
}

export function tried(n: i64): string {
  let got: i64;
  try {
    if (n > 5) throw new Error("big");
    got = n;
  } catch {
    got = -1;
  }
  let last: string;
  try {
    got += 1;
  } finally {
    last = `${got}`;
  }
  return last;
}

export function rounds(n: i64): i64 {
  let all = 0;
  for (let i = 0; i < n % 9; i++) {
    let part: i64;
    let text: string | null;
    if (i % 2 === 0) {
      part = i;
      text = null;
    } else {
      part = -1;
      text = "odd";
    }
    if (part > 5) continue;
    all += part * 10 + (text === null ? 0 : text.length);
  }
  let last: i64;
  do {
    last = all;
    all = 0;
  } while (all > 0);
  return last;
}

export function closures(n: i64): i64 {
  let kept: i64;
  kept = n % 100;
  const read = () => kept + 1;
  kept += 5;
  let set: i64;
  const put = (x: i64): i64 => {
    set = x;
    set += 1;
    return set;
  };
  const a = put(4);
  set = 7;
  return read() + a + put(set) + set;
}

export function many(): string {
  let words: Map<string, i64>;
  let seen: Set<string>;
  let price: decimal;
  let kind: "a" | "b";
  let step: 1 | 2;
  let either: string | i64;
  let pair: [i64, string];
  let on: (x: i64) => i64;
  words = new Map([["a", 1]]);
  seen = new Set(words.keys());
  price = decimal("1.50");
  kind = words.size > 0 ? "a" : "b";
  step = kind === "a" ? 2 : 1;
  either = 4;
  either += step;
  pair = [either, "p"];
  on = (x) => x * step;
  return `${seen.size} ${price} ${kind} ${on(3)} ${pair[0]} ${pair[1]}`;
}

export function parted(n: i64): i64 {
  let x: i64;
  let y: i64;
  ({ x, y } = { x: n % 10, y: 2 });
  [x, y] = [y, x];
  return x * 10 + y;
}

export function left(n: i64): i64 {
  let found: i64;
  search: {
    for (const x of [3, 5, 8]) {
      if (x > n) {
        found = x;
        break search;
      }
    }
    found = -1;
  }
  return found;
}

function* parts(n: i64): Generator<string> {
  let text: string;
  yield "start";
  text = `n${n % 10}`;
  yield text;
}

export function made(n: i64): string {
  return [...parts(n)].join(",");
}

export async function waited(n: i64): Promise<string> {
  let got: i64;
  let text: string;
  if (n > 0) {
    got = await askLater(n);
    text = "asked";
  } else {
    text = "not asked";
    got = 0;
  }
  const more = await askLater(got);
  return `${text} ${got} ${more}`;
}

export function declared(n: i64): i64 {
  let step: i64;
  let start: i64;
  function next(k: i64): i64 {
    return start + k * step;
  }
  function far(k: i64): i64 {
    return k > 3 ? next(k) : far(k + 1);
  }
  step = (n % 7) + 1;
  if (n > 0) {
    start = 1;
  } else {
    start = -1;
  }
  const a = next(2) + far(0);
  step += 1;
  change();
  return a * 1000 + next(2) + far(0);
  function change() {
    start -= n % 5;
  }
}

export async function declared_async(n: i64): Promise<i64> {
  let total: i64;
  total = n % 10;
  async function add(k: i64) {
    total += await askLater(k);
  }
  await add(1);
  await add(2);
  return total;
}
