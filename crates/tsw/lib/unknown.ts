function tsw$listText(xs: readonly unknown[]): string {
  let out = "";
  for (let i = 0; i < xs.length; i++) {
    const x = tsw$at(xs, i);
    out += (i > 0 ? "," : "") + (x === null ? "" : String(x));
  }
  return out;
}
