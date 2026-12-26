export function bySwitch(n: i64): string {
  let v: string | i64 = 0;
  for (let i = 0; i < n; i++) {
    switch (typeof v) {
      case "string":
        v = i;
        break;
      case "number":
        v = `${v}`;
        break;
    }
  }
  return `${v}`;
}

type K = { kind: "a" } | { kind: "b"; n: i64 };
export function states(n: i64): string {
  let k: K = { kind: "a" };
  for (let i = 0; i < n; i++) {
    switch (k.kind) {
      case "a":
        k = { kind: "b", n: i };
        break;
      case "b":
        k = { kind: "a" };
        break;
    }
  }
  return k.kind;
}

export function counted(n: i64): i64 {
  let u: i64 | null = null;
  for (let i = 0; i < n; i++) u = u === null ? 1 : u + 1;
  return u ?? 0;
}

export function flipped(n: i64): i64 {
  let k: "a" | "b" = "a";
  for (let i = 0; i < n; i++) k = k === "a" ? "b" : "a";
  return k === "a" ? 0 : 1;
}

export function byKind(n: i64): string {
  let v: string | i64 = 0;
  for (let i = 0; i < n; i++) {
    v = typeof v === "string" ? i : `${v}`;
  }
  return typeof v === "string" ? `s${v}` : `n${v}`;
}

export function throughConst(n: i64): string {
  let v: string | i64 = 0;
  for (let i = 0; i < n; i++) {
    const w: string | i64 = typeof v === "string" ? i : `${v}`;
    v = w;
  }
  let u: i64 | null = null;
  while (u === null || u < n) {
    u = u === null ? 1 : u + 1;
  }
  return `${v}${u}`;
}

export function fallback(n: i64): string {
  const size: "auto" | number | null = n > 2 ? null : n > 1 ? "auto" : 1.5;
  return `${size ?? "-"}`;
}
