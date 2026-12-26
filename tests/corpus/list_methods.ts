function words(s: string): string[] {
  return s.split(" ");
}
export function pushAndCut(): string {
  const xs = [1, 2, 3];
  const n = xs.push(4, 5);
  const p = xs.pop() ?? 0;
  const s = xs.shift() ?? 0;
  xs.unshift(9, 8);
  const gone = xs.splice(1, 2, 70, 71, 72);
  return `${n} ${p} ${s} ${xs.map((x) => `${x}`).join(",")} | ${gone.map((x) => `${x}`).join(",")}`;
}
export function flattened(): string {
  const xs = ["a b", "c", "d e"];
  const all = xs.flatMap((x) => x.split(" "));
  const again = xs.flatMap(words);
  return all.concat(again, ["z"]).join("-") + (xs.at(-1) ?? "none") + all.toSpliced(0, 2).join("+") + all.with(-1, "Q").join("");
}
export function searched(k: i64): string {
  const xs = [5, 3, 8, 3];
  const last = xs.findLast((x) => x < 6) ?? -1;
  const li = xs.findLastIndex((x) => x === 3);
  const t = xs.reduceRight((s, x) => s + `${x}`, "");
  const ys = [[1], [2, 3], []].flat();
  return `${last} ${li} ${t} ${xs.lastIndexOf(3)} ${xs.indexOf(3, 2)} ${xs.includes(5, 1)} ${ys.length} ${xs.fill(k, 1, 3).join(",")}`;
}

type Row = { id: i64; name: string };
function rows(n: i64): Row[] {
  const out: Row[] = [];
  for (let i = 0; i < n; i++) {
    out.push({ id: i, name: `r${i}` });
  }
  return out;
}

export function rowsPop(n: i64): string {
  const xs = rows(idiv(n % 10, 2) + 1);
  const p = xs.pop();
  const q = xs.shift();
  return `${p?.name ?? "-"} ${q?.name ?? "-"} ${xs.length}`;
}

export function itself(): string {
  const xs = [1, 2, 3];
  xs.push(...xs);
  xs.unshift(...xs, 7);
  xs.splice(2, 1, ...xs);
  return xs.concat(xs, xs).join(" ");
}

export function spliced(a: i64, b: i64): string {
  const xs = ["a", "b", "c", "d", "e"];
  const g = xs.splice(a, b, "X", "Y");
  const ys = ["a", "b", "c", "d", "e"];
  const h = ys.splice(a);
  return `${xs.join("")} ${g.join("")} ${ys.join("")} ${h.join("")} ${xs.toSpliced(b, a).join("")} ${xs.toSpliced(a).join("")}`;
}

export function looked(a: i64, b: i64): string {
  const xs = [1, 2, 3, 2, 1];
  return `${xs.indexOf(a, b)} ${xs.lastIndexOf(a, b)} ${xs.lastIndexOf(a)} ${xs.includes(a, b)} ${xs.at(b) ?? 99} ${xs.fill(a, b).join()}`;
}

export function put(a: i64, b: i64): string {
  return [1, 2, 3].with(a, b).join("/");
}

export function joined(n: i64): string {
  const xs = [1.5, 2, n];
  const ys = [true, false];
  const zs = [decimal("1.10"), decimal("2")];
  return xs.join() + ys.concat([true]).join(" ") + zs.join("|") + [[1], [n, 2]].flat().join();
}

export function flatNumbers(n: i64): number {
  const xs = [1, 2, 3].flatMap((x, i) => [x * n, i]);
  const t = xs.reduceRight((s, x) => s + x / 2, 0);
  return t + (xs.findLast((x) => x > 2) ?? 0) + xs.findLastIndex((x) => x === 1);
}
