type Token = { type: "number"; value: number } | { type: "name"; name: string } | { type: "symbol"; text: string };

class SyntaxError extends Error {}

function tokens(source: string): Token[] {
  const pattern = /\s*(?:(\d+(?:\.\d+)?|\.\d+)|([A-Za-z]\w*)|([-+*/()]))/gy;
  const text = source.trimEnd();
  const out: Token[] = [];
  let end = 0;
  for (const m of text.matchAll(pattern)) {
    const [whole, number, name, symbol] = m;
    end = m.index + whole.length;
    if (number !== null) {
      out.push({ type: "number", value: parseF64(number) ?? 0 });
    } else if (name !== null) {
      out.push({ type: "name", name });
    } else {
      out.push({ type: "symbol", text: symbol ?? "" });
    }
  }
  if (end < text.length) {
    throw new SyntaxError(`unexpected "${text.slice(end).trim()}" at ${end}`);
  }
  return out;
}

function shown(source: string): string {
  try {
    return tokens(source)
      .map((t) => (t.type === "number" ? `${t.value}` : t.type === "name" ? t.name : t.text))
      .join("|");
  } catch (e) {
    return e instanceof Error ? e.message : "";
  }
}

export function formula(): string { return shown("12 + 3.5*(foo - .25) / b2  "); }
export function wrong(): string { return shown("12 + 3 % 4"); }
export function wrongFirst(): string { return shown("#12"); }
export function empty(): string { return shown("   "); }

function every(text: string, p: RegExp): string {
  return [...text.matchAll(p)].map((m) => `${m.index}:${m[0]}`).join();
}

export function stops(): string { return every("aab-aa", /a/gy); }
export function none(): string { return every("-aab", /a/gy); }
export function nothing(): string { return every("ab", /x*/gy); }
export function nothingThenSome(): string { return every("xx-xx", /x*/gy); }
export function pairs(): string { return every("가나다-라", /[가-힣]/gy); }
export function high(): string { return every("😀😀a😀", /\p{Emoji}/gyu); }
export function lines(): string { return every("a\nb\nc", /^\w\n?/gmy); }
export function start(): string { return every("aaa", /^a/gy); }
export function longest(): string { return every("abcabcab", /abc|ab|(?<=c)a/gy); }
export function back(): string { return every("aabbcd", /(\w)\1/gy); }
export function ahead(): string { return every("a1b2c", /[a-z](?=\d)\d/gy); }
export function texts(): string { return ("aab-aa".match(/a/gy) ?? []).join(); }
export function noTexts(): boolean { return "baa".match(/a/gy) === null; }
export function replaced(): string { return "  a  b".replace(/ /gy, "_"); }
export function replacedAll(): string { return "112a3".replaceAll(/\d/gy, (d) => `<${d}>`); }
export function groups(): string { return "k=v;q=w-x=y".replace(/(?<k>\w)=(?<v>\w);?/gy, (_, k, v) => `${v}${k}.`); }
export function whereFound(): string { return `${"xab".search(/a/gy)} ${"abx".search(/a/gy)}`; }
export function parts(): string { const p = /a b/gy; return `${p} ${p.flags} ${p.sticky} ${p.global} ${/a/g.sticky}`; }

function read(text: string, flags: string): RegExp {
  const r = parseRegExp(text, flags);
  if (!r.ok) throw new Error(r.error);
  return r.pattern;
}

export function readStops(): string { return every("aab-aa", read("a", "yg")); }
export function readNone(): string { return every("-aab", read("a", "gy")); }
export function readNothing(): string { return every("xx-xx", read("x*", "gy")); }
export function readHigh(): string { return every("😀😀a😀", read("\\p{Emoji}", "gyu")); }
export function readBack(): string { return every("aabbcd", read("(\\w)\\1", "gy")); }
export function readReplaced(): string { return "112a3".replaceAll(read("\\d", "gy"), "."); }
export function readParts(): string { const p = read("a", "yg"); return `${p} ${p.sticky}`; }

const WORD = /\s*(\w+)/gy;
export function kept(n: i64): string {
  let out = "";
  for (let i = 0; i < 3; i++) {
    for (const m of "one two, three".matchAll(WORD)) out += `${m[1]}${n % 5}`;
  }
  return out;
}
export function anchoredLong(): boolean { return /^\d/.test("-".repeat(100_000) + "1"); }
