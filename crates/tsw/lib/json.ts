type tsw$JsonIn = {
  readonly text: string;
  readonly size: i64;
  at: i64;
  from: i64;
  word: string;
  low: i64;
  high: i64;
  depth: i64;
  first: boolean;
};

type tsw$JsonOut = { readonly out: string[]; readonly gap: string; depth: i64; first: boolean };

function tsw$parseJson<T>(
  text: string,
): { ok: true; value: T } | { ok: false; error: string } {
  const r: tsw$JsonIn = {
    text,
    size: tsw$bytes(text),
    at: 0,
    from: 0,
    word: "",
    low: 0,
    high: 0,
    depth: 0,
    first: false,
  };
  try {
    const value = tsw$readJson<T>(r);
    if (tsw$readSpace(r) >= 0) {
      throw tsw$broken(r, "the end of the text");
    }
    return { ok: true, value };
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : "" };
  }
}

function tsw$readSpace(r: tsw$JsonIn): i64 {
  const text = r.text;
  const size = r.size;
  let at = r.at;
  while (at < size) {
    const c = tsw$byte(text, at);
    if (c > 32 || (c !== 32 && c !== 10 && c !== 13 && c !== 9)) {
      r.at = at;
      return c;
    }
    at++;
  }
  r.at = at;
  return -1;
}

function tsw$cutShort(text: string, from: i64, to: i64): string {
  let end = to;
  if (to - from > 40) {
    end = from + 40;
    while ((tsw$byte(text, end) & 0xc0) === 0x80) {
      end--;
    }
  }
  return tsw$cut(text, from, end) + (end < to ? "..." : "");
}

function tsw$closing(text: string, from: i64): i64 {
  const size = tsw$bytes(text);
  let at = from + 1;
  while (at < size) {
    const c = tsw$byte(text, at);
    if (c === 34) {
      return at;
    }
    at += c === 92 ? 2 : 1;
  }
  return size;
}

function tsw$foundAt(text: string, at: i64): string {
  if (at >= tsw$bytes(text)) {
    return "the end of the text";
  }
  const c = tsw$byte(text, at);
  if (c === 123) {
    return "an object";
  }
  if (c === 91) {
    return "a list";
  }
  if (c === 34) {
    const end = tsw$closing(text, at);
    return "\"" + tsw$cutShort(text, at + 1, end) + "\"";
  }
  let end = at;
  while (end < tsw$bytes(text) && tsw$inWord(tsw$byte(text, end))) {
    end++;
  }
  return end > at ? tsw$cutShort(text, at, end) : "'" + tsw$char(tsw$code(text, at)) + "'";
}

