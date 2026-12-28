declare function later(f: () => i64): void;
declare function loadNum(id: i64): Promise<i64>;

const PLANS = {
  free: { price: 0, seats: 1, tags: ["a"], note: "x", deep: { on: true, at: [1, 2] } },
  pro: { price: 9.5, seats: 5, tags: ["b", "c"], note: "y", deep: { on: false, at: [2.5, 3] } },
  team: { seats: 50, price: 20, tags: ["a"], note: "x", deep: { at: [4], on: true } },
} as const;
const PLAIN = { free: { price: 0, seats: 1 }, pro: { price: 9.5, seats: 5 } };
const SMALL = { p: 1, q: "a", at: { x: 1, y: 2 } } as const;
const LARGE = { q: "b", at: { y: 2.5, x: 3 }, p: 2.5 } as const;
const SIZES = { small: SMALL, large: LARGE } as const;
const MARKS = { low: { max: 10, mark: "-" }, high: { max: 1e3, mark: "+" } } satisfies Record<string, { max: number; mark: string }>;

type Plan = keyof typeof PLANS;

function plan(n: i64): Plan {
  return n % 3 === 0 ? "free" : n % 2 === 0 ? "pro" : "team";
}

export function row(n: i64): string {
  const { price, seats, deep, ...rest } = PLANS[plan(n)];
  return `${price}/${seats}/${deep.on}/${deep.at.join("+")}/${rest.note}/${rest.tags.join()}`;
}

export function cost(n: i64): number {
  return PLANS[plan(n)].price * 3 + PLAIN[n > 0 ? "free" : "pro"].price / 2;
}

export function chosen(n: i64): string {
  const one = n > 1 ? PLANS.free : PLANS.pro;
  const maybe = n > 2 ? SIZES.small : null;
  const size = maybe ?? SIZES.large;
  return `${one.price} ${one.deep.at.length} ${size.p} ${size.q} ${size.at.x / 2} ${size.at.y}`;
}

export function either(n: i64): string {
  const none = n > 2 ? ({ p: 4, r: "l" } as const) : null;
  const one = n > 1 ? none : ({ r: "m", p: 5 } as const);
  const got = one ?? ({ r: "n", p: 0.75 } as const);
  return `${got.p / 2}${got.r}`;
}

export function listed(n: i64): string {
  let sum = 0;
  for (const s of [LARGE, SMALL, { p: 7, q: "c", at: { x: n % 5, y: 1 } } as const]) sum += s.p + s.at.x;
  const all = [PLANS.team, PLANS.free, PLANS.pro].filter((p) => p.seats > 1);
  return `${sum} ${all.map((p) => p.price).join()} ${all.includes(PLANS.pro)} ${all[0] === PLANS.team}`;
}

export function local(n: i64): string {
  const steps = { up: { by: 1, name: "u" }, half: { name: "h", by: 0.5 } } as const;
  const own = { up: { by: 1 }, half: { by: 0.25 } };
  const key = n % 2 === 0 ? "up" : "half";
  own[key].by += 1;
  return `${steps[key].by}${steps[key].name}${own.up.by}${own.half.by}`;
}

function size(n: i64) {
  if (n > 5) return SIZES.small;
  if (n > 2) return { p: 8, q: "z", at: { x: 1.5, y: 0 } } as const;
  return SIZES.large;
}

export function given(n: i64): string {
  const s = size(n);
  return `${s.p * 2}${s.q}${s.at.x}`;
}

export function marks(n: i64): string {
  const key = n > 0 ? "low" : "high";
  return `${MARKS[key].mark}${MARKS[key].max / 4}`;
}

export function kept(n: i64): i64 {
  const p = PLANS[plan(n)];
  later(() => p.seats + p.deep.at.length + PLANS[plan(n + 1)].seats);
  return p.seats;
}

export async function waited(n: i64): Promise<string> {
  const p = PLANS[plan(n)];
  const got = await loadNum(n);
  return `${p.price}${p.tags.join()}${got}${PLANS[plan(got)].price}`;
}
