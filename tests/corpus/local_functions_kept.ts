type P = { x: i64; y: i64 };
declare function later(f: () => i64): void;

export function leaves(n: i64): void {
  const go = (k: i64): i64 => (k <= 0 ? 0 : go(k - 1) + 2);
  later(() => go(n > 50 ? 50 : n));
  function down(k: i64): i64 {
    return k <= 0 ? n : down(k - 1);
  }

  later(() => down(3) + go(1));
}

declare function applyNow(f: (x: i64) => i64): i64;
export function now(n: i64): i64 {
  const seen = 0;
  function visit(k: i64): i64 {
    return k <= 0 || k > 30 ? seen : visit(k - 1);
  }
  const a = applyNow(visit) + n;
  return a * 100 + seen;
}

export function perRound(n: i64): string {
  const ps: P[] = [{ x: n, y: 1 }, { x: 2, y: 2 }];
  const fs: ((k: i64) => i64)[] = [];
  for (const { x, y } of ps) {
    function pick(k: i64): i64 {
      return k + x * 10 + y;
    }
    fs.push(pick);
  }
  return fs.map((f) => `${f(1)}`).join(",");
}

declare function laterWith(f: (n: i64) => i64): void;
export function leavesWith(n: i64): void {
  const go = (k: i64): i64 => (k <= 0 ? 0 : go(k - 1) + 2);
  laterWith(go);
  function down(k: i64): i64 {
    return k <= 0 ? n : down(k - 1);
  }
  laterWith(down);
  const words = ["a", "b"];
  function long(k: i64, sep = "-"): string {
    return k <= 0 ? words.join(sep) : long(k - 1) + sep;
  }
  laterWith((k) => long(k).length + down(k));
}
type Node = { name: string; kids: Node[] };
export function treeText(n: i64): string {
  const leaf = (name: string): Node => ({ name, kids: [] });
  const root: Node = { name: "r", kids: [leaf("a"), { name: "b", kids: [leaf("c"), leaf(`${n}`)] }] };
  const lines: string[] = [];
  function walk({ name, kids }: Node, depth: i64): void {
    lines.push(`${"  ".repeat(depth)}${name}`);
    kids.forEach((kid) => walk(kid, depth + 1));
    for (const { name: inner } of kids) lines.push(inner);
  }
  walk(root, 0);
  return lines.join("\n");
}
export function sortBy(n: i64): string {
  const rows = [3, 1, n % 100, 2];
  function order(a: i64, b: i64) {
    return a - b;
  }
  const sorted = rows.toSorted(order);
  const [low, ...rest] = sorted;
  const top = rest.map((r) => `${r}`);
  return `${low ?? 0}:${top.join(",")}`;
}
