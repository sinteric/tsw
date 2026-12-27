declare function loadNum(k: i64): Promise<i64>;

const NAMES = [
  "Zoë",
  "zebra",
  "Émile",
  "emil",
  "Eve",
  "나",
  "가나",
  "김",
  "résumé",
  "resume",
  "Resume",
  "a10",
  "a2",
  "_x",
  "-y",
  " z",
  "李",
  "Łódź",
  "Lodz",
  "ÅB",
  "ab",
  "straße",
  "strasse",
  "ﬁn",
  "fin",
  "😀",
  "ねこ",
  "ネコ",
  "Жук",
  "жук",
  "",
];

export function compared(a: string, b: string): string {
  return `${a.localeCompare(b)} ${b.localeCompare(a)} ${a.localeCompare(a + b)}`;
}

export function sorted(): string {
  return NAMES.toSorted((a, b) => a.localeCompare(b)).join("|");
}

export function sortedBack(): string {
  return NAMES.toSorted((a, b) => b.localeCompare(a)).join("|");
}

export function besides(s: string): string {
  const names = NAMES.map((n) => `${n}${s}`);
  names.push(s, `${s}a`, `${s}\u0301`, `\u0301${s}`);
  names.sort((a, b) => a.localeCompare(b));
  return names.join("|");
}

export function spelled(): string {
  const pairs: [string, string][] = [
    ["\u00e9", "e\u0301"],
    ["\u1ec7", "e\u0323\u0302"],
    ["\u1ec7", "e\u0302\u0323"],
    ["\uac01", "\u1100\u1161\u11a8"],
    ["\u00c5", "\u212b"],
    ["a\u0301\u0323", "a\u0323\u0301"],
    ["co-op", "coop"],
    ["a b", "ab"],
    ["\u0f71\u0f72", "\u0f73"],
    ["l\u00b7l", "ll"],
  ];
  return pairs.map(([a, b]) => `${a.localeCompare(b)}`).join(" ");
}

export function ranked(): string {
  const rows = NAMES.map((name, i) => ({ name, points: i % 3 }));
  rows.sort((a, b) => b.points - a.points || a.name.localeCompare(b.name));
  return rows.map((r) => `${r.points}${r.name}`).join("|");
}

export async function later(k: i64): Promise<string> {
  const names = NAMES.toSorted((a, b) => b.localeCompare(a));
  const n = await loadNum(k);
  names.push(`${n}`);
  return names.toSorted((a, b) => a.localeCompare(b)).join("|");
}
