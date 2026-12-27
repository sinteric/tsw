type Agg = "sum" | "avg" | "count" | "max";
type Cell = string | i64 | null;
type Op = { name: string; run: (a: i64, b: i64) => i64; sign?: string };

const raised = (a: i64, b: i64): i64 => a + b * 10;

const AGGREGATORS = {
  sum: (xs: number[]) => xs.reduce((a, b) => a + b, 0),
  avg: (xs: number[]) => (xs.length > 0 ? xs.reduce((a, b) => a + b, 0) / xs.length : 0),
  count: (xs: number[]) => xs.length,
  max: (xs: number[]) => Math.max(...xs),
} satisfies Record<Agg, (xs: number[]) => number>;

const FUNCTIONS: Record<string, (args: number[]) => number> = {
  min: (args) => Math.min(...args),
  abs: ([x]) => Math.abs(x ?? 0),
  twice: (args) => (args[0] ?? 0) * SCALE,
};

const OPS: readonly Op[] = [
  { name: "add", run: (a, b) => a + b, sign: "+" },
  { name: "sub", run: (a, b) => a - b },
  { name: "mix", run: mixed },
  { name: "up", run: raised },
];

const SCALE = 2;

const TOOLS = {
  label: (n: i64) => labelOf(n),
  words: (s: string) => s.split(" "),
  deep: { half: (n: i64) => n / 2, text: "deep" },
};

type Tool = keyof typeof TOOLS;

const COMMANDS: Record<string, (args: string[]) => string> = {
  help: () => Object.keys(COMMANDS).join(","),
  echo: (args) => args.join(" "),
  count: (args) => `${args.length}`,
  twice(args) {
    const one = COMMANDS["echo"]!(args);
    return `${one}|${one}`;
  },
};

const BY_NAME = new Map<string, (n: i64) => i64>([
  ["inc", (n) => n + 1],
  ["neg", (n) => -n],
]);

const SHOW: ((c: Cell) => string) | null = null;
const FORMATS = { show: SHOW, plain: (c: Cell) => (c === null ? "-" : `${c}`) };

function mixed(a: i64, b: i64) {
  return a * 2 + b;
}

function labelOf(n: i64) {
  return n > 1 ? `${n} items` : `${n} item`;
}

export function aggregate(n: i64): string {
  const xs = [1, n, 2.5];
  const all: Agg[] = ["sum", "avg", "count", "max"];
  return all.map((a) => `${a}=${AGGREGATORS[a](xs)}`).join(";");
}

export function named(name: string, x: f64): string {
  const f = FUNCTIONS[name];
  return f ? `${f([x, 1])}` : "none";
}

export function namedAll(x: f64): string {
  return Object.keys(FUNCTIONS).map((k) => named(k, x)).join(",");
}

export function operate(a: i64, b: i64): string {
  return OPS.map((o) => `${o.name}${o.sign ?? "?"}${o.run(a, b)}`).join(" ");
}

export function tools(n: i64): string {
  const all: Tool[] = ["label", "words", "deep"];
  return `${TOOLS.label(n)} ${TOOLS.words("a b c").length} ${TOOLS.deep.half(n)} ${all.length}`;
}

export function command(text: string): string {
  const [name, ...rest] = text.split(" ");
  const run = COMMANDS[name ?? ""];
  return run === null ? "?" : run(rest);
}

export function commands(): string {
  return ["help", "echo a b", "count a b c", "twice x y", "none"].map(command).join("/");
}

export function byName(n: i64): i64 {
  let out = n;
  for (const f of BY_NAME.values()) {
    out = f(out);
  }
  return out;
}

export function formats(n: i64): string {
  const f = FORMATS.show ?? FORMATS.plain;
  return `${f(n)}${f("x")}${f(null)}`;
}

export function passed(n: i64): string {
  const twice = (f: (a: i64, b: i64) => i64) => f(f(n, 1), 2);
  return OPS.map((o) => twice(o.run)).join(",");
}

export function sameFunction(): boolean {
  const a = BY_NAME.get("inc");
  return a !== null && a(1) === 2;
}
