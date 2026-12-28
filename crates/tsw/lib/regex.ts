type tsw$RegExp = {
  readonly source: string;
  readonly flags: string;
  readonly id: i64;
  readonly groups: i64;
  readonly names: readonly string[];
  readonly made: tsw$Made | null;
};
type tsw$Made = {
  readonly code: readonly i64[];
  readonly sets: readonly i64[];
  readonly room: i64[];
  readonly entry: i64;
  readonly first: i64;
  readonly anchored: boolean;
  readonly refers: boolean;
  readonly marks: i64;
  readonly slots: i64;
  readonly looks: i64;
  slow: boolean;
  steps: i64;
};
type tsw$Texts = readonly (string | null)[];
type tsw$Match<T> = {
  readonly index: i64;
  readonly input: string;
  readonly all: T;
  readonly groups?: tsw$Record<string, string>;
};

function tsw$spots(p: tsw$RegExp): i64[] {
  const out: i64[] = [];
  tsw$resize(out, p.groups * 2 + 2);
  return out;
}

function tsw$after(s: string, spots: readonly i64[]): i64 {
  const end = tsw$at(spots, 1);
  if (end > tsw$at(spots, 0) || end >= tsw$bytes(s)) {
    return end === tsw$at(spots, 0) ? end + 1 : end;
  }
  const code = tsw$code(s, end);
  return end + (code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4);
}

function tsw$next(p: tsw$RegExp, s: string, from: i64, spots: i64[]): boolean {
  return from <= tsw$bytes(s) && tsw$found(p, s, from, spots);
}

function tsw$between(s: string, from: i64, to: i64): i64 {
  return tsw$bytes(s) === s.length ? to - from : tsw$cut(s, from, to).length;
}

function tsw$foundText(s: string, spots: readonly i64[]): string {
  return tsw$cut(s, tsw$at(spots, 0), tsw$at(spots, 1));
}

function tsw$match(s: string, spots: readonly i64[], index: i64): tsw$Match<tsw$Texts> {
  const all: (string | null)[] = [];
  for (let i = 0; i < spots.length; i += 2) {
    const from = tsw$at(spots, i);
    all.push(from < 0 ? null : tsw$cut(s, from, tsw$at(spots, i + 1)));
  }
  return { index, input: s, all };
}

function tsw$named(p: tsw$RegExp, m: tsw$Match<tsw$Texts>): tsw$Match<tsw$Texts> {
  if (p.names.length === 0) {
    return m;
  }
  const groups: tsw$Map<string, string> = { table: tsw$table<string>(false), held: [] };
  for (let i = 0; i < p.names.length; i++) {
    const name = tsw$at(p.names, i);
    const text = tsw$at(m.all, i + 1);
    if (name !== "" && text !== null) {
      tsw$Map$set(groups, name, text);
    }
  }
  return {
    index: m.index,
    input: m.input,
    all: m.all,
    groups: { table: groups.table, held: groups.held },
  };
}

function tsw$RegExp$test$plain(p: tsw$RegExp, s: string): boolean {
  return tsw$found(p, s, 0, null);
}

function tsw$noMemory(p: tsw$RegExp, name: string): void {
  if (p.flags.includes("g")) {
    throw new Error(name + " takes a pattern without the flag g, and this one is " + tsw$RegExp$toString(p));
  }
}

function tsw$RegExp$test$given(p: tsw$RegExp, s: string): boolean {
  tsw$noMemory(p, "test");
  return tsw$RegExp$test$plain(p, s);
}

function tsw$RegExp$exec$given(p: tsw$RegExp, s: string): tsw$Match<tsw$Texts> | null {
  tsw$noMemory(p, "exec");
  return tsw$RegExp$exec$named(p, s);
}

function tsw$RegExp$exec$plain(p: tsw$RegExp, s: string): tsw$Match<tsw$Texts> | null {
  const spots = tsw$spots(p);
  if (!tsw$found(p, s, 0, spots)) {
    return null;
  }
  return tsw$match(s, spots, tsw$between(s, 0, tsw$at(spots, 0)));
}

