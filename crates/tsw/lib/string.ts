function tsw$unit(s: string, at: i64): i64 {
  return at < 0 ? 0 : at > s.length ? s.length : at;
}

function tsw$from(s: string, at: i64): i64 {
  const b = tsw$place(s, at);
  return b < 0 ? 3 - b : b;
}

function tsw$String$at(s: string, at: i64): string | null {
  return s[at < 0 ? at + s.length : at];
}

function tsw$String$charAt(s: string, at: i64 = 0): string {
  return s[at] ?? "";
}

function tsw$String$charCodeAt(s: string, at: i64 = 0): i64 | null {
  const code = tsw$String$codePointAt(s, at);
  return code != null && code > 0xffff ? 0xd7c0 + idiv(code, 1024) : code;
}

function tsw$String$codePointAt(s: string, at: i64 = 0): i64 | null {
  if (at < 0 || at >= s.length) {
    return null;
  }
  const b = tsw$place(s, at);
  return b < 0 ? 0xdc00 + (tsw$code(s, -1 - b) % 1024) : tsw$code(s, b);
}

function tsw$String$indexOf$from(s: string, part: string, from: i64): i64 {
  const at = tsw$unit(s, from);
  if (part === "") {
    return at;
  }
  const b = tsw$find(s, part, tsw$from(s, at));
  return b < 0 ? -1 : tsw$units(s, b);
}

function tsw$String$includes$from(s: string, part: string, from: i64): boolean {
  return part === "" || tsw$find(s, part, tsw$from(s, tsw$unit(s, from))) >= 0;
}

function tsw$String$startsWith$from(s: string, part: string, from: i64): boolean {
  if (part === "") {
    return true;
  }
  const b = tsw$place(s, tsw$unit(s, from));
  return b >= 0 && tsw$holds(s, part, b);
}

function tsw$String$endsWith$from(s: string, part: string, end: i64): boolean {
  const from = tsw$unit(s, end) - part.length;
  return from >= 0 && tsw$String$startsWith$from(s, part, from);
}

function tsw$String$lastIndexOf(s: string, part: string, from?: i64): i64 {
  const at = tsw$unit(s, from ?? s.length);
  if (part === "") {
    return at;
  }
  const b = tsw$place(s, at);
  const last = tsw$bytes(s) - tsw$bytes(part);
  let i = b < 0 ? -1 - b : b;
  i = i < last ? i : last;
  while (i >= 0) {
    if (tsw$holds(s, part, i)) {
      return tsw$units(s, i);
    }
    i--;
  }
  return -1;
}

function tsw$String$split$limit(s: string, separator: string, limit: i64): string[] {
  if (limit < 0) {
    return s.split(separator);
  }
  return separator === "" ? s.slice(0, limit).split("") : s.split(separator).slice(0, limit);
}

function tsw$String$concat(s: string, ...parts: string[]): string {
  return s + parts.join("");
}

function tsw$String$replace$text(s: string, part: string, to: string): string {
  const b = tsw$find(s, part, 0);
  return b < 0 ? s : tsw$cut(s, 0, b) + to + tsw$cut(s, b + tsw$bytes(part), tsw$bytes(s));
}

function tsw$String$replace(s: string, part: string, make: (found: string) => string): string {
  return s.includes(part) ? tsw$String$replace$text(s, part, make(part)) : s;
}

function tsw$String$replaceAll$text(s: string, part: string, to: string): string {
  if (part === "") {
    return tsw$String$replaceAll(s, part, () => to);
  }
  return s.includes(part) ? s.split(part).join(to) : s;
}

function tsw$String$replaceAll(s: string, part: string, make: (found: string) => string): string {
  const out: string[] = [];
  if (part === "") {
    for (const c of s) {
      out.push(make(part), c);
      assert(c.length === 1 || make(part) === "");
    }
    out.push(make(part));
    return out.join("");
  }
  let at = 0;
  let b = tsw$find(s, part, 0);
  while (b >= 0) {
    out.push(tsw$cut(s, at, b), make(part));
    at = b + tsw$bytes(part);
    b = tsw$find(s, part, at);
  }
  return out.length === 0 ? s : out.join("") + tsw$cut(s, at, tsw$bytes(s));
}

function tsw$String$fromCodePoint$static(...codes: i64[]): string {
  return codes.map((code) => tsw$char(code)).join("");
}

function tsw$String$fromCharCode$static(...units: i64[]): string {
  const out: string[] = [];
  for (let i = 0; i < units.length; i++) {
    const unit = tsw$at(units, i);
    const next = units[i + 1] ?? 0;
    assert(unit >= 0 && unit <= 0xffff);
    if (unit >= 0xd800 && unit < 0xdc00 && next >= 0xdc00 && next < 0xe000) {
      out.push(tsw$char(0x10000 + (unit - 0xd800) * 1024 + next - 0xdc00));
      i++;
    } else {
      out.push(tsw$char(unit));
    }
  }
  return out.join("");
}

function tsw$Array$from$text(s: string): string[] {
  const out: string[] = [];
  for (const c of s) {
    out.push(c);
  }
  return out;
}
