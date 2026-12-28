type YM = `${number}-${number}`;
export function lists(n: i64): string {
  const y: YM = `${n}-1`;
  const b8: YM = [y].reduce((a, b) => `${n}-1`);
  const c1: YM = [1, 2].reduce<YM>((a, b) => `${n}-1`, "1-1");
  const t = "";
  const u: YM = [1, 2].reduce((a, b) => a, y);
  const v: YM = [y, y].reduce((a, b) => (a < b ? b : a), y);
  const w: YM = [y, y].reduceRight((a, b) => (a < b ? b : a));
  const x: YM[] = [1, 2].map<YM>((k) => `${k}-1`);
  const ks: YM[] = [1, 2].map((k): YM => `${k}-1`);
  const z = [y];
  z.push(`${n}-7`);
  let q = y;
  q = `${n}-8`;
  const has = [y].includes(`${n}-1`);
  const at = z.indexOf(`${n}-7`);
  const at2 = z.lastIndexOf(`${n}-7`);
  z.unshift(`${n}-0`);
  z.splice(0, 1, `${n}-2`);
  z.fill(`${n}-3`, 0, 1);
  const o = { m: y };
  o.m = `${n}-4`;
  const m = new Map<YM, YM>();
  m.set(`${n}-1`, `${n}-2`);
  const g: YM = m.get(`${n}-1`) ?? "0-0";
  const e: YM = [y].at(0) ?? `${n}-1`;
  const d: YM = z.find((k) => k === `${n}-7`) ?? "0-0";
  const w2 = z.with(0, `${n}-5`).concat(["1-1", `${n}-1`]);
  return [
    b8,
    c1,
    t,
    u,
    v,
    w,
    ...x,
    ...ks,
    ...z,
    q,
    `${has}${at}${at2}`,
    o.m,
    g,
    e,
    d,
    ...w2,
  ].join();
}