function tsw$RegExp$exec$named(p: tsw$RegExp, s: string): tsw$Match<tsw$Texts> | null {
  const m = tsw$RegExp$exec$plain(p, s);
  return m === null ? null : tsw$named(p, m);
}

function tsw$RegExp$toString(p: tsw$RegExp): string {
  return "/" + p.source + "/" + p.flags;
}

function tsw$RegExp$global$of(p: tsw$RegExp): boolean {
  return p.flags.includes("g");
}

function tsw$RegExp$ignoreCase$of(p: tsw$RegExp): boolean {
  return p.flags.includes("i");
}

function tsw$RegExp$multiline$of(p: tsw$RegExp): boolean {
  return p.flags.includes("m");
}

function tsw$RegExp$dotAll$of(p: tsw$RegExp): boolean {
  return p.flags.includes("s");
}

function tsw$RegExp$unicode$of(p: tsw$RegExp): boolean {
  return p.flags.includes("u");
}

function tsw$RegExp$sticky$of(p: tsw$RegExp): boolean {
  return p.flags.includes("y");
}

function tsw$RegExp$match$one(s: string, p: tsw$RegExp): tsw$Match<tsw$Texts> | null {
  return tsw$RegExp$exec$plain(p, s);
}

function tsw$RegExp$match$named(s: string, p: tsw$RegExp): tsw$Match<tsw$Texts> | null {
  return tsw$RegExp$exec$named(p, s);
}

function tsw$RegExp$match$all(s: string, p: tsw$RegExp): string[] | null {
  const out: string[] = [];
  const spots = tsw$spots(p);
  let from = 0;
  while (tsw$next(p, s, from, spots)) {
    out.push(tsw$foundText(s, spots));
    from = tsw$after(s, spots);
  }
  return out.length === 0 ? null : out;
}

function tsw$matches(s: string, p: tsw$RegExp): tsw$Match<tsw$Texts>[] {
  if (!p.flags.includes("g")) {
    throw new Error("matchAll needs a pattern with the flag g, and this one is " + tsw$RegExp$toString(p));
  }
  const out: tsw$Match<tsw$Texts>[] = [];
  const spots = tsw$spots(p);
  let index = 0;
  let last = 0;
  let from = 0;
  while (tsw$next(p, s, from, spots)) {
    const at = tsw$at(spots, 0);
    index += tsw$between(s, last, at);
    last = at;
    out.push(tsw$match(s, spots, index));
    from = tsw$after(s, spots);
  }
  return out;
}

function tsw$RegExp$matchAll$plain(s: string, p: tsw$RegExp): tsw$Items<tsw$Match<tsw$Texts>> {
  return tsw$Array$values(tsw$matches(s, p));
}

function tsw$RegExp$matchAll$named(s: string, p: tsw$RegExp): tsw$Items<tsw$Match<tsw$Texts>> {
  return tsw$Array$values(tsw$matches(s, p).map((m) => tsw$named(p, m)));
}

function tsw$RegExp$search(s: string, p: tsw$RegExp): i64 {
  const spots = tsw$spots(p);
  return tsw$found(p, s, 0, spots) ? tsw$between(s, 0, tsw$at(spots, 0)) : -1;
}

function tsw$RegExp$replace$text(s: string, p: tsw$RegExp, to: string): string {
  const out: string[] = [];
  const spots = tsw$spots(p);
  const all = p.flags.includes("g");
  let last = 0;
  let from = 0;
  while (tsw$next(p, s, from, spots)) {
    out.push(tsw$cut(s, last, tsw$at(spots, 0)), to);
    last = tsw$at(spots, 1);
    if (!all) {
      break;
    }
    from = tsw$after(s, spots);
  }
  if (out.length === 0) {
    return s;
  }
  out.push(tsw$cut(s, last, tsw$bytes(s)));
  return out.join("");
}

