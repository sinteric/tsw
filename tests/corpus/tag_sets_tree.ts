type Expr =
  | { kind: "num"; value: number }
  | { kind: "add" | "sub" | "mul"; left: Expr; right: Expr }
  | { kind: "neg"; inner: Expr };

function run(e: Expr): number {
  switch (e.kind) {
    case "num": return e.value;
    case "neg": return -run(e.inner);
    case "add": return run(e.left) + run(e.right);
    case "sub": return run(e.left) - run(e.right);
    case "mul": return run(e.left) * run(e.right);
  }
}

function both(e: Expr): string {
  if (e.kind === "num") return `${e.value}`;
  if (e.kind === "neg") return "-" + both(e.inner);
  return "(" + both(e.left) + e.kind + both(e.right) + ")";
}

function make(kind: "add" | "sub", left: Expr, right: Expr): Expr {
  return { kind, left, right };
}

interface Bin { kind: "x" | "y"; n: i64; extra: string }
interface One { kind: "z"; s: string }
type Shape = Bin | One;

function show(b: Bin): string { return `${b.kind}:${b.n}`; }
function shape(s: Shape): string {
  if (s.kind === "z") return s.s;
  return show(s) + s.extra;
}

export function test(n: i64): string {
  const e = make(n > 2 ? "add" : "sub", { kind: "num", value: 3 }, { kind: "mul", left: { kind: "num", value: 2 }, right: { kind: "neg", inner: { kind: "num", value: 5 } } });
  const b: Bin = { kind: n > 1 ? "x" : "y", n, extra: "!" };
  const all: Shape[] = [b, { kind: "z", s: "zz" }, { kind: "y", n: 4, extra: "?" }];
  return `${run(e)} ${both(e)} ${all.map(shape).join(",")}`;
}
