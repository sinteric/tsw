declare function loadNum(n: i64): Promise<i64>;
declare function later(f: () => i64): void;

type Row = { readonly name: string; readonly n: i64; readonly note?: string };
type Wide = { name: string; n: i64; more: i64; tags: string[] };

function small(n: i64): i64 {
  return ((n % 100) + 100) % 100;
}

class Steps {
  #said: string[] = [];
  #count: i64 = 0;
  total: i64 = 0;
  best: i64 | null = null;
  readonly rows: Row[] = [];

  say(word: string): i64 {
    this.#said.push(word);
    this.#count += 1;
    return this.#count;
  }

  async take(word: string, n: i64): Promise<i64> {
    this.say(`${word}<`);
    const got = await loadNum(n);
    this.say(`${word}>`);
    return small(got) + n;
  }

  async text(word: string, n: i64): Promise<string> {
    return `${word}${await this.take(word, n)}`;
  }

  async maybe(word: string, n: i64): Promise<i64 | null> {
    return n % 2 === 0 ? await this.take(word, n) : null;
  }

  async row(name: string, n: i64): Promise<Row> {
    return n > 1 ? { name, n: await this.take(name, n), note: name } : { name, n };
  }

  async yes(word: string, n: i64): Promise<boolean> {
    return (await this.take(word, n)) % 2 === 0;
  }

  all(): string {
    return this.#said.join(" ");
  }
}

export async function sums(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n);
  let sum = k;
  sum += await s.take("a", 1);
  sum = sum + (await s.take("b", 2)) * s.say("c") - (await s.take("d", sum));
  sum -= s.say("e") + (await s.take("f", s.say("g")));
  const both = (await s.take("h", 1)) + (await s.take("i", 2)) + (await s.take("j", 3));
  const back = -(await s.take("k", 4));
  return `${sum} ${both} ${back} ${await s.text("l", k)} ${s.say("m")} ${s.all()}`;
}

export async function choices(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 4;
  const picked = k > 1 ? await s.take("a", k) : s.say("b");
  const other = k > 1 ? s.say("c") : k > 0 ? await s.take("d", k) : (await s.take("e", k)) + (await s.take("f", k));
  const both = (await s.yes("g", k)) && s.say("h") > 3 && (await s.yes("i", k + 1)) && k !== 9;
  const either = k > 2 || (await s.yes("j", k)) || s.say("k") > 9 || (await s.yes("l", k + 1));
  const first = (await s.maybe("m", k)) ?? (await s.maybe("n", k + 1)) ?? s.say("o");
  const second = (await s.maybe("p", k)) ?? 7;
  const none: string = k > 0 ? "" : "none";
  const word = none || s.all().slice(0, k > 1 ? 0 : 2) || (await s.text("q", k)) || "last";
  const last = none && (await s.text("r", k));
  return `${picked} ${other} ${both} ${either} ${first} ${second} ${word} ${last} ${s.all()}`;
}

export async function parts(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 5;
  const list: i64[] = [s.say("a"), await s.take("b", k), s.say("c"), await s.take("d", k + 1)];
  const more = [...list, await s.take("e", 1), ...list, s.say("f"), ...(await grown(s, list)), list.length];
  const base: Wide = { name: "base", n: k, more: 1, tags: ["x"] };
  const made: Wide = { ...base, n: await changed(s, base), tags: [...base.tags, await s.text("g", k)] };
  const plain = { x: s.say("h"), y: await s.take("i", 2), z: { w: await s.take("j", 3) } };
  const at = more[await s.take("k", 0)] ?? -1;
  const put = Math.max(s.say("l"), await s.take("m", k), s.say("n"));
  const name = (await s.row("o", k)).name.toUpperCase();
  const { n: own, note = "no note" } = await s.row("p", k);
  const [p, q] = [await s.take("q", 1), await s.text("r", 2)];
  return `${list.join()} ${more.join()} ${made.name} ${made.n} ${made.more} ${made.tags.join()} ${base.n} ${plain.x} ${plain.y} ${plain.z.w} ${at} ${put} ${name} ${own} ${note} ${p} ${q} ${s.all()}`;
}

async function grown(s: Steps, list: i64[]): Promise<i64[]> {
  const n = await s.take("grown", list.length);
  list.push(n);
  return [n, n + 1];
}

async function changed(s: Steps, base: Wide): Promise<i64> {
  base.more = 50;
  base.tags = ["y"];
  const n = await s.take("changed", 2);
  base.name = "changed";
  return n;
}

export async function puts(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 3;
  s.total = await s.take("a", k);
  const xs = [k, 1, 2];
  xs[s.say("b") - s.say("c") + 1] = await s.take("d", 1);
  xs[(await s.take("e", 0)) % 3] = await s.take("f", 2);
  xs[(await s.take("e2", 0)) % 3] += s.say("e3");
  s.best ??= await s.maybe("g", k);
  s.best ??= await s.take("h", k);
  s.best ??= await s.take("i", k);
  let word = k > 0 ? "" : "set";
  word ||= await s.text("j", k);
  word &&= await s.text("k", k);
  const ages = new Map<string, i64>();
  ages.set(await s.text("l", k), await s.take("m", k));
  s.rows.push(await s.row("n", k), await s.row("o", k + 1));
  let a = 0 as i64;
  a = await s.take("p", 1), s.say("q"), (a += await s.take("r", 1));
  const b = await s.take("s", a), c = await s.take("t", b);
  return `${s.total} ${xs.join()} ${s.best} ${word} ${[...ages.keys()].join()} ${s.rows.map((r) => r.n).join()} ${a} ${b} ${c} ${s.all()}`;
}