function tsw$inWord(c: i64): boolean {
  return (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 43 || c === 45 || c === 46;
}

function tsw$plainName(text: string): boolean {
  const size = tsw$bytes(text);
  for (let i: i64 = 0; i < size; i++) {
    const c = tsw$byte(text, i);
    const letter = (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95 || c === 36 || c >= 128;
    if (!letter && (i === 0 || c < 48 || c > 57)) {
      return false;
    }
  }
  return size > 0;
}

function tsw$pathTo(text: string, end: i64): string {
  const names: string[] = [];
  const spots: i64[] = [];
  let at: i64 = 0;
  let naming = false;
  while (at < end) {
    const c = tsw$byte(text, at);
    const last = spots.length - 1;
    if (c === 34) {
      const to = tsw$closing(text, at);
      if (naming && to < end) {
        const name = tsw$cutShort(text, at + 1, to);
        names[last] = tsw$plainName(name) ? "." + name : "[\"" + name + "\"]";
      }
      at = to;
    } else if (c === 123 || c === 91) {
      naming = c === 123;
      names.push(naming ? "" : "[0]");
      spots.push(naming ? -1 : 0);
    } else if (c === 125 || c === 93) {
      names.pop();
      spots.pop();
      naming = false;
    } else if (c === 58) {
      naming = false;
    } else if (c === 44 && last >= 0) {
      const spot = tsw$at(spots, last);
      naming = spot < 0;
      if (naming) {
        names[last] = "";
      } else {
        spots[last] = spot + 1;
        names[last] = "[" + String(spot + 1) + "]";
      }
    }
    at++;
  }
  const path = names.join("");
  return tsw$bytes(path) > 0 && tsw$byte(path, 0) === 46 ? path.slice(1) : path;
}

function tsw$lineOf(text: string, at: i64): string {
  let line: i64 = 1;
  for (let i: i64 = 0; i < at; i++) {
    if (tsw$byte(text, i) === 10) {
      line++;
    }
  }
  return "line " + String(line);
}

function tsw$wrongAt(r: tsw$JsonIn, at: i64, why: string): Error {
  const path = tsw$pathTo(r.text, at);
  return new Error(tsw$lineOf(r.text, at) + (path === "" ? "" : ", " + path) + ": " + why);
}

function tsw$unlike(r: tsw$JsonIn, at: i64, what: string): Error {
  return tsw$wrongAt(r, at, "expected " + what + ", not " + tsw$foundAt(r.text, at));
}

function tsw$broken(r: tsw$JsonIn, what: string): Error {
  let start = r.at;
  while (start > 0 && tsw$byte(r.text, start - 1) !== 10) {
    start--;
  }
  const column = tsw$units(r.text, r.at) - tsw$units(r.text, start) + 1;
  const place = tsw$lineOf(r.text, r.at) + ", column " + String(column);
  return new Error(place + ": expected " + what + ", not " + tsw$foundAt(r.text, r.at));
}

function tsw$lacking(r: tsw$JsonIn, at: i64, name: string): Error {
  return tsw$wrongAt(r, at, "\"" + name + "\" is missing");
}

function tsw$twice(r: tsw$JsonIn, name: string): Error {
  return tsw$wrongAt(r, r.from, "\"" + name + "\" is there twice");
}

function tsw$readOpen(r: tsw$JsonIn, open: i64, what: string): i64 {
  if (tsw$readSpace(r) !== open) {
    throw tsw$unlike(r, r.at, what);
  }
  const from = r.at;
  if (r.depth === 128) {
    throw tsw$wrongAt(r, from, "lists and objects are nested more than 128 deep");
  }
  r.depth++;
  r.at = from + 1;
  r.first = true;
  return from;
}

function tsw$readNext(r: tsw$JsonIn, close: i64): boolean {
  const c = tsw$readSpace(r);
  const first = r.first;
  r.first = false;
  if (c === close) {
    r.at++;
    r.depth--;
    return false;
  }
  if (!first) {
    if (c !== 44) {
      throw tsw$broken(r, close === 93 ? "',' or ']'" : "',' or '}'");
    }
    r.at++;
  }
  return true;
}

function tsw$readKey(r: tsw$JsonIn): boolean {
  if (!tsw$readNext(r, 125)) {
    return false;
  }
  if (tsw$readSpace(r) !== 34) {
    throw tsw$broken(r, "a name in double quotes");
  }
  tsw$readQuoted(r);
  if (tsw$readSpace(r) !== 58) {
    throw tsw$broken(r, "':'");
  }
  r.at++;
  return true;
}

function tsw$readIs(r: tsw$JsonIn, name: string): boolean {
  return r.high - r.low === tsw$bytes(name) && tsw$holds(r.word, name, r.low);
}

function tsw$readQuoted(r: tsw$JsonIn): void {
  const text = r.text;
  const size = r.size;
  const from = r.at;
  let at = from + 1;
  while (at < size) {
    const c = tsw$byte(text, at);
    if (c === 34) {
      r.from = from;
      r.word = text;
      r.low = from + 1;
      r.high = at;
      r.at = at + 1;
      return;
    }
    if (c === 92) {
      tsw$readEscapes(r, at);
      return;
    }
    if (c < 32) {
      break;
    }
    at++;
  }
  r.at = at;
  throw tsw$unended(r);
}

function tsw$unended(r: tsw$JsonIn): Error {
  if (r.at >= r.size) {
    return new Error(tsw$lineOf(r.text, r.at) + ": a text has no closing '\"'");
  }
  const code = tsw$byte(r.text, r.at);
  const written = code === 10 ? "\\n" : code === 9 ? "\\t" : code === 13 ? "\\r" : "\\u00" + tsw$hexPair(code);
  r.first = false;
  return tsw$wrongAt(r, r.at, "this character must be written " + written + " in a text");
}

function tsw$hexPair(code: i64): string {
  return code.toString(16).padStart(2, "0");
}

function tsw$readEscapes(r: tsw$JsonIn, first: i64): void {
  const text = r.text;
  const size = r.size;
  const from = r.at;
  const parts: string[] = [];
  let start = from + 1;
  let at = first;
  while (at < size) {
    const c = tsw$byte(text, at);
    if (c === 34) {
      parts.push(tsw$cut(text, start, at));
      const word = parts.join("");
      r.from = from;
      r.word = word;
      r.low = 0;
      r.high = tsw$bytes(word);
      r.at = at + 1;
      return;
    }
    if (c < 32) {
      break;
    }
    if (c === 92) {
      parts.push(tsw$cut(text, start, at));
      r.at = at;
      parts.push(tsw$readEscape(r));
      at = r.at;
      start = at;
    } else {
      at++;
    }
  }
  r.at = at;
  throw tsw$unended(r);
}

function tsw$readEscape(r: tsw$JsonIn): string {
  const at = r.at;
  const c = at + 1 < r.size ? tsw$byte(r.text, at + 1) : -1;
  r.at = at + 2;
  switch (c) {
    case 34:
      return "\"";
    case 92:
      return "\\";
    case 47:
      return "/";
    case 98:
      return "\b";
    case 102:
      return "\f";
    case 110:
      return "\n";
    case 114:
      return "\r";
    case 116:
      return "\t";
    case 117:
      return tsw$char(tsw$readUnits(r, at));
    default:
      throw tsw$noEscape(r, at, 2);
  }
}

function tsw$noEscape(r: tsw$JsonIn, at: i64, size: i64): Error {
  const end = at + size < r.size ? at + size : r.size;
  return tsw$wrongAt(r, r.from, tsw$cutShort(r.text, at, end) + " is no character here");
}

function tsw$readHex(r: tsw$JsonIn, from: i64): i64 {
  let code: i64 = 0;
  for (let i = from; i < from + 4; i++) {
    const c = i < r.size ? tsw$byte(r.text, i) : 0;
    const digit = c >= 48 && c <= 57 ? c - 48 : (c | 32) >= 97 && (c | 32) <= 102 ? (c | 32) - 87 : -1;
    if (digit < 0) {
      return -1;
    }
    code = code * 16 + digit;
  }
  return code;
}

function tsw$readUnits(r: tsw$JsonIn, at: i64): i64 {
  const code = tsw$readHex(r, at + 2);
  if (code < 0) {
    throw tsw$noEscape(r, at, 6);
  }
  r.at = at + 6;
  if (code < 0xd800 || code > 0xdfff) {
    return code;
  }
  const more = code < 0xdc00 && at + 7 < r.size && tsw$byte(r.text, at + 6) === 92 && tsw$byte(r.text, at + 7) === 117;
  const low = more ? tsw$readHex(r, at + 8) : -1;
  if (low < 0xdc00 || low > 0xdfff) {
    throw tsw$wrongAt(r, at, tsw$cut(r.text, at, at + 6) + " is half of a character, and its other half is missing");
  }
  r.at = at + 12;
  return 0x10000 + (code - 0xd800) * 1024 + (low - 0xdc00);
}

function tsw$readWord(r: tsw$JsonIn, what: string): void {
  if (tsw$readSpace(r) !== 34) {
    throw tsw$unlike(r, r.at, what);
  }
  tsw$readQuoted(r);
}

function tsw$wordRead(r: tsw$JsonIn): string {
  return tsw$cut(r.word, r.low, r.high);
}

function tsw$readString(r: tsw$JsonIn): string {
  tsw$readWord(r, "a text");
  return tsw$wordRead(r);
}

function tsw$readFormed<F>(r: tsw$JsonIn, what: string): string {
  const text = tsw$readString(r);
  if (!tsw$hasForm<F>(text)) {
    throw tsw$unlike(r, r.from, what);
  }
  return text;
}

function tsw$readFormedName<F>(r: tsw$JsonIn): string | null {
  const text = tsw$wordRead(r);
  return tsw$hasForm<F>(text) ? text : null;
}

function tsw$readName<K>(r: tsw$JsonIn, what: string): K {
  tsw$readWord(r, what);
  const key = tsw$jsonName<K>(r);
  if (key === null) {
    throw tsw$unlike(r, r.from, what);
  }
  return key;
}

function tsw$readAmong<N>(r: tsw$JsonIn, all: N[], what: string): N {
  tsw$readSpace(r);
  const from = r.at;
  const n = tsw$readJson<N>(r);
  if (!all.includes(n)) {
    throw tsw$unlike(r, from, what);
  }
  return n;
}

function tsw$readForm(r: tsw$JsonIn): i64 {
  const c = tsw$readSpace(r);
  switch (c) {
    case 34:
      return 0;
    case 116:
    case 102:
      return 2;
    case 91:
      return 3;
    case 123:
      return 4;
    default:
      return c === 45 || (c >= 48 && c <= 57) ? 1 : -1;
  }
}

function tsw$readBoolean(r: tsw$JsonIn): boolean {
  const c = tsw$readSpace(r);
  if (c === 116 && tsw$holds(r.text, "true", r.at)) {
    r.at += 4;
    return true;
  }
  if (c === 102 && tsw$holds(r.text, "false", r.at)) {
    r.at += 5;
    return false;
  }
  throw tsw$unlike(r, r.at, "true or false");
}

function tsw$readExactly(r: tsw$JsonIn, value: boolean): void {
  tsw$readSpace(r);
  const from = r.at;
  if (tsw$readBoolean(r) !== value) {
    throw tsw$unlike(r, from, String(value));
  }
}

function tsw$readNull(r: tsw$JsonIn): boolean {
  if (tsw$readSpace(r) !== 110 || !tsw$holds(r.text, "null", r.at)) {
    return false;
  }
  r.at += 4;
  return true;
}

function tsw$readDigits(r: tsw$JsonIn, from: i64): i64 {
  let at = from;
  while (at < r.size && tsw$byte(r.text, at) >= 48 && tsw$byte(r.text, at) <= 57) {
    at++;
  }
  return at;
}

function tsw$readNumber(r: tsw$JsonIn, what: string): string {
  const c = tsw$readSpace(r);
  const from = r.at;
  if (c !== 45 && (c < 48 || c > 57)) {
    throw tsw$unlike(r, from, what);
  }
  const text = r.text;
  const first = c === 45 ? from + 1 : from;
  let at = tsw$readDigits(r, first);
  let right = at > first && (at === first + 1 || tsw$byte(text, first) !== 48);
  if (right && at < r.size && tsw$byte(text, at) === 46) {
    const start = at + 1;
    at = tsw$readDigits(r, start);
    right = at > start;
  }
  if (right && at < r.size && (tsw$byte(text, at) | 32) === 101) {
    const sign = at + 1 < r.size ? tsw$byte(text, at + 1) : 0;
    const start = sign === 43 || sign === 45 ? at + 2 : at + 1;
    at = tsw$readDigits(r, start);
    right = at > start;
  }
  if (!right || (at < r.size && tsw$inWord(tsw$byte(text, at)))) {
    throw tsw$unlike(r, from, what);
  }
  r.from = from;
  r.at = at;
  return tsw$cut(text, from, at);
}

function tsw$plainNumber(text: string): string | null {
  const e = Math.max(text.indexOf("e"), text.indexOf("E"));
  const size = e < 0 ? 0 : parseI64(text.slice(e + 1));
  const less = text.startsWith("-");
  const front = text.slice(less ? 1 : 0, e < 0 ? text.length : e);
  const point = front.indexOf(".");
  const whole = point < 0 ? front : front.slice(0, point);
  let digits = point < 0 ? front : whole + front.slice(point + 1);
  let zeros = 0;
  while (zeros < digits.length && tsw$byte(digits, zeros) === 48) {
    zeros++;
  }
  if (zeros === digits.length) {
    return "0";
  }
  if (size === null || size > 400 || size < -400) {
    return null;
  }
  const places = whole.length + size;
  if (places <= 0) {
    digits = "0." + "0".repeat(-places) + digits;
  } else if (places >= digits.length) {
    digits = digits + "0".repeat(places - digits.length);
  } else {
    digits = digits.slice(0, places) + "." + digits.slice(places);
  }
  let start = 0;
  while (start + 1 < digits.length && tsw$byte(digits, start) === 48 && tsw$byte(digits, start + 1) !== 46) {
    start++;
  }
  return (less ? "-" : "") + digits.slice(start);
}

function tsw$wholeNumber(written: string): string | null {
  const text = tsw$plainNumber(written);
  const point = text === null ? -1 : text.indexOf(".");
  if (text === null || point < 0) {
    return text;
  }
  for (let i = point + 1; i < text.length; i++) {
    if (tsw$byte(text, i) !== 48) {
      return null;
    }
  }
  return text.slice(0, point);
}

function tsw$readOddWhole(r: tsw$JsonIn, low: i64, high: i64): i64 {
  const written = tsw$readNumber(r, "a whole number");
  const text = tsw$wholeNumber(written);
  const value = text === null ? null : parseI64(text);
  if (text === null) {
    throw tsw$unlike(r, r.from, "a whole number");
  }
  if (value === null || value < low || value > high) {
    throw tsw$unlike(r, r.from, "a whole number from " + String(low) + " to " + String(high));
  }
  return value;
}

function tsw$readWhole(r: tsw$JsonIn, low: i64, high: i64): i64 {
  const c = tsw$readSpace(r);
  const text = r.text;
  const from = c === 45 ? r.at + 1 : r.at;
  const most = from + 18 < r.size ? from + 18 : r.size;
  let at = from;
  let value: i64 = 0;
  while (at < most) {
    const digit = tsw$byte(text, at) - 48;
    if (digit < 0 || digit > 9) {
      break;
    }
    value = value * 10 + digit;
    at++;
  }
  const more = at < r.size && tsw$inWord(tsw$byte(text, at));
  const signed = c === 45 ? -value : value;
  const odd = at === from || more || (at > from + 1 && tsw$byte(text, from) === 48);
  if (odd || signed < low || signed > high) {
    return tsw$readOddWhole(r, low, high);
  }
  r.at = at;
  return signed;
}

function tsw$readI8(r: tsw$JsonIn): i8 {
  return toI8(tsw$readWhole(r, -128, 127));
}

function tsw$readI16(r: tsw$JsonIn): i16 {
  return toI16(tsw$readWhole(r, -32768, 32767));
}

function tsw$readI32(r: tsw$JsonIn): i32 {
  return toI32(tsw$readWhole(r, -2147483648, 2147483647));
}

function tsw$readI64(r: tsw$JsonIn): i64 {
  return tsw$readWhole(r, -9223372036854775808, 9223372036854775807);
}

function tsw$readU8(r: tsw$JsonIn): u8 {
  return toU8(tsw$readWhole(r, 0, 255));
}

function tsw$readU16(r: tsw$JsonIn): u16 {
  return toU16(tsw$readWhole(r, 0, 65535));
}

function tsw$readU32(r: tsw$JsonIn): u32 {
  return toU32(tsw$readWhole(r, 0, 4294967295));
}

function tsw$readU64(r: tsw$JsonIn): u64 {
  const text = tsw$wholeNumber(tsw$readNumber(r, "a whole number"));
  if (text === null) {
    throw tsw$unlike(r, r.from, "a whole number");
  }
  const size = tsw$bytes(text);
  let value: u64 = 0;
  let fits = size <= 20;
  for (let i: i64 = 0; i < size && fits; i++) {
    const digit = tsw$byte(text, i) - 48;
    fits = digit >= 0 && (value < 1844674407370955161 || (value === 1844674407370955161 && digit <= 5));
    if (fits) {
      value = value * 10 + toU64(digit);
    }
  }
  if (!fits) {
    throw tsw$unlike(r, r.from, "a whole number from 0 to 18446744073709551615");
  }
  return value;
}

function tsw$readF64(r: tsw$JsonIn): number {
  const c = tsw$readSpace(r);
  const text = r.text;
  const from = c === 45 ? r.at + 1 : r.at;
  const most = from + 16 < r.size ? from + 16 : r.size;
  let at = from;
  let point: i64 = -1;
  let value: i64 = 0;
  while (at < most) {
    const byte = tsw$byte(text, at);
    if (byte >= 48 && byte <= 57) {
      value = value * 10 + byte - 48;
    } else if (byte === 46 && point < 0) {
      point = at;
    } else {
      break;
    }
    at++;
  }
  const more = at < r.size && tsw$inWord(tsw$byte(text, at));
  const whole = (point < 0 ? at : point) - from;
  if (more || whole === 0 || point === at - 1 || at - from > 15 || (whole > 1 && tsw$byte(text, from) === 48)) {
    return tsw$readOddNumber(r);
  }
  r.from = r.at;
  r.at = at;
  const size = point < 0 ? toF64(value) : toF64(value) / tsw$tenTo(at - point - 1);
  return c === 45 ? -size : size;
}

function tsw$readOddNumber(r: tsw$JsonIn): number {
  const value = tsw$parseF64(tsw$readNumber(r, "a number"));
  if (value === null) {
    throw tsw$changed(r, "a number");
  }
  return value;
}

function tsw$readF32(r: tsw$JsonIn): f32 {
  const value = tsw$parseF32(tsw$readNumber(r, "a number"));
  if (value === null) {
    throw tsw$changed(r, "an f32");
  }
  return value;
}

function tsw$changed(r: tsw$JsonIn, type: string): Error {
  const written = tsw$foundAt(r.text, r.from);
  const whole = tsw$readDigits(r, tsw$byte(r.text, r.from) === 45 ? r.from + 1 : r.from) === r.at;
  return tsw$wrongAt(r, r.from, written + (whole ? " has more digits than " : " is too large for ") + type + (whole ? " keeps" : ""));
}

function tsw$readDecimal(r: tsw$JsonIn): decimal {
  const written = tsw$readNumber(r, "a number");
  const plain = tsw$bytes(written) < 60 && written.indexOf("e") < 0 && written.indexOf("E") < 0 ? written : tsw$plainNumber(written);
  const value = plain === null ? null : parseDecimal(plain);
  if (value === null) {
    throw tsw$unlike(r, r.from, "a number that a decimal holds");
  }
  return value;
}

function tsw$readNullable<T>(r: tsw$JsonIn): T | null {
  return tsw$readNull(r) ? null : tsw$readJson<T>(r);
}

function tsw$readList<T>(r: tsw$JsonIn): T[] {
  const out: T[] = [];
  tsw$readOpen(r, 91, "a list");
  while (tsw$readNext(r, 93)) {
    out.push(tsw$readJson<T>(r));
  }
  return out;
}

function tsw$readSpot(r: tsw$JsonIn, from: i64, size: string): void {
  if (!tsw$readNext(r, 93)) {
    throw tsw$wrongAt(r, from, "expected a list of " + size + ", and this one is shorter");
  }
}

function tsw$readLast(r: tsw$JsonIn, from: i64, size: string): void {
  if (tsw$readNext(r, 93)) {
    throw tsw$wrongAt(r, from, "expected a list of " + size + ", and this one is longer");
  }
}

function tsw$readAny(r: tsw$JsonIn): void {
  const c = tsw$readSpace(r);
  if (c === 34) {
    tsw$readQuoted(r);
  } else if (c === 123) {
    tsw$readOpen(r, 123, "");
    while (tsw$readKey(r)) {
      tsw$readAny(r);
    }
  } else if (c === 91) {
    tsw$readOpen(r, 91, "");
    while (tsw$readNext(r, 93)) {
      tsw$readAny(r);
    }
  } else if (c === 116 || c === 102) {
    tsw$readBoolean(r);
  } else if (!tsw$readNull(r)) {
    tsw$readNumber(r, "a value");
  }
}

function tsw$readTag(r: tsw$JsonIn, name: string, quoted: boolean, what: string): void {
  const from = tsw$readOpen(r, 123, "an object");
  while (tsw$readKey(r)) {
    if (!tsw$readIs(r, name)) {
      tsw$readAny(r);
      continue;
    }
    if (quoted) {
      tsw$readWord(r, what);
    } else {
      tsw$readSpace(r);
      const at = r.at;
      const size: i64 = tsw$readBoolean(r) ? 4 : 5;
      r.from = at;
      r.word = r.text;
      r.low = at;
      r.high = at + size;
    }
    r.at = from;
    r.depth--;
    return;
  }
  throw tsw$lacking(r, from, name);
}

function tsw$readMember(
  r: tsw$JsonIn,
  names: readonly string[],
  members: readonly string[],
  what: string,
): i64 {
  const from = tsw$readOpen(r, 123, "an object");
  const seen: boolean[] = names.map(() => false);
  while (tsw$readKey(r)) {
    for (let i = 0; i < names.length; i++) {
      if (tsw$readIs(r, names[i]!)) {
        seen[i] = true;
      }
    }
    tsw$readAny(r);
  }
  r.at = from;
  let found: i64 = -1;
  let near = 0;
  for (let k = 0; k < members.length; k++) {
    const own = members[k]!;
    let missing = 0;
    let more = 0;
    for (let i = 0; i < names.length; i++) {
      const has = tsw$byte(own, i) === 49;
      if (has && !seen[i]!) {
        missing++;
      } else if (!has && seen[i]!) {
        more++;
      }
    }
    if (more > 0) {
      continue;
    }
    if (missing === 0) {
      return k;
    }
    found = k;
    near++;
  }
  if (near === 1) {
    return found;
  }
  const given = names.filter((_, i) => seen[i]!).map((name) => "\"" + name + "\"");
  const all = given.length === 0 ? "none of these" : given.join(" and ");
  throw tsw$wrongAt(r, from, "expected an object with " + what + ", not one with " + all);
}

function tsw$Record$readJson<V>(r: tsw$JsonIn): tsw$Map<string, V> {
  const out = tsw$Map$_new<string, V>();
  tsw$readOpen(r, 123, "an object");
  while (tsw$readKey(r)) {
    const key = tsw$wordRead(r);
    if (tsw$Map$has(out, key)) {
      throw tsw$twice(r, key);
    }
    tsw$Map$set(out, key, tsw$readJson<V>(r));
  }
  return out;
}

function tsw$Partial$readJson<K, V>(r: tsw$JsonIn): tsw$Map<K, V> {
  const out = tsw$Map$_new<K, V>();
  tsw$readOpen(r, 123, "an object");
  while (tsw$readKey(r)) {
    const key = tsw$jsonName<K>(r);
    if (key === null) {
      tsw$readAny(r);
      continue;
    }
    if (tsw$Map$has(out, key)) {
      throw tsw$twice(r, String(key));
    }
    tsw$Map$set(out, key, tsw$readJson<V>(r));
  }
  return out;
}

function tsw$Keyed$readJson<K, V>(r: tsw$JsonIn, all: readonly K[]): tsw$Keyed<K, V> {
  const from = tsw$readOpen(r, 123, "an object");
  const keys: K[] = [];
  const values: V[] = [];
  while (tsw$readKey(r)) {
    const key = tsw$jsonName<K>(r);
    if (key === null) {
      tsw$readAny(r);
      continue;
    }
    if (keys.includes(key)) {
      throw tsw$twice(r, String(key));
    }
    keys.push(key);
    values.push(tsw$readJson<V>(r));
  }
  for (const key of all) {
    if (!keys.includes(key)) {
      throw tsw$lacking(r, from, String(key));
    }
  }
  return tsw$Keyed$_from(keys, values);
}

function tsw$writtenDate<T>(r: tsw$JsonIn, from: (text: string) => T): T {
  const text = tsw$readString(r);
  try {
    return from(text);
  } catch (e) {
    throw tsw$wrongAt(r, r.from, e instanceof Error ? e.message : "");
  }
}

function tsw$PlainDate$readJson(r: tsw$JsonIn): tsw$PlainDate {
  return tsw$writtenDate(r, (text) => tsw$PlainDateLike$_text(text).is);
}

function tsw$PlainTime$readJson(r: tsw$JsonIn): tsw$PlainTime {
  return tsw$writtenDate(r, (text) => tsw$PlainTimeLike$_text(text).is);
}

function tsw$PlainDateTime$readJson(r: tsw$JsonIn): tsw$PlainDateTime {
  return tsw$writtenDate(r, (text) => tsw$PlainDateTimeLike$_text(text).is);
}

function tsw$Instant$readJson(r: tsw$JsonIn): tsw$Instant {
  return tsw$writtenDate(r, (text) => tsw$InstantLike$_text(text).is);
}

function tsw$ZonedDateTime$readJson(r: tsw$JsonIn): tsw$ZonedDateTime {
  return tsw$writtenDate(r, (text) => tsw$ZonedDateTimeLike$_text(text).is);
}

function tsw$Duration$readJson(r: tsw$JsonIn): tsw$Duration {
  return tsw$writtenDate(r, (text) => tsw$DurationLike$_text(text).is);
}

function tsw$JSON$stringify$static<T>(value: T, gap: string): string {
  const w: tsw$JsonOut = { out: [], gap, depth: 0, first: false };
  tsw$writeJson(w, value);
  return w.out.join("");
}

function tsw$indentOf(size: i64): string {
  return " ".repeat(size < 0 ? 0 : size > 10 ? 10 : size);
}

function tsw$writeLine(w: tsw$JsonOut): void {
  if (w.gap !== "") {
    w.out.push("\n");
    for (let i: i64 = 0; i < w.depth; i++) {
      w.out.push(w.gap);
    }
  }
}

function tsw$writeOpen(w: tsw$JsonOut, open: string): void {
  if (w.depth === 128) {
    throw new Error("the value is nested more than 128 deep, or it holds itself");
  }
  w.depth++;
  w.first = true;
  w.out.push(open);
}

function tsw$writeNext(w: tsw$JsonOut): void {
  if (!w.first) {
    w.out.push(",");
  }
  w.first = false;
  tsw$writeLine(w);
}

function tsw$writeKey(w: tsw$JsonOut, key: string): void {
  tsw$writeNext(w);
  w.out.push(key);
  w.out.push(w.gap === "" ? ":" : ": ");
}

function tsw$writeClose(w: tsw$JsonOut, close: string): void {
  w.depth--;
  if (!w.first) {
    tsw$writeLine(w);
  }
  w.first = false;
  w.out.push(close);
}

function tsw$inQuotes(s: string): string {
  const size = tsw$bytes(s);
  const parts: string[] = ["\""];
  let start: i64 = 0;
  for (let i: i64 = 0; i < size; i++) {
    const c = tsw$byte(s, i);
    if (c >= 32 && c !== 34 && c !== 92) {
      continue;
    }
    parts.push(tsw$cut(s, start, i));
    start = i + 1;
    parts.push(tsw$escaped(c));
  }
  parts.push(tsw$cut(s, start, size));
  parts.push("\"");
  return parts.join("");
}

function tsw$escaped(c: i64): string {
  switch (c) {
    case 34:
      return "\\\"";
    case 92:
      return "\\\\";
    case 8:
      return "\\b";
    case 9:
      return "\\t";
    case 10:
      return "\\n";
    case 12:
      return "\\f";
    case 13:
      return "\\r";
    default:
      return "\\u00" + tsw$hexPair(c);
  }
}

function tsw$writeString(w: tsw$JsonOut, s: string): void {
  const size = tsw$bytes(s);
  for (let i: i64 = 0; i < size; i++) {
    const c = tsw$byte(s, i);
    if (c < 32 || c === 34 || c === 92) {
      w.out.push(tsw$inQuotes(s));
      return;
    }
  }
  w.out.push("\"");
  w.out.push(s);
  w.out.push("\"");
}

function tsw$writeNumber(w: tsw$JsonOut, x: number): void {
  w.out.push(x - x === 0 ? String(x) : "null");
}

function tsw$writeSingle(w: tsw$JsonOut, x: f32): void {
  w.out.push(x - x === 0 ? String(x) : "null");
}

function tsw$writePlain<T>(w: tsw$JsonOut, x: T): void {
  w.out.push(String(x));
}

function tsw$writeNullable<T>(w: tsw$JsonOut, x: T | null): void {
  if (x === null) {
    w.out.push("null");
  } else {
    tsw$writeJson<T>(w, x);
  }
}

function tsw$writeNoClass(): Error {
  return new tsw$TypeError("an object of a class has no JSON text: write an object with the fields to keep");
}

function tsw$writeList<T>(w: tsw$JsonOut, xs: readonly T[]): void {
  tsw$writeOpen(w, "[");
  for (let i = 0; i < xs.length; i++) {
    tsw$writeNext(w);
    tsw$writeJson<T>(w, tsw$at(xs, i));
  }
  tsw$writeClose(w, "]");
}

function tsw$writePairs<K, V>(w: tsw$JsonOut, keys: readonly K[], values: readonly V[]): void {
  tsw$writeOpen(w, "{");
  for (let i = 0; i < keys.length; i++) {
    tsw$writeKey(w, tsw$inQuotes(String(tsw$at(keys, i))));
    tsw$writeJson<V>(w, tsw$at(values, i));
  }
  tsw$writeClose(w, "}");
}

function tsw$Record$writeJson<K, V>(w: tsw$JsonOut, m: tsw$ReadonlyMap<K, V>): void {
  tsw$writePairs(w, tsw$Record$keys(m), tsw$Record$values(m));
}

function tsw$Keyed$writeJson<K, V>(w: tsw$JsonOut, m: tsw$Keyed<K, V>): void {
  tsw$writePairs(w, m.order, tsw$Keyed$values(m));
}

function tsw$PlainDate$writeJson(w: tsw$JsonOut, x: tsw$PlainDate): void {
  tsw$writeString(w, tsw$PlainDate$toJSON(x));
}

function tsw$PlainTime$writeJson(w: tsw$JsonOut, x: tsw$PlainTime): void {
  tsw$writeString(w, tsw$PlainTime$toJSON(x));
}

function tsw$PlainDateTime$writeJson(w: tsw$JsonOut, x: tsw$PlainDateTime): void {
  tsw$writeString(w, tsw$PlainDateTime$toJSON(x));
}

function tsw$Instant$writeJson(w: tsw$JsonOut, x: tsw$Instant): void {
  tsw$writeString(w, tsw$Instant$toJSON(x));
}

function tsw$ZonedDateTime$writeJson(w: tsw$JsonOut, x: tsw$ZonedDateTime): void {
  tsw$writeString(w, tsw$ZonedDateTime$toJSON(x));
}

function tsw$Duration$writeJson(w: tsw$JsonOut, x: tsw$Duration): void {
  tsw$writeString(w, tsw$Duration$toJSON(x));
}
