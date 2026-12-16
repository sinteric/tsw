import { writeFileSync } from "node:fs";

const MAX_LEN = 1023;

function mappings(upper) {
  const out = [];
  for (let c = 0; c <= 0x10ffff; c++) {
    if (c >= 0xd800 && c <= 0xdfff) continue;
    const s = String.fromCodePoint(c);
    const t = upper ? s.toUpperCase() : s.toLowerCase();
    if (t !== s) out.push([c, [...t].map((x) => x.codePointAt(0))]);
  }
  return out;
}

function ranges(pairs, extra) {
  const out = [];
  for (const [c, t] of pairs) {
    const last = out[out.length - 1];
    if (t.length === 1) {
      const delta = t[0] - c;
      if (last && last.delta === delta && last.len < MAX_LEN) {
        if (last.len === 1 && (c - last.start === 1 || c - last.start === 2)) {
          last.step = c - last.start;
          last.len = 2;
          continue;
        }
        if (c === last.start + last.len * last.step) {
          last.len++;
          continue;
        }
      }
      out.push({ start: c, len: 1, step: 1, delta });
    } else {
      const bytes = Buffer.from(String.fromCodePoint(...t), "utf8");
      let at = extra.indexOf(bytes);
      if (at < 0) {
        at = extra.length;
        extra = Buffer.concat([extra, bytes]);
      }
      const units = String.fromCodePoint(...t).length;
      out.push({ start: c, len: 1, step: 1, multi: 0x40000000 | (units << 24) | (bytes.length << 16) | at });
    }
  }
  const words = [];
  for (const r of out) {
    words.push((r.start | (r.len << 21) | (r.step === 2 ? 0x80000000 : 0)) >>> 0);
    words.push((r.multi ?? r.delta) >>> 0);
  }
  return [words, extra];
}

function classes() {
  const cased = /\p{Cased}/u;
  const ignorable = /\p{Case_Ignorable}/u;
  const out = [];
  let prev = null;
  for (let c = 0; c <= 0x10ffff; c++) {
    if (c >= 0xd800 && c <= 0xdfff) {
      prev = null;
      continue;
    }
    const s = String.fromCodePoint(c);
    const k = ignorable.test(s) ? 2 : cased.test(s) ? 1 : 0;
    if (k && prev && prev.k === k && prev.end === c - 1) prev.end = c;
    else if (k) out.push((prev = { start: c, end: c, k }));
    else prev = null;
  }
  return out.flatMap((r) => [r.start, (r.end | (r.k === 2 ? 0x80000000 : 0)) >>> 0]);
}

function list(name, words) {
  const rows = [];
  for (let i = 0; i < words.length; i += 6) {
    rows.push("    " + words.slice(i, i + 6).map((w) => `0x${w.toString(16).padStart(8, "0")},`).join(" "));
  }
  return `pub(crate) const ${name}: [u32; ${words.length}] = [\n${rows.join("\n")}\n];\n`;
}

function blocks(pairs) {
  const words = new Array(16).fill(0);
  for (const [c] of pairs) {
    if (c >= 0x20000) throw new Error(`a mapping above U+1FFFF: U+${c.toString(16)}`);
    words[c >> 13] = (words[c >> 13] | (1 << ((c >> 8) & 31))) >>> 0;
  }
  return words;
}

let extra = Buffer.alloc(0);
const lowerPairs = mappings(false);
const upperPairs = mappings(true);
const [lower, e1] = ranges(lowerPairs, extra);
const [upper, e2] = ranges(upperPairs, e1);
extra = e2;
const bytes = [];
for (let i = 0; i < extra.length; i += 12) {
  bytes.push("    " + [...extra.subarray(i, i + 12)].map((b) => `0x${b.toString(16).padStart(2, "0")},`).join(" "));
}
const out =
  list("LOWER", lower) +
  "\n" +
  list("UPPER", upper) +
  "\n" +
  list("CLASS", classes()) +
  "\n" +
  list("BLOCKS", blocks([...lowerPairs, ...upperPairs])) +
  `\npub(crate) const EXTRA: [u8; ${extra.length}] = [\n${bytes.join("\n")}\n];\n`;
writeFileSync(new URL("../crates/tsw/src/casedata.rs", import.meta.url), out);
