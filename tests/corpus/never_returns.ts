declare function refuseNum(k: i64): never;
declare function refuseLater(k: i64): Promise<never>;
declare function askLater(k: i64): Promise<i64>;
declare function later(f: () => i64): void;

type Shape = { kind: "square"; side: i64 } | { kind: "box"; w: i64; h: i64 | null };

function area(s: Shape): i64 {
  if (s.kind === "square") {
    return s.side * s.side;
  }
  if (s.h === null) {
    refuseNum(s.w);
  }
  return s.w * s.h;
}

function small(k: i64): i64 {
  switch (k % 4) {
    case 0:
      return 1;
    case 1:
      return k;
    default:
      refuseNum(k);
  }
}

const picked = (k: i64): i64 => (k > 5 ? k : refuseNum(k));
const stop = (k: i64): never => refuseNum(k * 2);

function said(f: () => i64): string {
  try {
    return `${f()}`;
  } catch (e) {
    return e instanceof Error ? `${e.name}: ${e.message}` : "";
  } finally {
    later(() => 1);
  }
}

export function areas(k: i64): string {
  const shapes: Shape[] = [
    { kind: "square", side: k },
    { kind: "box", w: k, h: 3 },
    { kind: "box", w: k, h: null },
  ];
  return shapes.map((s) => said(() => area(s))).join(", ");
}

export function smalls(k: i64): string {
  return [k, k + 1, k + 2].map((n) => said(() => small(n))).join(", ");
}

export function picks(k: i64): string {
  const f: (k: i64) => never = refuseNum;
  return [() => picked(k), () => stop(k), () => f(k + 1)].map(said).join(", ");
}

export function plain(k: i64): i64 {
  const n = picked(k);
  return n + 1;
}

export function kept(k: i64): i64 {
  later(() => picked(k));
  later(() => stop(k));
  return k;
}

export async function waits(k: i64): Promise<string> {
  const word = `k${k}`;
  try {
    const n = k % 2 === 0 ? await askLater(k) : await refuseLater(k);
    return `${word} ${n}`;
  } catch (e) {
    return `${word} ${e}`;
  }
}

async function lost(k: i64): Promise<never> {
  const n = await askLater(k);
  return await refuseLater(n);
}

export async function waitsPlain(k: i64): Promise<i64> {
  if (k > 3) {
    return await lost(k);
  }
  return k;
}