function tsw$RegExp$replace$whole(s: string, p: tsw$RegExp, make: (found: string) => string): string {
  const out: string[] = [];
  const spots = tsw$spots(p);
  const all = p.flags.includes("g");
  let last = 0;
  let from = 0;
  while (tsw$next(p, s, from, spots)) {
    out.push(tsw$cut(s, last, tsw$at(spots, 0)));
    last = tsw$at(spots, 1);
    out.push(make(tsw$foundText(s, spots)));
    if (!all) {
      break;
    }
    from = tsw$after(s, spots);
  }
  if (out.length === 0) {
    return s;
  }
  out.push(tsw$cut(s, last, tsw$bytes(s)));
  return out.join("");
}

function tsw$RegExp$replace$match(
  s: string,
  p: tsw$RegExp,
  make: (m: tsw$Match<tsw$Texts>) => string,
): string {
  const out: string[] = [];
  const spots = tsw$spots(p);
  const all = p.flags.includes("g");
  let index = 0;
  let seen = 0;
  let last = 0;
  let from = 0;
  while (tsw$next(p, s, from, spots)) {
    const at = tsw$at(spots, 0);
    out.push(tsw$cut(s, last, at));
    index += tsw$between(s, seen, at);
    seen = at;
    last = tsw$at(spots, 1);
    out.push(make(tsw$match(s, spots, index)));
    if (!all) {
      break;
    }
    from = tsw$after(s, spots);
  }
  if (out.length === 0) {
    return s;
  }
  out.push(tsw$cut(s, last, tsw$bytes(s)));
  return out.join("");
}

function tsw$RegExp$replace$named(
  s: string,
  p: tsw$RegExp,
  make: (m: tsw$Match<tsw$Texts>) => string,
): string {
  return tsw$RegExp$replace$match(s, p, (m) => make(tsw$named(p, m)));
}

function tsw$RegExp$replaceAll$text(s: string, p: tsw$RegExp, to: string): string {
  tsw$global(p);
  return tsw$RegExp$replace$text(s, p, to);
}

function tsw$RegExp$replaceAll$whole(
  s: string,
  p: tsw$RegExp,
  make: (found: string) => string,
): string {
  tsw$global(p);
  return tsw$RegExp$replace$whole(s, p, make);
}

function tsw$global(p: tsw$RegExp): void {
  if (!p.flags.includes("g")) {
    throw new Error("replaceAll needs a pattern with the flag g, and this one is " + tsw$RegExp$toString(p));
  }
}

function tsw$RegExp$split(s: string, p: tsw$RegExp, limit: i64 = -1): string[] {
  if (p.flags.includes("y")) {
    throw new Error("split takes a pattern without the flag y, and this one is " + tsw$RegExp$toString(p));
  }
  const out: string[] = [];
  const spots = tsw$spots(p);
  const size = tsw$bytes(s);
  if (limit === 0 || (size === 0 && tsw$found(p, s, 0, null))) {
    return out;
  }
  let last = 0;
  let from = 0;
  while (from < size && tsw$found(p, s, from, spots)) {
    const at = tsw$at(spots, 0);
    const end = tsw$at(spots, 1);
    if (at >= size) {
      break;
    }
    if (end === last) {
      from = tsw$after(s, spots);
      continue;
    }
    out.push(tsw$cut(s, last, at));
    for (let i = 2; i < spots.length && out.length !== limit; i += 2) {
      const start = tsw$at(spots, i);
      if (start < 0) {
        throw new Error("split puts what each group found in the list, and a group of this pattern found nothing");
      }
      out.push(tsw$cut(s, start, tsw$at(spots, i + 1)));
    }
    if (out.length === limit) {
      return out;
    }
    last = end;
    from = end;
  }
  out.push(tsw$cut(s, last, size));
  return out;
}
