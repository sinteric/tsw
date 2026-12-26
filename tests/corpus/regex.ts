const DAY = /(?<year>\d{4})-(?<month>\d{2})(?:-(?<day>\d{2}))?/;
const WORDS = /[\p{L}\p{N}]+/gu;
const LINK = /\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g;
export function days(): string {
  const out: string[] = [];
  for (const t of ["on 2026-12-26 ok", "2026-12", "none", ""]) {
    const m = DAY.exec(t);
    out.push(m === null ? "-" : `${m.index} ${m.groups?.year ?? ""} ${m.groups?.month ?? ""} ${m.groups?.day ?? "?"} ${m[1]} ${m[3] ?? "?"} ${m.length} ${m.input}`);
  }
  return out.join("|");
}
function first(p: RegExp, t: string): RegExpExecArray | null { return p.exec(t); }
export function passed(): string {
  const m = first(DAY, "x 2026-12-26");
  const n = first(/(a)|(b)/, "cb");
  return `${m?.[0] ?? ""} ${m?.index ?? -1} ${m?.groups?.month ?? ""} ${n?.[1] ?? "none"} ${n?.[2] ?? ""} ${n?.length ?? 0} ${n?.groups == null}`;
}
export function words(t: string): string { return (t.match(WORDS) ?? []).map((w) => w.toUpperCase()).join(","); }
export function wordy(): string { return words("Hello, 세계 42 é!") + words("") + words("...") ; }
export function links(): string {
  const t = "see [one](https://a.b/c) and [two](http://x.y) 😀 [three](ftp://no)";
  const out: string[] = [];
  for (const m of t.matchAll(LINK)) out.push(`${m[1]}=${m[2]}@${m.index}`);
  return out.join(";") + t.replace(LINK, (all, name, url) => `<a href="${url}">${name}</a>`);
}
export function swap(): string { return "John Smith".replace(/(\w+)\s(\w+)/, (_, a, b) => `${b}, ${a}`); }
export function offsets(): string { return "a1b22c333".replace(/\d+/g, (d, at, whole) => `<${d}@${at}/${whole.length}>`); }
export function named(): string { return "10:20 7:05".replace(/(?<h>\d+):(?<m>\d+)/g, (all, h, m, at, whole, g) => `${g.m ?? ""}.${g.h ?? ""}.${at}`); }
export function chained(): string { return "  Hello World -- Foo_Bar ".trim().toLowerCase().replace(/[^\w\s-]/g, "").replace(/[\s_-]+/g, "-").replace(/^-+|-+$/g, ""); }
export function lines(): string { return "a\r\nb\nc".split(/\r?\n/).join("+") + "a1b2c".split(/\d/, 2).join("+") + `${"".split(/x/).length}${"".split(/(?:)/).length}` + "abc".split(/(?:)/).join("."); }
export function counted(): i64 { let n = 0; for (const c of "a-b-c".matchAll(/-/g)) n += c.index; return n; }
function has(p: RegExp, t: string): boolean { return p.test(t); }
export function every(): string { return ["abc", "a1", ""].map((t) => has(/^\w+$/, t) ? "y" : "n").join("") + ["x", "1"].filter((t) => /\d/.test(t)).join(); }
export function info(): string { const p = /a.b/ims; return `${p.source} ${p.flags} ${p.global} ${p.ignoreCase} ${p.multiline} ${p.dotAll} ${p.unicode} ${p} ${p.toString()}`; }
const TABLE: readonly { readonly name: string; readonly p: RegExp }[] = [{ name: "num", p: /^\d+/ }, { name: "word", p: /^[a-z]+/i }, { name: "gap", p: /^\s+/ }];
export function lex(t: string): string {
  const out: string[] = []; let rest = t;
  while (rest.length > 0) {
    let hit = false;
    for (const { name, p } of TABLE) {
      const m = p.exec(rest);
      if (m !== null) { out.push(`${name}:${m[0].length}`); rest = rest.slice(m[0].length); hit = true; break; }
    }
    if (!hit) { out.push("?"); rest = rest.slice(1); }
  }
  return out.join(" ");
}
export function lexed(): string { return lex("abc 123 +x") + lex("") ; }
export function destruct(): string { const m = /(\w+)=(\w+)/.exec("k=v"); if (m === null) return "-"; const [, k, v] = m; const [all] = m; return k + v + all; }
export function all(): string { return [..."a1b2".matchAll(/([a-z])(\d)/g)].map(([, a, b]) => b + a).join(); }
export function group(): string { const seen = new Map<string, i64>(); for (const [w] of "a b a".matchAll(/\w/g)) seen.set(w, (seen.get(w) ?? 0) + 1); return [...seen].map(([k, v]) => `${k}${v}`).join(); }
export function found(): i64 { return "가나다 abc".search(/[a-z]/) + "x".search(/y/); }
export function whole(p: string): string { return p.replaceAll(/a/g, "b").replaceAll("b", "c"); }
export function whole2(): string { return whole("banana"); }
export function dflt(): string { const [w, a, b] = /(a)|(b)/.exec("b") ?? []; const [x] = /q/.exec("b") ?? ["none"]; return `${w ?? "."}${a ?? "?"}${b ?? "!"}${x ?? ""}`; }
export function narrow(): string { const m = /(a)|(b)/.exec("b"); if (m && m[2] !== null) return m[2]; if (m && m[1] !== null) return m[1]; return "x"; }
export function narrow2(p: string): string { const m = first(/(a)|(b)/, p); if (m && m[2] !== null) return m[2] + m[0]; if (m !== null && m[1] !== null) return m[1]; return "x"; }
export function narrow3(): string { return narrow2("a") + narrow2("b") + narrow2("c"); }
function read(p: string, f: string = ""): RegExp { const r = parseRegExp(p, f); if (!r.ok) throw new Error(r.error); return r.pattern; }
function good(p: string, f: string = ""): string { return parseRegExp(p, f).ok ? "y" : "n"; }
export function parsed(): string { return ["a", "(a|b)+?", "[^]", "(", ")", "*", "a{2,1}", "[z-a]", "(?<a>)(?<a>)", "\\", "(?<n>x)\\k<n>", "(?<n>x)\\k<m>", "]", "a|"].map((p) => good(p) + good(p, "u")).join(" ") + good("a", "q") + good("a", "gg"); }
export function parsedInfo(): string { return [read("a/b\n", "mig"), read(""), read("[/]\\/", "su")].map((p) => `${p} ${p.source} ${p.flags} ${p.global} ${p.ignoreCase} ${p.multiline} ${p.dotAll} ${p.unicode}`).join("|"); }
export function parsedNest(): string { return ["^(?:a+)*ab", "(?:a+|b)*bc", "(?:[ab]+c?)*abc", "(a{0,3})*ab", "(?:a*?b)*ba"].map((p) => { const m = read(p).exec("aaababbcababcabba"); return m === null ? "-" : `${m.index}${m[0]}`; }).join(" "); }
export function parsedCase(): string { return ["ſ", "k", "ß", "σ", "[^k]", "\\w", "ǆ", "İ"].map((p) => ["i", "iu"].map((f) => "kKKsſSßẞσςΣǅǄǆiİıé".replace(read(p, "g" + f), "")).join()).join("|"); }
export function parsedUses(p: string): string {
  const all = read("(?<word>[a-z\\p{L}]+)(\\d)?", "gu"), one = read("(?<word>[a-z\\p{L}]+)(\\d)?", "u");
  const m = one.exec(p);
  return `${one.test(p)} ${m?.index ?? -1} ${m?.[1] ?? "~"} ${m?.[2] ?? "~"} ${m?.groups?.word ?? "~"} ${p.search(one)} `
    + p.replace(all, (x) => `<${x}>`) + p.replaceAll(all, "$") + p.split(read("[\\d ]", "")).join("+") + [...p.matchAll(all)].map((m) => `${m[0]}${m.index}`).join();
}
export function parsedAll(): string { return ["ab1 가나2 😀x", "", "12"].map((t) => parsedUses(t)).join("\n"); }
