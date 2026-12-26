declare function loadNum(k: i64): Promise<i64>;

export function replaced(s: string, part: string, to: string): string {
  return s.replace(part, to) + "|" + s.replaceAll(part, to);
}

export function replacedBy(s: string, part: string): string {
  let n = 0;
  const once = s.replace(part, (found) => `<${found}>`);
  const all = s.replaceAll(part, (found) => {
    n += 1;
    return `${n}${found.toUpperCase()}`;
  });
  return `${once}|${all}|${n}`;
}

export function replacedKorean(s: string): string {
  const text = `가나 ${s} 다라 ${s}`;
  return text.replace("다", "$") + text.replaceAll(" ", "") + text.replaceAll("가나", () => "$&");
}

export function codes(s: string, i: i64): string {
  return `${s.charCodeAt(i) ?? -1} ${s.codePointAt(i) ?? -1} ${s.charCodeAt() ?? -1} ${s.codePointAt() ?? -1}`;
}

export function emojiCodes(i: i64): string {
  const s = "a😀나é";
  return `${s.charCodeAt(i) ?? -1} ${s.codePointAt(i) ?? -1}`;
}

export function spots(s: string, i: i64): string {
  return `${s[i] ?? "none"} ${s.at(i) ?? "none"} ${s.charAt(i)} ${s.charAt()}`;
}

export function emojiPlace(i: i64): string {
  const s = "a😀나é";
  return s[i] ?? "none";
}

export function emojiAt(i: i64): string {
  return "a😀나é".at(i) ?? "none";
}

export function finds(s: string, part: string, from: i64): string {
  const a = s.indexOf(part, from);
  const b = s.lastIndexOf(part, from);
  const c = s.lastIndexOf(part);
  return `${a} ${b} ${c} ${s.includes(part, from)} ${s.startsWith(part, from)} ${s.endsWith(part, from)}`;
}

export function emojiFinds(from: i64): string {
  const s = "😀나😀 b나";
  const parts = ["", "나", "😀", "b", "x", "나😀"];
  const out: string[] = [];
  for (const part of parts) {
    out.push(finds(s, part, from));
  }
  return out.join("; ");
}

export function splits(s: string, by: string, limit: i64): string {
  const parts = s.split(by, limit);
  return `${parts.length}:${parts.join("/")}`;
}

export function splitsEmoji(limit: i64): string {
  return "a나😀b".split("", limit).join("/");
}

export function characters(s: string): string {
  const all = [...s];
  let out = `${all.length}`;
  for (const c of `${s}😀다`) {
    if (c === " ") {
      continue;
    }
    if (c === "z") {
      break;
    }
    out += `.${c}`;
  }
  return out + ["<", ...s, ">"].join("_") + Array.from(s).toReversed().join("");
}

export function changed(s: string): string {
  let out = "";
  for (let c of s) {
    c += "!";
    out = c + out;
  }
  return out;
}

export function counted(s: string): i64 {
  let n = 0;
  for (const _ of s) {
    n++;
  }
  return n;
}

export function captured(s: string): string {
  const made: (() => string)[] = [];
  for (const c of s) {
    made.push(() => c);
  }
  return made.map((f) => f()).join(",");
}

export function joined(a: string, b: string): string {
  return a.concat(b, "-", a) + a.concat();
}

export function fromCodes(a: i64): string {
  return String.fromCharCode(a, 65) + String.fromCodePoint(a, 0x1f600);
}

export function fromPair(): string {
  return String.fromCharCode(0xd83d, 0xde00, 0xac00) + String.fromCodePoint() + String.fromCharCode();
}

export function lonely(): string {
  return String.fromCharCode(0xd83d);
}

export function lonelyPoint(): string {
  return String.fromCodePoint(0xd83d, 0xde00);
}

export function capital(s: string): string {
  const first = s[0];
  return first === null ? "" : first.toUpperCase() + s.slice(1);
}

export function digits(s: string): i64 {
  let total = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i) ?? 0;
    if (c >= 48 && c <= 57) {
      total = total * 10 + c - 48;
    }
  }
  return total;
}

export async function awaited(s: string): Promise<string> {
  let out = "";
  for (const c of `${s}😀b`) {
    const n = await loadNum(c.length);
    if (n === 3) {
      continue;
    }
    out += `${c}${n} `;
  }
  return out;
}
