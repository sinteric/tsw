function tsw$toUtf8(text: string): u8[] {
  return tsw$byteList(text);
}

function tsw$parseUtf8(bytes: readonly u8[]): string | null {
  const size = bytes.length;
  const marked =
    size >= 3 && tsw$at(bytes, 0) === 239 && tsw$at(bytes, 1) === 187 && tsw$at(bytes, 2) === 191;
  const own = marked ? bytes.slice(3) : bytes;
  return tsw$isUtf8(own) ? tsw$written(own) : null;
}

const tsw$letters64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const tsw$letters64url = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

function tsw$toBase64(
  bytes: readonly u8[],
  how?: { alphabet?: "base64" | "base64url"; omitPadding?: boolean },
): string {
  const letters = how?.alphabet === "base64url" ? tsw$letters64url : tsw$letters64;
  const size = bytes.length;
  const rest = size % 3;
  const out: u8[] = [];
  tsw$resize(out, idiv(size + 2, 3) * 4);
  let to: i64 = 0;
  for (let at: i64 = 0; at < size; at += 3) {
    const second = at + 1 < size ? toI64(tsw$at(bytes, at + 1)) : 0;
    const third = at + 2 < size ? toI64(tsw$at(bytes, at + 2)) : 0;
    const bits = toI64(tsw$at(bytes, at)) * 65536 + second * 256 + third;
    tsw$put(out, to, toU8(tsw$byte(letters, bits >> 18)));
    tsw$put(out, to + 1, toU8(tsw$byte(letters, (bits >> 12) & 63)));
    tsw$put(out, to + 2, toU8(tsw$byte(letters, (bits >> 6) & 63)));
    tsw$put(out, to + 3, toU8(tsw$byte(letters, bits & 63)));
    to += 4;
  }
  if (rest === 0) {
    return tsw$written(out);
  }
  if (how?.omitPadding === true) {
    tsw$resize(out, to - 3 + rest);
    return tsw$written(out);
  }
  tsw$put(out, to - 1, 61);
  if (rest === 1) {
    tsw$put(out, to - 2, 61);
  }
  return tsw$written(out);
}

const tsw$values64: readonly u8[] = [
  66, 66, 66, 66, 66, 66, 66, 66, 66, 64, 64, 66, 64, 64, 66, 66,
  66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66,
  64, 66, 66, 66, 66, 66, 66, 66, 66, 66, 66, 70, 66, 72, 66, 71,
  52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 66, 66, 66, 65, 66, 66,
  66, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14,
  15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 66, 66, 66, 66, 73,
  66, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
  41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 66, 66, 66, 66, 66,
];

function tsw$parseBase64(text: string): u8[] | null {
  const size = tsw$bytes(text);
  const out: u8[] = [];
  tsw$resize(out, idiv(size, 4) * 3 + 3);
  let to: i64 = 0;
  let bits: i64 = 0;
  let count: i64 = 0;
  let ends: i64 = 0;
  let plain = false;
  let url = false;
  for (let at: i64 = 0; at < size; at++) {
    const c = tsw$byte(text, at);
    let value: i64 = c < 128 ? toI64(tsw$at(tsw$values64, c)) : 66;
    if (value >= 64) {
      if (value === 64) {
        continue;
      }
      if (value === 65) {
        ends++;
        continue;
      }
      if (value === 66) {
        return null;
      }
      if (value < 72) {
        plain = true;
      } else {
        url = true;
      }
      value = 62 + (value % 2);
    }
    if (ends > 0) {
      return null;
    }
    bits = bits * 64 + value;
    count++;
    if (count === 4) {
      tsw$put(out, to, toU8(bits >> 16));
      tsw$put(out, to + 1, toU8((bits >> 8) & 255));
      tsw$put(out, to + 2, toU8(bits & 255));
      to += 3;
      bits = 0;
      count = 0;
    }
  }
  if (count === 1 || (plain && url) || (ends > 0 && ends !== (count === 0 ? 0 : 4 - count))) {
    return null;
  }
  const spare: i64 = count === 2 ? 16 : count === 3 ? 4 : 1;
  if (bits % spare !== 0) {
    return null;
  }
  if (count === 2) {
    tsw$put(out, to, toU8(bits >> 4));
  } else if (count === 3) {
    tsw$put(out, to, toU8(bits >> 10));
    tsw$put(out, to + 1, toU8((bits >> 2) & 255));
  }
  tsw$resize(out, count === 0 ? to : to + count - 1);
  return out;
}
