const LETTERS = ["A", "Q", "g", "w", "z", "9", "+", "/", "-", "_", "=", " ", "\n", "*", "é"];
const EDGES: u8[] = [0, 65, 127, 128, 143, 144, 159, 160, 187, 191, 192, 194, 223, 224, 237, 239, 240, 244, 245, 255];
const TEXTS = ["", "a", "ab", "abc", "안녕하세요", "a😀b", "\u{feff}a", "a\u{feff}", "\0\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10ffff}"];

type Dice = { seed: i64 };

function roll(dice: Dice, sides: i64): i64 {
  dice.seed = (dice.seed * 48271) % 2147483647;
  return dice.seed % sides;
}

function shown(bytes: readonly u8[] | null): string {
  return bytes === null ? "-" : `[${bytes.join()}]`;
}

function there(text: string): string {
  const bytes = toUtf8(text);
  const all = [
    toBase64(bytes),
    toBase64(bytes, { omitPadding: true }),
    toBase64(bytes, { alphabet: "base64url" }),
    toBase64(bytes, { alphabet: "base64url", omitPadding: true }),
  ];
  const back = all.map((t) => parseUtf8(parseBase64(t) ?? []) ?? "-");
  return `${shown(bytes)} ${all.join()} ${back.join()} ${parseUtf8(bytes) ?? "-"}`;
}

export function written(): string {
  return TEXTS.map((t) => there(t)).join("\n");
}

export function given(text: string): string {
  return `${there(text)} ${shown(parseBase64(text))}`;
}

export function letters(seed: i64): string {
  const dice: Dice = { seed: Math.abs(seed % 100000) + 1 };
  const out: string[] = [];
  for (let i = 0; i < 300; i++) {
    const most = roll(dice, 4) === 0 ? LETTERS.length : 6 + roll(dice, 3) * 2;
    let text = "";
    for (let left = roll(dice, 9); left > 0; left--) {
      text += LETTERS[roll(dice, most)] ?? "";
    }
    text += ["", "", "=", "==", " = ="][roll(dice, 5)] ?? "";
    out.push(shown(parseBase64(text)));
  }
  return out.join("");
}

export function edges(seed: i64): string {
  const dice: Dice = { seed: Math.abs(seed % 100000) + 1 };
  const out: string[] = [];
  for (let i = 0; i < 300; i++) {
    const bytes: u8[] = [];
    for (let left = 1 + roll(dice, 4); left > 0; left--) {
      bytes.push(EDGES[roll(dice, EDGES.length)] ?? 0);
    }
    const text = parseUtf8(bytes);
    out.push(text === null ? "-" : `${text}${shown(toUtf8(text))}`);
    const written = toBase64(bytes);
    out.push(`${written}${shown(parseBase64(written))}`);
  }
  return out.join("");
}

export function changed(text: string): string {
  const bytes = toUtf8(text);
  bytes.push(33);
  const kept = [...bytes];
  bytes.reverse();
  return `${parseUtf8(kept) ?? "-"} ${parseUtf8(bytes) ?? "-"}`;
}
