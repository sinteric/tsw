type Op = { kind: "add" | "sub"; n: i64 } | { kind: "text"; text: string };
type Bin = { kind: "add" | "sub"; n: i64 };
const FIXED: readonly Op[] = [{ kind: "sub", n: 1 }, { kind: "text", text: "t" }];

function make(k: string, n: i64): Op { return k === "text" ? { kind: "text", text: k } : { kind: k as "add" | "sub", n }; }
export function f(n: i64): string {
  const o = make(n % 3 === 0 ? "text" : n % 3 === 1 ? "add" : "sub", n);
  const b = o as Bin;
  const s = { kind: "sub", n } satisfies Op;
  const ops: Op[] = [b, { ...s }, { kind: "text", text: "q" }];
  const bins = ops.filter((x): x is Bin => x.kind === "add" || x.kind === "sub");
  const same = ops.find((x) => x.kind === FIXED[0]!.kind);
  const r: Record<"add" | "sub" | "text", i64> = { add: 0, sub: 0, text: 0 };
  for (const x of ops) r[x.kind] += 1;
  return `${b.kind}${bins.length}${same?.kind ?? "-"}${JSON.stringify(r)}${JSON.stringify(ops)}${bins.map((x) => x.n).join()}`;
}
