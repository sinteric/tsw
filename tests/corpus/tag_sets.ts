type Step = { kind: "open" | "close"; at: i64 } | { kind: "text"; text: string } | null;
type Bin = { kind: "add" | "sub"; n: i64 };
type Num = { kind: "num"; n: i64; text: string };
type Not = { kind: "not"; of: Node };
type Node = Bin | Num | Not;
type Msg = { type: "a" | "b"; ok: boolean; items: Bin[] } | { type: "c"; next: Msg | null };

const START: Node = { kind: "add", n: 5 };
const ALL: readonly Node[] = [START, { kind: "sub", n: 1 }, { kind: "num", n: 2, text: "t" }];

function name(k: "add" | "sub"): string { return k === "add" ? "+" : "-"; }

function text(n: Readonly<Node>): string {
  if (n.kind === "not") return "!" + text(n.of);
  if (n.kind === "num") return n.text;
  return `${name(n.kind)}${n.n}`;
}

function late(n: Node): string {
  if (n.kind === "add") return `add${n.n}`;
  if (n.kind === "num") return n.text;
  if (n.kind === "not") return "not " + late(n.of);
  const k: "sub" = n.kind;
  return `${k}${n.n}`;
}

function isBin(n: Node): n is Bin { return n.kind === "add" || n.kind === "sub"; }

function change(n: Node): Node {
  if (!isBin(n)) return n;
  const copy: Bin = { ...n, n: n.n + 1 };
  copy.kind = copy.kind === "add" ? "sub" : "add";
  const other: Node = { ...copy, kind: "sub" };
  return n.n % 2 === 0 ? copy : other;
}

function step(s: Step): string {
  if (s === null) return "-";
  switch (s.kind) {
    case "open":
    case "close":
      return `${s.kind}@${s.at}`;
    default:
      return s.text;
  }
}

export function test(n: i64): string {
  const steps: Step[] = [{ kind: "open", at: n }, null, { kind: "text", text: "x" }, { kind: "close", at: 3 }];
  let m: Msg = { type: "a", ok: true, items: [{ kind: "add", n }] };
  m = { type: "c", next: m };
  const seen = m.type === "c" && m.next !== null && m.next.type !== "c" ? m.next.items.map(text).join() : "none";
  let node: Node = { kind: "sub", n };
  const before = late(node);
  node = change(node);
  const bins = ALL.filter((x) => x.kind === "add" || x.kind === "sub").length;
  return [steps.map(step).join(" "), seen, before, late(node), ALL.map(text).join(), text(START), `${bins}`, JSON.stringify(node), JSON.stringify(ALL)].join("|");
}

export function read(n: i64): string {
  const texts = ['{"kind":"add","n":3}', '{"kind":"sub","n":4}', '{"kind":"num","n":1,"text":"q"}', '{"kind":"not","of":{"kind":"sub","n":9}}', '{"kind":"zz"}', '{"n":1}'];
  const r = parseJson<Node>(texts[toI64(n % 6)]!);
  return r.ok ? late(r.value) + text(change(r.value)) : r.error;
}
export function readBin(n: i64): string {
  const r = parseJson<Bin>(n % 2 === 0 ? '{"kind":"add","n":3}' : '{"kind":"mul","n":3}');
  return r.ok ? late(r.value) : r.error;
}
