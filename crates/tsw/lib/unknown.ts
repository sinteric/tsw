function tsw$listText(xs: readonly unknown[]): string {
  let out = "";
  for (let i = 0; i < xs.length; i++) {
    const x = tsw$at(xs, i);
    out += (i > 0 ? "," : "") + (x === null ? "" : String(x));
  }
  return out;
}

function tsw$listTold<T>(xs: readonly unknown[] | null): readonly T[] | null {
  return xs === null ? null : xs.map((x) => x as T);
}

function tsw$listSure<T>(xs: readonly unknown[] | null): void {
  for (const x of xs ?? []) {
    const told = x as T;
  }
}
