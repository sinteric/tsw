use harness::Checker;

const PROGRAMS: &[(&str, &str)] = &[
    (
        "after the last await",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  const a = await loadNum(k);
  const b = await loadNum(a);
  later(() => a + b);
  later(() => b - k);
  return a;
}",
    ),
    (
        "in a loop with no await",
        "declare function laterWith(f: (n: i64) => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  const base = await loadNum(k);
  const xs = [1, 2, 3];
  for (const x of xs) {
    laterWith((n) => n * x + base);
  }
  return base;
}",
    ),
    (
        "in a branch after the wait",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  let v = 0;
  if (k > 2) {
    v = await loadNum(k);
    const got = v;
    later(() => got);
  } else {
    later(() => k);
  }
  return v;
}",
    ),
    (
        "an async method",
        "declare function laterText(f: () => string): void;
declare function loadNum(k: i64): Promise<i64>;

class Cart {
  name: string = \"cart\";

  async fill(k: i64): Promise<i64> {
    const n = await loadNum(k);
    const label = `${this.name}:${n}`;
    laterText(() => label);
    return n;
  }
}

export async function arm(k: i64): Promise<i64> {
  const c = new Cart();
  const n = await c.fill(k);
  return n;
}",
    ),
    (
        "a kept async function hands one over",
        "declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  laterAsync(async () => {
    const n = await loadNum(k);
    later(() => n * 2);
    return n;
  });
}",
    ),
    (
        "in a branch disjoint from an await",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  if (k > 2) {
    later(() => k * 3);
    return k;
  } else {
    const n = await loadNum(k);
    return n;
  }
}",
    ),
    (
        "before an early return preceding an await",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  if (k > 2) {
    later(() => k * 5);
    return k;
  }
  const n = await loadNum(k);
  return n;
}",
    ),
    (
        "before a later await",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  later(() => k);
  const n = await loadNum(k);
  return n;
}",
    ),
    (
        "in a loop that waits",
        "declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  let i = 0;
  let s = 0;
  while (i < k) {
    const n = await loadNum(i);
    later(() => n);
    s = s + n;
    i = i + 1;
  }
  return s;
}",
    ),
    (
        "a kept async function before its wait",
        "declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function loadNum(k: i64): Promise<i64>;

export function arm(k: i64): void {
  laterAsync(async () => {
    later(() => k);
    const n = await loadNum(k);
    return n;
  });
}",
    ),
];

#[test]
fn handing_over_before_or_after_a_wait_matches_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in PROGRAMS {
        match c.check(src) {
            Ok(r) => assert!(r.calls > 0, "{name}: no calls"),
            Err(m) => panic!("{name}: {m}"),
        }
    }
}
