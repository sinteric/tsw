function tsw$encodeURIComponent(text: string): string {
  const size = tsw$bytes(text);
  const out: u8[] = [];
  for (let at: i64 = 0; at < size; at++) {
    const c = tsw$byte(text, at);
    if (tsw$keptInAddress(c)) {
      out.push(toU8(c));
    } else {
      out.push(37, tsw$hexDigit(c >> 4), tsw$hexDigit(c & 15));
    }
  }
  return tsw$written(out);
}

function tsw$keptInAddress(c: i64): boolean {
  return (
    (c >= 97 && c <= 122) ||
    (c >= 65 && c <= 90) ||
    (c >= 48 && c <= 57) ||
    (c >= 39 && c <= 42) ||
    c === 33 ||
    c === 45 ||
    c === 46 ||
    c === 95 ||
    c === 126
  );
}

function tsw$hexDigit(value: i64): u8 {
  return toU8(value < 10 ? 48 + value : 55 + value);
}

function tsw$decodeURIComponent(text: string): string {
  const size = tsw$bytes(text);
  const out: u8[] = [];
  let at: i64 = 0;
  while (at < size) {
    const c = tsw$byte(text, at);
    if (c !== 37) {
      out.push(toU8(c));
      at++;
      continue;
    }
    const high = at + 2 < size ? tsw$digitOf(tsw$byte(text, at + 1)) : 99;
    const low = high < 16 ? tsw$digitOf(tsw$byte(text, at + 2)) : 99;
    if (low > 15) {
      throw new tsw$URIError("URI malformed");
    }
    out.push(toU8(high * 16 + low));
    at += 3;
  }
  if (!tsw$isUtf8(out)) {
    throw new tsw$URIError("URI malformed");
  }
  return tsw$written(out);
}