export async function loops(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 4;
  let left = k + 2;
  let seen = 0 as i64;
  while ((await s.yes("a", left)) || left > 3) {
    left -= 1;
    if (left === 4) {
      continue;
    }
    seen += await s.take("b", left);
    if (seen > 300) {
      break;
    }
  }
  let turns = 0 as i64;
  do {
    turns += 1;
    if (turns === 2) {
      continue;
    }
    seen += turns;
  } while (turns < 4 && (await s.yes("c", turns * 2)));
  for (let i = await s.take("d", 0); i < (await s.take("e", 100)) && turns < 9; i += (await s.take("f", 20)) + 5) {
    turns += 1;
    if (i % 2 === 0) {
      continue;
    }
    seen += i;
  }
  for (const x of [await s.take("g", 1), await s.take("h", 2)]) {
    seen += x + (await s.take("i", x));
  }
  return `${left} ${seen} ${turns} ${s.all()}`;
}

export async function branches(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 6;
  const out: string[] = [];
  if ((await s.take("a", k)) > 40 && k > 0) {
    out.push("big");
  } else if (await s.yes("b", k)) {
    out.push(await s.text("c", k));
  }
  switch (await s.take("d", 0)) {
    case 0:
      out.push("zero");
      break;
    case await s.take("e", 0):
      out.push("same");
      break;
    case s.say("f"):
    case await s.take("g", 1):
      out.push(await s.text("h", 1));
      break;
    default:
      out.push("other");
  }
  try {
    out.push(`${(await s.take("i", k)) > 50 ? await failing(s, "big") : await s.take("j", 1)}`);
    throw new Error(await s.text("k", k));
  } catch (e) {
    out.push(e instanceof Error ? `${e.message} ${await s.take("l", 2)}` : "");
  } finally {
    out.push(`last ${await s.take("m", 3)}`);
  }
  return `${out.join()} ${s.all()}`;
}

async function failing(s: Steps, why: string): Promise<i64> {
  if ((await s.take("failing", 1)) > 0) {
    throw new Error(`failed: ${why}`);
  }
  return 1;
}

type Door = { open(n: i64): i64; readonly name: string };

function door(n: i64): Door | null {
  return n % 2 === 0 ? { open: (by) => by + n, name: "door" } : null;
}

export async function chains(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 4;
  const opened = door(k)?.open(await s.take("a", k)) ?? s.say("b");
  const long = door(k)?.name.slice(await s.take("c", 0), 3).toUpperCase() ?? "closed";
  door(k)?.open((await s.take("d", 1)) + (await s.take("e", 1)));
  const ks = [3, 1, 2].map((x) => x + k);
  const sorted = ks.filter((x) => x !== 2).reduce((a, b) => a + b, await s.take("f", 1));
  const nested = add(await s.take("g", await s.take("h", 1)), add(s.say("i"), await s.take("j", 2)));
  return `${opened} ${long} ${sorted} ${nested} ${s.all()}`;
}

function add(a: i64, b: i64): i64 {
  return a * 2 + b;
}

export async function stops(n: i64): Promise<i64> {
  const s = new Steps();
  const k = small(n) % 3;
  const big = 9_223_372_036_854_775_800;
  return big + s.say("a") + k * 5 + (await s.take("b", 1));
}

export async function shared(n: i64): Promise<string> {
  const s = new Steps();
  let count = small(n);
  const more = (by: i64): i64 => {
    count += by;
    return count;
  };
  const got = count + more(1) + (await s.take("a", more(2))) + count + more(3) * (await s.take("b", count));
  return `${got} ${count} ${s.all()}`;
}

export async function kept(n: i64): Promise<i64> {
  const s = new Steps();
  const held = { n: small(n), rest: [1, 2, await s.take("a", 1)] };
  later(() => held.n + held.rest.length);
  return held.rest[(await s.take("b", 0)) % 3] ?? (await s.take("c", 1));
}

async function namer(s: Steps, n: i64): Promise<(word: string) => string> {
  const by = await s.take("namer", n);
  return (word) => `${word}${by}`;
}

async function counter(s: Steps, n: i64): Promise<(n: i64) => i64 | null> {
  const by = await s.take("counter", n);
  return (x) => x + by;
}

async function marker(s: Steps, n: i64): Promise<(all: string, at: i64, whole: string) => string> {
  const by = await s.take("marker", n);
  return (all, at, whole) => `${all}${at}${whole.length}${by}`;
}

function twice(f: (n: i64) => i64 | null, n: i64): string {
  return `${f(n) ?? "none"} ${f(n + 1) ?? "none"}`;
}

export async function values(n: i64): Promise<string> {
  const s = new Steps();
  const k = small(n) % 7;
  const words = ["a", "b"].map(await namer(s, k));
  const calls = twice(await counter(s, k), await s.take("a", 1));
  const text = "x-y".replace(/[a-z]/g, await marker(s, 1));
  const one = (await namer(s, 2))(await s.text("b", k));
  const least = Math.min(...[await s.take("c", 1), k], s.say("d"));
  const shown = `${await s.take("e", 1)}${s.say("f")}${(await s.yes("g", 1)) ? "yes" : "no"}`;
  const same = (await s.take("h", 1)) === (await s.take("i", 1)) && (await s.maybe("j", k)) !== null;
  const long = (await s.text("k", k)).length + s.all().length;
  return `${words.join()} ${calls} ${text} ${one} ${least} ${shown} ${same} ${long} ${s.all()}`;
}
