type tsw$Part =
  | "empty"
  | "set"
  | "seq"
  | "alt"
  | "repeat"
  | "group"
  | "back"
  | "start"
  | "end"
  | "lineStart"
  | "lineEnd"
  | "word"
  | "notWord"
  | "ahead"
  | "notAhead"
  | "behind"
  | "notBehind";

type tsw$Node = {
  readonly part: tsw$Part;
  readonly parts: readonly tsw$Node[];
  readonly set: readonly i64[];
  readonly min: i64;
  readonly max: i64;
  readonly greedy: boolean;
  readonly from: i64;
  readonly to: i64;
};

type tsw$PatternText = {
  readonly text: string;
  readonly size: i64;
  readonly names: string[];
  readonly open: i64[];
  readonly anyCase: boolean;
  readonly lines: boolean;
  readonly all: boolean;
  readonly unicode: boolean;
  readonly ups: i64[];
  readonly downs: i64[];
  at: i64;
  groups: i64;
  terms: i64;
  edges: i64;
};

type tsw$Ways = { readonly still: i64; readonly moved: i64 };

type tsw$Program = {
  readonly code: i64[];
  readonly sets: i64[];
  readonly words: readonly i64[];
  looks: i64;
  marks: i64;
  deep: i64;
  refers: boolean;
};

function tsw$refusedAt(r: tsw$PatternText, at: i64, why: string): never {
  const place = at < 1 ? 1 : tsw$cut(r.text, 0, at).length + 1;
  throw new Error("character " + String(place) + ": " + why);
}

function tsw$peek(r: tsw$PatternText): i64 {
  return r.at < r.size ? tsw$code(r.text, r.at) : -1;
}

function tsw$width(code: i64): i64 {
  return code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4;
}

function tsw$ahead(r: tsw$PatternText, text: string): boolean {
  const end = r.at + tsw$bytes(text);
  return end <= r.size && tsw$cut(r.text, r.at, end) === text;
}

function tsw$taken(r: tsw$PatternText, text: string): boolean {
  const found = tsw$ahead(r, text);
  if (found) {
    r.at += tsw$bytes(text);
  }
  return found;
}

function tsw$isDigit(code: i64): boolean {
  return code >= 48 && code <= 57;
}

function tsw$isLetter(code: i64): boolean {
  return (code >= 65 && code <= 90) || (code >= 97 && code <= 122);
}

function tsw$quoted(r: tsw$PatternText, from: i64): string {
  return "'" + tsw$cut(r.text, from, r.at) + "'";
}

function tsw$inOrder(ranges: i64[]): void {
  let sorted: i64 = 1;
  while (sorted < ranges.length && tsw$at(ranges, sorted - 1) <= tsw$at(ranges, sorted)) {
    sorted++;
  }
  if (sorted >= ranges.length) {
    return;
  }
  const spare = ranges.slice();
  for (let run: i64 = 1; run < ranges.length; run *= 2) {
    for (let from: i64 = 0; from < ranges.length; from += 2 * run) {
      const middle = Math.min(from + run, ranges.length);
      const end = Math.min(middle + run, ranges.length);
      let a = from;
      let b = middle;
      for (let to: i64 = from; to < end; to++) {
        if (a < middle && (b === end || tsw$at(ranges, a) <= tsw$at(ranges, b))) {
          tsw$put(spare, to, tsw$at(ranges, a));
          a++;
        } else {
          tsw$put(spare, to, tsw$at(ranges, b));
          b++;
        }
      }
    }
    for (let i: i64 = 0; i < ranges.length; i++) {
      tsw$put(ranges, i, tsw$at(spare, i));
    }
  }
}

function tsw$joined(ranges: i64[]): i64[] {
  tsw$inOrder(ranges);
  const out: i64[] = [];
  for (let i: i64 = 0; i < ranges.length; i++) {
    const range = tsw$at(ranges, i);
    const lo = range >> 21;
    const end = (range & 0x1fffff) + 1;
    const last = out.length - 1;
    if (last > 0 && lo <= tsw$at(out, last)) {
      if (end > tsw$at(out, last)) {
        out[last] = end;
      }
    } else {
      out.push(lo, end);
    }
  }
  return out;
}

function tsw$range(lo: i64, hi: i64): i64 {
  return (lo << 21) | hi;
}

function tsw$addSet(ranges: i64[], set: readonly i64[]): void {
  for (let i: i64 = 0; i < set.length; i += 2) {
    ranges.push(tsw$range(tsw$at(set, i), tsw$at(set, i + 1) - 1));
  }
}

function tsw$others(set: readonly i64[]): i64[] {
  const out: i64[] = [];
  let from: i64 = 0;
  if (set.length > 0 && tsw$at(set, 0) === 0) {
    from = 1;
  } else {
    out.push(0);
  }
  for (let i: i64 = from; i < set.length; i++) {
    out.push(tsw$at(set, i));
  }
  if (tsw$at(out, out.length - 1) === 0x110000) {
    out.pop();
  } else {
    out.push(0x110000);
  }
  return out;
}

function tsw$holdsCode(set: readonly i64[], from: i64, count: i64, code: i64): boolean {
  let low: i64 = 0;
  let high = count;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (tsw$at(set, from + middle) <= code) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return (low & 1) === 1;
}

function tsw$digits(): i64[] {
  return [48, 58];
}

function tsw$wordly(folded: boolean): i64[] {
  const out = [48, 58, 65, 91, 95, 96, 97, 123];
  if (folded) {
    out.push(0x17f, 0x180, 0x212a, 0x212b);
  }
  return out;
}

function tsw$lineEnds(): i64[] {
  return [0xa, 0xb, 0xd, 0xe, 0x2028, 0x202a];
}

function tsw$spaces(): i64[] {
  return [
    0x9, 0xe, 0x20, 0x21, 0xa0, 0xa1, 0x1680, 0x1681, 0x2000, 0x200b, 0x2028, 0x202a, 0x202f, 0x2030,
    0x205f, 0x2060, 0x3000, 0x3001, 0xfeff, 0xff00,
  ];
}

function tsw$tableNext(at: i64[]): i64 {
  const from = tsw$at(at, 0);
  const code = tsw$code(tsw$characters(), from);
  tsw$put(at, 0, from + tsw$width(code));
  return code < 0xd800 ? code : code - 0x800;
}

function tsw$tableSet(at: i64[]): i64[] {
  let base: i64[] = [];
  for (let left: i64 = tsw$tableNext(at); left > 0; left--) {
    base = tsw$apart(base, tsw$tableRecord(tsw$tableNext(at)));
  }
  const edges: i64[] = [];
  let edge: i64 = 0;
  for (let left: i64 = tsw$tableNext(at); left > 0; left--) {
    edge += tsw$tableNext(at);
    edges.push(edge);
  }
  return tsw$apart(base, edges);
}

function tsw$tableRecord(index: i64): i64[] {
  const at = [0];
  for (let i: i64 = 0; i < index; i++) {
    const size = tsw$tableNext(at);
    tsw$put(at, 0, tsw$at(at, 0) + size);
  }
  tsw$tableNext(at);
  tsw$put(at, 0, tsw$find(tsw$characters(), "\n", tsw$at(at, 0)) + 1);
  return tsw$tableSet(at);
}

function tsw$property(kinds: string, name: string): i64[] | null {
  const table = tsw$characters();
  const wanted = "|" + name + "|";
  const at = [0];
  while (tsw$at(at, 0) < tsw$bytes(table)) {
    const size = tsw$tableNext(at);
    const from = tsw$at(at, 0);
    const end = tsw$find(table, "\n", from);
    const kind = tsw$cut(table, from, from + 1);
    if (kinds.includes(kind) && tsw$cut(table, from + 1, end).includes(wanted)) {
      tsw$put(at, 0, end + 1);
      const plain = tsw$tableSet(at);
      const set = kinds !== "sx" ? plain : tsw$apart(plain, tsw$tableSet(at));
      if (set.length % 2 === 1) {
        set.push(0x110000);
      }
      return set;
    }
    tsw$put(at, 0, from + size);
  }
  return null;
}

function tsw$apart(a: readonly i64[], b: readonly i64[]): i64[] {
  const out: i64[] = [];
  let i: i64 = 0;
  let j: i64 = 0;
  while (i < a.length || j < b.length) {
    const x = i < a.length ? tsw$at(a, i) : 0x110001;
    const y = j < b.length ? tsw$at(b, j) : 0x110001;
    if (x !== y) {
      out.push(x < y ? x : y);
    }
    if (x <= y) {
      i++;
    }
    if (y <= x) {
      j++;
    }
  }
  return out;
}

function tsw$asciiCase(set: readonly i64[], unicode: boolean): i64[] {
  const ranges: i64[] = [];
  tsw$addSet(ranges, set);
  for (let c: i64 = 65; c <= 90; c++) {
    if (tsw$holdsCode(set, 0, set.length, c)) {
      ranges.push(tsw$range(c + 32, c + 32));
    }
    if (tsw$holdsCode(set, 0, set.length, c + 32)) {
      ranges.push(tsw$range(c, c));
    }
  }
  const out = tsw$joined(ranges);
  if (!unicode) {
    return out;
  }
  if (tsw$holdsCode(out, 0, out.length, 115)) {
    out.push(0x17f, 0x180);
  }
  if (tsw$holdsCode(out, 0, out.length, 107)) {
    out.push(0x212a, 0x212b);
  }
  return out;
}

function tsw$cased(r: tsw$PatternText, set: i64[]): i64[] {
  if (!r.anyCase || set.length === 0 || (set.length === 2 && tsw$at(set, 1) === 0x110000 && tsw$at(set, 0) === 0)) {
    return set;
  }
  if (tsw$at(set, set.length - 1) <= 0x80) {
    return tsw$asciiCase(set, r.unicode);
  }
  if (r.ups.length === 0) {
    tsw$readCases(r);
  }
  const wanted: i64[] = [];
  tsw$moveCase(r, r.ups, set, set, wanted);
  const more = wanted.slice();
  tsw$moveCase(r, r.downs, set, set, more);
  tsw$moveCase(r, r.downs, tsw$joined(wanted), set, more);
  if (more.length === 0) {
    return set;
  }
  tsw$addSet(more, set);
  return tsw$joined(more);
}

function tsw$moveCase(
  r: tsw$PatternText,
  cases: readonly i64[],
  from: readonly i64[],
  set: readonly i64[],
  more: i64[],
): void {
  for (let i: i64 = 0; i < from.length; i += 2) {
    const start = tsw$rowAt(cases, tsw$at(from, i) << 21);
    const end = tsw$rowAt(cases, tsw$at(from, i + 1) << 21);
    tsw$counted(r, end - start);
    for (let at = start; at < end; at++) {
      const to = tsw$at(cases, at) & 0x1fffff;
      if (!tsw$holdsCode(set, 0, set.length, to)) {
        more.push(tsw$range(to, to));
      }
    }
  }
}

function tsw$rowAt(list: readonly i64[], value: i64): i64 {
  let low: i64 = 0;
  let high = list.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (tsw$at(list, middle) < value) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return low;
}

function tsw$readCases(r: tsw$PatternText): void {
  const at = [0];
  const size = tsw$tableNext(at);
  if (r.unicode) {
    tsw$put(at, 0, tsw$at(at, 0) + size);
    tsw$tableNext(at);
  }
  let from: i64 = 0;
  for (let left: i64 = tsw$tableNext(at); left > 0; left--) {
    from += tsw$tableNext(at);
    const count = tsw$tableNext(at);
    const step = tsw$tableNext(at);
    const move = tsw$tableNext(at);
    const by = (move & 1) === 0 ? move >> 1 : -(move >> 1) - 1;
    for (let i: i64 = 0; i < count; i++) {
      const code = from + i * step;
      r.ups.push(tsw$range(code, code + by));
      r.downs.push(tsw$range(code + by, code));
    }
  }
  tsw$inOrder(r.downs);
}

function tsw$node(part: tsw$Part, parts: readonly tsw$Node[]): tsw$Node {
  return { part, parts, set: [], min: 0, max: 0, greedy: true, from: 0, to: 0 };
}

function tsw$tooLarge(): never {
  throw new Error("the pattern is too large: it has at most 4000 parts once its repeats are written out, and at most 200000 ranges of characters");
}

function tsw$counted(r: tsw$PatternText, edges: i64): void {
  r.edges += edges;
  if (r.edges > 400000) {
    tsw$tooLarge();
  }
}

function tsw$setNode(r: tsw$PatternText, set: i64[]): tsw$Node {
  tsw$counted(r, set.length);
  return { ...tsw$node("set", []), set };
}

function tsw$either(r: tsw$PatternText): tsw$Node {
  const parts = [tsw$alternative(r)];
  while (tsw$taken(r, "|")) {
    parts.push(tsw$alternative(r));
  }
  if (parts.length === 1) {
    return tsw$at(parts, 0);
  }
  if (!parts.every((p) => p.part === "set")) {
    return tsw$node("alt", parts);
  }
  const ranges: i64[] = [];
  for (let i: i64 = 0; i < parts.length; i++) {
    tsw$addSet(ranges, tsw$at(parts, i).set);
  }
  return { ...tsw$node("set", []), set: tsw$joined(ranges) };
}

function tsw$alternative(r: tsw$PatternText): tsw$Node {
  const parts: tsw$Node[] = [];
  while (r.at < r.size && !tsw$ahead(r, "|") && !tsw$ahead(r, ")")) {
    const node = tsw$term(r);
    if (node.part === "seq") {
      parts.push(...node.parts);
    } else if (node.part !== "empty") {
      parts.push(node);
    }
  }
  return parts.length === 1 ? tsw$at(parts, 0) : tsw$node(parts.length === 0 ? "empty" : "seq", parts);
}

function tsw$term(r: tsw$PatternText): tsw$Node {
  const from = r.at;
  const groups = r.groups;
  const code = tsw$peek(r);
  r.at += tsw$width(code);
  r.terms++;
  if (r.terms > 4000) {
    tsw$tooLarge();
  }
  switch (code) {
    case 94:
      return tsw$node(r.lines ? "lineStart" : "start", []);
    case 36:
      return tsw$node(r.lines ? "lineEnd" : "end", []);
    case 40:
      return tsw$group(r, from);
    case 42:
    case 43:
    case 63:
      return tsw$refusedAt(r, from, "there is nothing before " + tsw$quoted(r, from) + " that can repeat");
    case 46:
      return tsw$repeated(r, tsw$setNode(r, r.all ? [0, 0x110000] : tsw$others(tsw$lineEnds())), groups);
    case 91:
      return tsw$repeated(r, tsw$setNode(r, tsw$classRead(r, from)), groups);
    case 92:
      return tsw$escape(r, from, groups);
    case 123:
      tsw$brace(r, from);
      break;
    case 93:
    case 125:
      if (r.unicode) {
        tsw$alone(r, from);
      }
      break;
  }
  return tsw$letter(r, code, from, groups);
}

function tsw$alone(r: tsw$PatternText, from: i64): never {
  const letter = tsw$cut(r.text, from, from + 1);
  return tsw$refusedAt(r, from, "'" + letter + "' stands alone here: write '\\" + letter + "' for the character");
}

function tsw$brace(r: tsw$PatternText, from: i64): void {
  r.at = from;
  if (tsw$counts(r) !== null) {
    tsw$refusedAt(r, from, "there is nothing before " + tsw$quoted(r, from) + " that can repeat");
  }
  if (tsw$ahead(r, "{,")) {
    r.at += 2;
    const digits = r.at;
    while (tsw$isDigit(tsw$peek(r))) {
      r.at++;
    }
    const most = tsw$cut(r.text, digits, r.at);
    if (most !== "" && tsw$ahead(r, "}")) {
      tsw$refusedAt(r, from, "'{," + most + "}' is no repeat: write '{0," + most + "}'");
    }
  }
  if (r.unicode) {
    tsw$alone(r, from);
  }
  r.at = from + 1;
}

function tsw$letter(r: tsw$PatternText, code: i64, from: i64, groups: i64): tsw$Node {
  if (code > 0xffff && !r.unicode && "*+?{".includes(tsw$cut(r.text, r.at, r.at + (r.at < r.size && tsw$peek(r) < 0x80 ? 1 : 0))) && tsw$repeats(r)) {
    tsw$refusedAt(r, from, "a repeat of " + tsw$quoted(r, from) + " needs the flag 'u'");
  }
  return tsw$repeated(r, tsw$setNode(r, tsw$cased(r, [code, code + 1])), groups);
}

function tsw$repeats(r: tsw$PatternText): boolean {
  const from = r.at;
  const found = tsw$ahead(r, "{") ? tsw$counts(r) !== null : [42, 43, 63].includes(tsw$peek(r));
  r.at = from;
  return found;
}

function tsw$digitsRead(r: tsw$PatternText): i64 {
  let out: i64 = 0;
  while (tsw$isDigit(tsw$peek(r))) {
    out = Math.min(out * 10 + tsw$peek(r) - 48, 0xffffffff);
    r.at++;
  }
  return out;
}

function tsw$counts(r: tsw$PatternText): i64[] | null {
  const from = r.at;
  r.at++;
  if (tsw$isDigit(tsw$peek(r))) {
    const min = tsw$digitsRead(r);
    let max = min;
    if (tsw$taken(r, ",")) {
      max = tsw$isDigit(tsw$peek(r)) ? tsw$digitsRead(r) : -1;
    }
    if (tsw$taken(r, "}")) {
      return [min, max];
    }
  }
  r.at = from;
  return null;
}

function tsw$repeated(r: tsw$PatternText, node: tsw$Node, groups: i64): tsw$Node {
  const from = r.at;
  let min: i64 = 0;
  let max: i64 = -1;
  if (tsw$taken(r, "+")) {
    min = 1;
  } else if (tsw$taken(r, "?")) {
    max = 1;
  } else if (tsw$ahead(r, "{")) {
    const counts = tsw$counts(r);
    if (counts === null) {
      return node;
    }
    min = tsw$at(counts, 0);
    max = tsw$at(counts, 1);
    if (max >= 0 && max < min) {
      tsw$refusedAt(r, from, "the counts of " + tsw$quoted(r, from) + " are the wrong way round");
    }
  } else if (!tsw$taken(r, "*")) {
    return node;
  }
  const greedy = !tsw$taken(r, "?");
  if (max === 0) {
    return tsw$node("empty", []);
  }
  return { part: "repeat", parts: [node], set: [], min, max, greedy, from: groups + 1, to: r.groups + 1 };
}

function tsw$group(r: tsw$PatternText, from: i64): tsw$Node {
  const groups = r.groups;
  if (!tsw$taken(r, "?")) {
    return tsw$captured(r, from);
  }
  if (tsw$taken(r, ":")) {
    return tsw$repeated(r, tsw$closed(r, from), groups);
  }
  if (tsw$taken(r, "=")) {
    return tsw$looked(r, tsw$node("ahead", [tsw$closed(r, from)]), groups);
  }
  if (tsw$taken(r, "!")) {
    return tsw$looked(r, tsw$node("notAhead", [tsw$closed(r, from)]), groups);
  }
  if (tsw$taken(r, "<=")) {
    return tsw$node("behind", [tsw$closed(r, from)]);
  }
  if (tsw$taken(r, "<!")) {
    return tsw$node("notBehind", [tsw$closed(r, from)]);
  }
  if (tsw$taken(r, "<")) {
    tsw$name(r);
    return tsw$captured(r, from);
  }
  if ("ims-".includes(tsw$cut(r.text, r.at, Math.min(r.at + 1, r.size)))) {
    tsw$refusedAt(r, from, "flags for a part of the pattern are not in the language: write both letters, as in '[aA]'");
  }
  return tsw$refusedAt(r, from, "after '(?' comes ':', '=', '!', '<=', '<!' or a name in '<' and '>'");
}

function tsw$looked(r: tsw$PatternText, node: tsw$Node, groups: i64): tsw$Node {
  return r.unicode ? node : tsw$repeated(r, node, groups);
}

function tsw$closed(r: tsw$PatternText, from: i64): tsw$Node {
  const node = tsw$either(r);
  if (!tsw$taken(r, ")")) {
    tsw$refusedAt(r, from, "no ')' closes this '('");
  }
  return node;
}

function tsw$captured(r: tsw$PatternText, from: i64): tsw$Node {
  const groups = r.groups;
  r.groups++;
  const index = r.groups;
  r.open.push(index);
  const node = { ...tsw$node("group", [tsw$closed(r, from)]), min: index };
  r.open.pop();
  return tsw$repeated(r, node, groups);
}

function tsw$name(r: tsw$PatternText): string {
  const from = r.at;
  let out = "";
  while (!tsw$taken(r, ">")) {
    const at = r.at;
    let code = tsw$peek(r);
    if (code < 0) {
      tsw$refusedAt(r, from, "no '>' closes this name");
    }
    r.at += tsw$width(code);
    if (code === 92) {
      code = tsw$taken(r, "u") ? tsw$unicode(r, at, true) : -1;
    }
    if (!tsw$inName(code, out === "")) {
      tsw$refusedAt(r, at, "a name is made of letters, digits, '_' and '$', and starts with no digit");
    }
    out += tsw$char(code);
  }
  if (out === "") {
    tsw$refusedAt(r, from, "this name is empty");
  }
  return out;
}

function tsw$inName(code: i64, first: boolean): boolean {
  if (code < 0x80) {
    return tsw$isLetter(code) || code === 36 || code === 95 || (!first && tsw$isDigit(code));
  }
  if (!first && (code === 0x200c || code === 0x200d)) {
    return true;
  }
  const set = tsw$property("b", first ? "ID_Start" : "ID_Continue");
  return set !== null && tsw$holdsCode(set, 0, set.length, code);
}

function tsw$hex(r: tsw$PatternText, count: i64): i64 {
  let out: i64 = 0;
  for (let i: i64 = 0; i < count; i++) {
    const code = tsw$peek(r);
    const digit = tsw$isDigit(code)
      ? code - 48
      : code >= 65 && code <= 70
        ? code - 55
        : code >= 97 && code <= 102
          ? code - 87
          : -1;
    if (digit < 0) {
      return -1;
    }
    out = out * 16 + digit;
    r.at++;
  }
  return out;
}

function tsw$unicode(r: tsw$PatternText, from: i64, long: boolean): i64 {
  if (long && tsw$taken(r, "{")) {
    let out: i64 = 0;
    const digits = r.at;
    while (!tsw$taken(r, "}")) {
      const next = tsw$hex(r, 1);
      if (next < 0) {
        tsw$refusedAt(r, from, "a character by its number is written as in '\\u{1f600}'");
      }
      out = Math.min(out * 16 + next, 0x110000);
    }
    if (out > 0x10ffff || r.at === digits + 1) {
      tsw$refusedAt(r, from, tsw$quoted(r, from) + " is not the number of a character");
    }
    return tsw$wholeCode(r, out, from);
  }
  const high = tsw$hex(r, 4);
  if (high < 0) {
    tsw$refusedAt(r, from, "a character by its number has four digits, as in '\\u00e9'");
  }
  const back = r.at;
  if (high >= 0xd800 && high < 0xdc00 && tsw$taken(r, "\\u")) {
    const low = tsw$hex(r, 4);
    if (low >= 0xdc00 && low < 0xe000) {
      return 0x10000 + ((high - 0xd800) << 10) + low - 0xdc00;
    }
    r.at = back;
  }
  return tsw$wholeCode(r, high, from);
}

function tsw$wholeCode(r: tsw$PatternText, code: i64, from: i64): i64 {
  if (code >= 0xd800 && code < 0xe000) {
    tsw$refusedAt(r, from, tsw$quoted(r, from) + " is half of a character, and a text never holds a half");
  }
  return code;
}

function tsw$escape(r: tsw$PatternText, from: i64, groups: i64): tsw$Node {
  const code = tsw$peek(r);
  if (code >= 49 && code <= 57) {
    const index = tsw$digitsRead(r);
    if (index > r.names.length) {
      tsw$refusedAt(r, from, tsw$quoted(r, from) + " names no group of the pattern");
    }
    return tsw$repeated(r, tsw$back(r, index, from), groups);
  }
  if (code === 98 || code === 66) {
    r.at++;
    return tsw$node(code === 98 ? "word" : "notWord", []);
  }
  if (code === 107 && r.names.some((n) => n !== "")) {
    r.at++;
    if (!tsw$taken(r, "<")) {
      tsw$refusedAt(r, from, "after '\\k' comes a group's name in '<' and '>'");
    }
    const index = r.names.indexOf(tsw$name(r)) + 1;
    if (index === 0) {
      tsw$refusedAt(r, from, "the pattern has no group with this name");
    }
    return tsw$repeated(r, tsw$back(r, index, from), groups);
  }
  const set = tsw$classEscape(r, from);
  if (set !== null) {
    const whole = (code | 32) === 112 ? tsw$cased(r, set) : set;
    return tsw$repeated(r, tsw$setNode(r, whole), groups);
  }
  return tsw$letter(r, tsw$character(r, from, false), from, groups);
}

function tsw$back(r: tsw$PatternText, index: i64, from: i64): tsw$Node {
  if (r.anyCase) {
    tsw$refusedAt(r, from, "a back-reference does not go with the flag 'i'");
  }
  return r.open.includes(index) ? tsw$node("empty", []) : { ...tsw$node("back", []), min: index };
}

function tsw$classEscape(r: tsw$PatternText, from: i64): i64[] | null {
  const code = tsw$peek(r);
  const small = code | 32;
  if (small === 112 && r.unicode) {
    r.at++;
    const set = tsw$propertyNamed(r, from);
    return code === 112 ? set : tsw$others(set);
  }
  const set =
    small === 100
      ? tsw$digits()
      : small === 115
        ? tsw$spaces()
        : small === 119
          ? tsw$wordly(r.unicode && r.anyCase)
          : null;
  if (set === null || !tsw$isLetter(code)) {
    return null;
  }
  r.at++;
  return code === small ? set : tsw$others(set);
}

function tsw$propertyNamed(r: tsw$PatternText, from: i64): i64[] {
  const names = ["", ""];
  let which: i64 = 0;
  if (!tsw$taken(r, "{")) {
    tsw$refusedAt(r, from, "after " + tsw$quoted(r, from) + " comes a name in '{' and '}', as in '\\p{L}'");
  }
  while (!tsw$taken(r, "}")) {
    const at = r.at;
    const code = tsw$peek(r);
    if (code === 61 && which === 0) {
      which = 1;
    } else if (!tsw$isLetter(code) && !tsw$isDigit(code) && code !== 95) {
      tsw$refusedAt(r, from, "no '}' closes the name of this property");
    }
    r.at++;
    if (code !== 61) {
      names[which] = tsw$at(names, which) + tsw$cut(r.text, at, r.at);
    }
  }
  const key = tsw$at(names, 0);
  const value = tsw$at(names, 1);
  const kinds =
    which === 0
      ? "gb"
      : key === "General_Category" || key === "gc"
        ? "g"
        : key === "Script" || key === "sc"
          ? "s"
          : key === "Script_Extensions" || key === "scx"
            ? "sx"
            : "";
  const set = kinds === "" ? null : tsw$property(kinds, which === 0 ? key : value);
  if (set === null) {
    return tsw$refusedAt(
      r,
      from,
      tsw$quoted(r, from) + " is no property of characters: '\\p{L}' is a letter, '\\p{N}' a number and '\\p{Script=Hangul}' a letter of one script",
    );
  }
  tsw$counted(r, set.length + 100);
  return set;
}

function tsw$character(r: tsw$PatternText, from: i64, inClass: boolean): i64 {
  const code = tsw$peek(r);
  if (code < 0) {
    return tsw$refusedAt(r, from, "nothing comes after this '\\'");
  }
  r.at += tsw$width(code);
  switch (code) {
    case 48:
      if (tsw$isDigit(tsw$peek(r))) {
        tsw$refusedAt(r, from, "a character by its number is written as in '\\x09'");
      }
      return 0;
    case 116:
      return 9;
    case 110:
      return 10;
    case 118:
      return 11;
    case 102:
      return 12;
    case 114:
      return 13;
    case 98:
      if (inClass) {
        return 8;
      }
      break;
    case 99: {
      const next = tsw$peek(r);
      const other = inClass && !r.unicode && (tsw$isDigit(next) || next === 95);
      if (!tsw$isLetter(next) && !other) {
        tsw$refusedAt(r, from, "after '\\c' comes a letter from 'A' to 'Z'");
      }
      r.at++;
      return next & 31;
    }
    case 120: {
      const found = tsw$hex(r, 2);
      if (found < 0) {
        tsw$refusedAt(r, from, "a character by its number has two digits, as in '\\x09'");
      }
      return found;
    }
    case 117:
      return tsw$unicode(r, from, r.unicode);
  }
  if (tsw$isDigit(code)) {
    tsw$refusedAt(r, from, tsw$quoted(r, from) + " names no group of the pattern");
  }
  if (tsw$isLetter(code)) {
    const meant =
      code === 65
        ? "the start of the text is '^'"
        : code === 90 || code === 122
          ? "the end of the text is '$'"
          : code === 104
            ? "a space or a tab is '[ \\t]'"
            : "write the letter alone when it is the letter that is meant";
    tsw$refusedAt(r, from, tsw$quoted(r, from) + " means nothing in a regular expression: " + meant);
  }
  const letter = tsw$char(code);
  if (r.unicode && !"^$\\.*+?()[]{}|/".includes(letter) && !(inClass && code === 45)) {
    tsw$refusedAt(r, from, "'" + letter + "' takes no '\\' in a pattern with the flag 'u'");
  }
  return code;
}

function tsw$classRead(r: tsw$PatternText, from: i64): i64[] {
  const not = tsw$taken(r, "^");
  const ranges: i64[] = [];
  while (!tsw$taken(r, "]")) {
    if (r.at >= r.size) {
      tsw$refusedAt(r, from, "no ']' closes this '['");
    }
    const at = r.at;
    const low = tsw$member(r, ranges);
    if (!tsw$ahead(r, "-") || tsw$ahead(r, "-]")) {
      if (low >= 0) {
        ranges.push(tsw$range(low, low));
      }
      continue;
    }
    r.at++;
    if (r.at >= r.size) {
      tsw$refusedAt(r, from, "no ']' closes this '['");
    }
    const high = tsw$member(r, ranges);
    if (low < 0 || high < 0) {
      if (r.unicode) {
        tsw$refusedAt(r, at, "a range goes from one character to another: put the '-' last when it is the character that is meant");
      }
      const alone = [45, low, high].filter((c) => c >= 0);
      ranges.push(...alone.map((c) => tsw$range(c, c)));
      continue;
    }
    if (!r.unicode && (low > 0xffff || high > 0xffff)) {
      tsw$refusedAt(r, at, "the range " + tsw$quoted(r, at) + " needs the flag 'u'");
    }
    if (high < low) {
      tsw$refusedAt(r, at, "the range " + tsw$quoted(r, at) + " is the wrong way round");
    }
    ranges.push(tsw$range(low, high));
  }
  const set = tsw$cased(r, tsw$joined(ranges));
  return not ? tsw$others(set) : set;
}

function tsw$member(r: tsw$PatternText, ranges: i64[]): i64 {
  const from = r.at;
  const code = tsw$peek(r);
  r.at += tsw$width(code);
  if (code !== 92) {
    return code;
  }
  const set = tsw$classEscape(r, from);
  if (set === null) {
    return tsw$character(r, from, true);
  }
  tsw$addSet(ranges, set);
  return -1;
}

function tsw$op(p: tsw$Program, kind: i64, next: i64, a: i64, b: i64): i64 {
  const at = p.code.length;
  if (at >= 20000) {
    tsw$tooLarge();
  }
  let mark: i64 = -1;
  if (kind <= 8) {
    mark = p.marks * 2 + (p.deep > 0 ? 1 : 0);
    p.marks++;
  }
  p.code.push(kind, next, a, b, mark);
  return at;
}

function tsw$both(at: i64): tsw$Ways {
  return { still: at, moved: at };
}

function tsw$each(p: tsw$Program, next: tsw$Ways, kind: i64, a: i64, b: i64): tsw$Ways {
  const moved = tsw$op(p, kind, next.moved, a, b);
  return { still: next.still === next.moved ? moved : tsw$op(p, kind, next.still, a, b), moved };
}

function tsw$setKept(p: tsw$Program, set: readonly i64[]): i64 {
  const at = p.sets.length;
  p.sets.push(0, 0, 0, 0, set.length, ...set);
  for (let c: i64 = 0; c < 128; c++) {
    if (tsw$holdsCode(set, 0, set.length, c)) {
      const word = at + (c >> 5);
      p.sets[word] = tsw$at(p.sets, word) | (1 << (c & 31));
    }
  }
  return at;
}

function tsw$oneCode(set: readonly i64[]): i64 {
  return set.length === 2 && tsw$at(set, 1) === tsw$at(set, 0) + 1 ? tsw$at(set, 0) : -1;
}

function tsw$opsOf(p: tsw$Program, n: tsw$Node, ahead: boolean, next: tsw$Ways): tsw$Ways {
  switch (n.part) {
    case "empty":
      return next;
    case "set":
      return n.set.length === 0 ? tsw$both(0) : tsw$both(tsw$oneOp(p, n.set, ahead, next.moved));
    case "seq": {
      let out = next;
      for (let i: i64 = 0; i < n.parts.length; i++) {
        out = tsw$opsOf(p, tsw$at(n.parts, ahead ? n.parts.length - 1 - i : i), ahead, out);
      }
      return out;
    }
    case "alt": {
      let out = tsw$opsOf(p, tsw$at(n.parts, n.parts.length - 1), ahead, next);
      for (let i: i64 = n.parts.length - 2; i >= 0; i--) {
        out = tsw$ways(p, tsw$opsOf(p, tsw$at(n.parts, i), ahead, next), out);
      }
      return out;
    }
    case "repeat":
      return tsw$repeatOps(p, n, ahead, next);
    case "group": {
      const last = tsw$each(p, next, 9, n.min * 2 + (ahead ? 1 : 0), 0);
      const inner = tsw$opsOf(p, tsw$at(n.parts, 0), ahead, last);
      return tsw$each(p, inner, 9, n.min * 2 + (ahead ? 0 : 1), 0);
    }
    case "back":
      p.refers = true;
      return tsw$each(p, next, ahead ? 21 : 22, n.min * 2, 0);
    case "start":
      return tsw$each(p, next, 13, 0, 0);
    case "end":
      return tsw$each(p, next, 14, 0, 0);
    case "lineStart":
      return tsw$each(p, next, 15, 0, 0);
    case "lineEnd":
      return tsw$each(p, next, 16, 0, 0);
    case "word":
      return tsw$each(p, next, 17, tsw$setKept(p, p.words), 1);
    case "notWord":
      return tsw$each(p, next, 17, tsw$setKept(p, p.words), 0);
    case "ahead":
    case "notAhead":
    case "behind":
    case "notBehind": {
      const moved = tsw$lookOp(p, n, next.moved);
      return { still: next.still === next.moved ? moved : tsw$lookOp(p, n, next.still), moved };
    }
  }
}

function tsw$oneOp(p: tsw$Program, set: readonly i64[], ahead: boolean, next: i64): i64 {
  const code = tsw$oneCode(set);
  if (code >= 0) {
    return tsw$op(p, ahead ? 10 : 23, next, code, tsw$width(code));
  }
  return tsw$op(p, ahead ? 11 : 24, next, tsw$setKept(p, set), 0);
}

function tsw$ways(p: tsw$Program, first: tsw$Ways, second: tsw$Ways): tsw$Ways {
  const moved = tsw$op(p, 2, first.moved, second.moved, 0);
  const same = first.still === first.moved && second.still === second.moved;
  return { still: same ? moved : tsw$op(p, 2, first.still, second.still, 0), moved };
}

function tsw$lookOp(p: tsw$Program, n: tsw$Node, next: i64): i64 {
  const not = n.part === "notAhead" || n.part === "notBehind";
  const look = p.looks;
  p.looks++;
  p.deep++;
  const found = tsw$op(p, not ? 20 : 19, next, look, 0);
  const ahead = n.part === "ahead" || n.part === "notAhead";
  const inner = tsw$opsOf(p, tsw$at(n.parts, 0), ahead, tsw$both(found)).still;
  p.deep--;
  return tsw$op(p, not ? 8 : 7, inner, look, next);
}

function tsw$repeatOps(p: tsw$Program, n: tsw$Node, ahead: boolean, next: tsw$Ways): tsw$Ways {
  const body = tsw$at(n.parts, 0);
  const simple = body.part === "set" && body.set.length > 0 && ahead && (n.greedy || n.max < 0);
  if (simple && (n.min > 0 || next.still === next.moved)) {
    return tsw$both(tsw$runOps(p, n, body.set, next.moved));
  }
  let out = next;
  if (n.max < 0) {
    out = tsw$star(p, n, ahead, next);
  } else {
    for (let i: i64 = n.min; i < n.max; i++) {
      out = tsw$choice(p, n, tsw$round(p, n, ahead, { still: 0, moved: out.moved }), next);
    }
  }
  for (let i: i64 = 0; i < n.min; i++) {
    out = tsw$round(p, n, ahead, out);
  }
  return out;
}

function tsw$runOps(p: tsw$Program, n: tsw$Node, set: readonly i64[], next: i64): i64 {
  const at = tsw$setKept(p, set);
  let out = next;
  if (n.max !== n.min) {
    const kind = n.max < 0 ? (n.greedy ? 3 : 5) : 6;
    out = tsw$op(p, kind, next, at, n.max < 0 ? 0 : (n.max - n.min) * 2);
  }
  if (n.min === 0) {
    return out;
  }
  return n.min === 1 ? tsw$oneOp(p, set, true, out) : tsw$op(p, 12, out, at, n.min);
}

function tsw$round(p: tsw$Program, n: tsw$Node, ahead: boolean, next: tsw$Ways): tsw$Ways {
  const out = tsw$opsOf(p, tsw$at(n.parts, 0), ahead, next);
  return n.from === n.to ? out : tsw$each(p, out, 18, n.from * 2, n.to * 2);
}

function tsw$choice(p: tsw$Program, n: tsw$Node, body: tsw$Ways, skip: tsw$Ways): tsw$Ways {
  const again = tsw$both(body.still);
  return n.greedy ? tsw$ways(p, again, skip) : tsw$ways(p, skip, again);
}

function tsw$star(p: tsw$Program, n: tsw$Node, ahead: boolean, next: tsw$Ways): tsw$Ways {
  const head = tsw$op(p, 2, 0, 0, 0);
  const body = tsw$round(p, n, ahead, { still: 0, moved: head }).still;
  p.code[head + 1] = n.greedy ? body : next.moved;
  p.code[head + 2] = n.greedy ? next.moved : body;
  if (next.still === next.moved) {
    return tsw$both(head);
  }
  const still = n.greedy ? tsw$op(p, 2, body, next.still, 0) : tsw$op(p, 2, next.still, body, 0);
  return { still, moved: head };
}

function tsw$meets(a: readonly i64[], b: readonly i64[]): boolean {
  let i: i64 = 0;
  let j: i64 = 0;
  while (i < a.length && j < b.length) {
    if (tsw$at(a, i) < tsw$at(b, j + 1) && tsw$at(b, j) < tsw$at(a, i + 1)) {
      return true;
    }
    if (tsw$at(a, i + 1) < tsw$at(b, j + 1)) {
      i += 2;
    } else {
      j += 2;
    }
  }
  return false;
}

function tsw$firstOf(p: tsw$Program, from: i64): i64[] | null {
  const ranges: i64[] = [];
  const todo = [from];
  for (let i: i64 = 0; i < todo.length; i++) {
    const at = tsw$at(todo, i);
    const kind = tsw$at(p.code, at);
    const next = tsw$at(p.code, at + 1);
    const a = tsw$at(p.code, at + 2);
    if (i > 32 || kind === 1 || kind >= 19) {
      return null;
    }
    if (kind === 10) {
      ranges.push(tsw$range(a, a));
    } else if (kind === 11 || kind === 12 || (kind >= 3 && kind <= 6)) {
      const from = a + 5;
      for (let j: i64 = 0; j < tsw$at(p.sets, a + 4); j += 2) {
        ranges.push(tsw$range(tsw$at(p.sets, from + j), tsw$at(p.sets, from + j + 1) - 1));
      }
    }
    if (kind !== 0 && kind !== 10 && kind !== 11 && kind !== 12) {
      const more = kind === 7 || kind === 8 ? tsw$at(p.code, at + 3) : next;
      if (!todo.includes(more)) {
        todo.push(more);
      }
      if (kind === 2 && !todo.includes(a)) {
        todo.push(a);
      }
    }
  }
  return tsw$joined(ranges);
}

function tsw$keepRuns(p: tsw$Program): void {
  for (let op: i64 = 0; op < p.code.length; op += 5) {
    const kind = tsw$at(p.code, op);
    if (kind !== 3 && kind !== 6) {
      continue;
    }
    const first = tsw$firstOf(p, tsw$at(p.code, op + 1));
    const set = tsw$at(p.code, op + 2) + 5;
    if (first === null || tsw$meets(first, p.sets.slice(set, set + tsw$at(p.sets, set - 1)))) {
      continue;
    }
    if (kind === 3) {
      tsw$put(p.code, op, 4);
    } else {
      tsw$put(p.code, op + 3, tsw$at(p.code, op + 3) + 1);
    }
  }
}

function tsw$starts(p: tsw$Program, from: i64): boolean {
  const todo = [from];
  for (let i: i64 = 0; i < todo.length; i++) {
    const at = tsw$at(todo, i);
    const kind = tsw$at(p.code, at);
    if (kind === 0 || kind === 13) {
      continue;
    }
    if (i > 32 || !(kind === 2 || kind === 9 || kind === 18 || (kind >= 14 && kind <= 17))) {
      return false;
    }
    const next = tsw$at(p.code, at + 1);
    if (!todo.includes(next)) {
      todo.push(next);
    }
    if (kind === 2 && !todo.includes(tsw$at(p.code, at + 2))) {
      todo.push(tsw$at(p.code, at + 2));
    }
  }
  return true;
}

function tsw$canEnd(p: tsw$Program, from: i64): boolean {
  const todo = [from];
  for (let i: i64 = 0; i < todo.length; i++) {
    const at = tsw$at(todo, i);
    const kind = tsw$at(p.code, at);
    if (kind === 14 || kind === 16) {
      return true;
    }
    if (kind === 0 || kind === 10 || kind === 11 || kind === 12) {
      continue;
    }
    const next = tsw$at(p.code, kind === 7 || kind === 8 ? at + 3 : at + 1);
    if (!todo.includes(next)) {
      todo.push(next);
    }
    if (kind === 2 && !todo.includes(tsw$at(p.code, at + 2))) {
      todo.push(tsw$at(p.code, at + 2));
    }
  }
  return false;
}

function tsw$isFlag(flags: string, flag: string): boolean {
  if (flags.split(flag).length > 2) {
    throw new Error("the flag '" + flag + "' is there twice");
  }
  return flags.includes(flag);
}

function tsw$flagged(flags: string): string {
  for (const flag of flags) {
    if (!"gimsuy".includes(flag)) {
      throw new Error("'" + flag + "' is no flag here: the flags are 'g', 'i', 'm', 's', 'u' and 'y'");
    }
  }
  if (flags.includes("y") && !flags.includes("g")) {
    throw new Error("the flag 'y' goes together with 'g': 'gy'");
  }
  return [..."gimsuy"].filter((flag) => tsw$isFlag(flags, flag)).join("");
}

function tsw$scanned(r: tsw$PatternText): void {
  let inClass = false;
  let open: i64 = 0;
  while (r.at < r.size) {
    const from = r.at;
    const code = tsw$peek(r);
    r.at += tsw$width(code);
    if (code === 92 && r.at < r.size) {
      const next = tsw$peek(r);
      r.at += tsw$width(next);
      const named = next === 112 || next === 80 || next === 117;
      if (named && !r.unicode && tsw$ahead(r, "{")) {
        tsw$refusedAt(r, from, tsw$quoted(r, from) + " before '{' means a character only with the flag 'u'");
      }
    } else if (code === 91) {
      inClass = true;
    } else if (code === 93) {
      inClass = false;
    } else if (code === 41 && !inClass) {
      open--;
    } else if (code === 40 && !inClass) {
      open++;
      if (open > 100 || r.names.length > 2000) {
        tsw$refusedAt(r, from, "a pattern has at most 2000 groups, of which 100 inside one another");
      }
      const named = tsw$ahead(r, "?<") && !tsw$ahead(r, "?<=") && !tsw$ahead(r, "?<!");
      if (named) {
        r.at += 2;
        const name = tsw$name(r);
        if (r.names.includes(name)) {
          tsw$refusedAt(r, from, "two groups have the name '" + name + "'");
        }
        r.names.push(name);
      } else if (!tsw$ahead(r, "?")) {
        r.names.push("");
      }
    }
  }
  r.at = 0;
}

function tsw$source(text: string): string {
  const out: string[] = [];
  let after = false;
  let inClass = false;
  for (const c of text) {
    out.push(
      c === "/" && !after && !inClass
        ? "\\/"
        : c === "\n"
          ? after
            ? "n"
            : "\\n"
          : c === "\r"
            ? after
              ? "r"
              : "\\r"
            : c,
    );
    if (!after && (c === "[" || c === "]")) {
      inClass = c === "[";
    }
    after = c === "\\" && !after;
  }
  return text === "" ? "(?:)" : out.join("");
}

function tsw$compiled(text: string, given: string): tsw$RegExp {
  const flags = tsw$flagged(given);
  const unicode = flags.includes("u");
  const anyCase = flags.includes("i");
  const r: tsw$PatternText = {
    text,
    size: tsw$bytes(text),
    names: [],
    open: [],
    anyCase,
    lines: flags.includes("m"),
    all: flags.includes("s"),
    unicode,
    ups: [],
    downs: [],
    at: 0,
    groups: 0,
    terms: 0,
    edges: 0,
  };
  tsw$scanned(r);
  const tree = tsw$either(r);
  if (r.at < r.size) {
    tsw$refusedAt(r, r.at, "no '(' opens this ')'");
  }
  const p: tsw$Program = {
    code: [0, 0, 0, 0, -1, 1, 0, 0, 0, -1],
    sets: [],
    words: tsw$wordly(unicode && anyCase),
    looks: 0,
    marks: 0,
    deep: 0,
    refers: false,
  };
  const entry = tsw$opsOf(p, tree, true, tsw$both(5)).still;
  tsw$keepRuns(p);
  const first = tsw$canEnd(p, entry) ? null : tsw$firstOf(p, entry);
  const made: tsw$Made = {
    code: p.code,
    sets: p.sets,
    room: [],
    entry,
    first: first === null ? -1 : tsw$setKept(p, first),
    anchored: flags.includes("y") || tsw$starts(p, entry),
    refers: p.refers,
    marks: p.marks,
    slots: r.names.length * 2 + 2,
    looks: p.looks,
    slow: false,
    steps: 0,
  };
  const names = r.names.some((n) => n !== "") ? r.names : [];
  return { source: tsw$source(text), flags, id: -1, groups: r.names.length, names, made };
}

function tsw$parseRegExp(
  text: string,
  flags: string = "",
): { ok: true; pattern: tsw$RegExp } | { ok: false; error: string } {
  try {
    return { ok: true, pattern: tsw$compiled(text, flags) };
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : "" };
  }
}

function tsw$fits(m: tsw$Made, set: i64, s: string, at: i64): i64 {
  if (at >= tsw$bytes(s)) {
    return 0;
  }
  const byte = tsw$byte(s, at);
  if (byte < 0x80) {
    return (tsw$at(m.sets, set + (byte >> 5)) >> (byte & 31)) & 1;
  }
  const code = tsw$code(s, at);
  const found = tsw$holdsCode(m.sets, set + 5, tsw$at(m.sets, set + 4), code);
  return found ? tsw$width(code) : 0;
}

function tsw$run(sets: readonly i64[], set: i64, s: string, from: i64, held: i64): i64 {
  const size = tsw$bytes(s);
  let at: i64 = from;
  while (at < size) {
    const byte = tsw$byte(s, at);
    if (byte < 0x80) {
      if (((tsw$at(sets, set + (byte >> 5)) >> (byte & 31)) & 1) !== held) {
        return at;
      }
      at++;
    } else {
      const code = tsw$code(s, at);
      if (tsw$holdsCode(sets, set + 5, tsw$at(sets, set + 4), code) !== (held === 1)) {
        return at;
      }
      at += tsw$width(code);
    }
  }
  return at;
}

function tsw$before(s: string, at: i64): i64 {
  let out = at - 1;
  while ((tsw$byte(s, out) & 0xc0) === 0x80) {
    out--;
  }
  return out;
}

function tsw$lineEnd(s: string, at: i64): boolean {
  const code = tsw$code(s, at);
  return code === 10 || code === 13 || code === 0x2028 || code === 0x2029;
}

function tsw$push(m: tsw$Made, sp: i64, what: i64, at: i64, low: i64): i64 {
  const room = m.room;
  if (sp + 3 > room.length) {
    tsw$resize(room, room.length * 2 + 64);
  }
  tsw$put(room, sp, what);
  tsw$put(room, sp + 1, at);
  tsw$put(room, sp + 2, low);
  return sp + 3;
}

function tsw$settledLook(m: tsw$Made, from: i64, sp: i64): i64 {
  const room = m.room;
  let out: i64 = from;
  for (let i: i64 = from; i < sp; i += 3) {
    const what = tsw$at(room, i);
    const at = tsw$at(room, i + 1);
    const low = tsw$at(room, i + 2);
    if (what === -1000000) {
      tsw$put(room, at, tsw$at(room, at) & ~low);
    } else if (what < 0) {
      tsw$put(room, out, what);
      tsw$put(room, out + 1, at);
      out += 3;
    }
  }
  return out;
}

function tsw$sameText(s: string, a: i64, b: i64, count: i64): boolean {
  for (let i: i64 = 0; i < count; i++) {
    if (tsw$byte(s, a + i) !== tsw$byte(s, b + i)) {
      return false;
    }
  }
  return true;
}

function tsw$tried(m: tsw$Made, s: string, start: i64): i64 {
  const { code, room } = m;
  const size = tsw$bytes(s);
  const slots = m.slots;
  const memo = slots + m.looks * 2;
  const base = memo + (m.slow ? ((size + 1) * m.marks >> 5) + 1 : 0);
  let sp: i64 = base;
  let pos: i64 = start;
  let op = m.entry;
  for (let i: i64 = 0; i < slots; i++) {
    tsw$put(room, i, -1);
  }
  while (true) {
    const kind = tsw$at(code, op);
    let next = tsw$at(code, op + 1);
    const a = tsw$at(code, op + 2);
    let ok = true;
    if (m.slow && kind >= 2 && kind <= 8 && kind !== 3 && kind !== 4) {
      const mark = tsw$at(code, op + 4);
      const bit = pos * m.marks + (mark >> 1);
      const word = memo + (bit >> 5);
      const mask = 1 << (bit & 31);
      const held = tsw$at(room, word);
      ok = (held & mask) === 0;
      if (ok) {
        tsw$put(room, word, held | mask);
        if ((mark & 1) === 1) {
          sp = tsw$push(m, sp, -1000000, word, mask);
        }
      }
    }
    if (ok) {
      switch (kind) {
        case 0:
          ok = false;
          break;
        case 1:
          return pos;
        case 2:
          sp = tsw$push(m, sp, a, pos, -1);
          break;
        case 3:
        case 4: {
          const from = pos;
          if (m.slow) {
            const mark = tsw$at(code, op + 4);
            while (ok) {
              const bit = pos * m.marks + (mark >> 1);
              const word = memo + (bit >> 5);
              const mask = 1 << (bit & 31);
              const held = tsw$at(room, word);
              if ((held & mask) !== 0) {
                ok = false;
                break;
              }
              tsw$put(room, word, held | mask);
              if ((mark & 1) === 1) {
                sp = tsw$push(m, sp, -1000000, word, mask);
              }
              if (kind === 3) {
                sp = tsw$push(m, sp, next, pos, -1);
              }
              const more = tsw$fits(m, a, s, pos);
              if (more === 0) {
                ok = kind === 4;
                break;
              }
              pos += more;
            }
            break;
          }
          pos = tsw$run(m.sets, a, s, pos, 1);
          m.steps -= pos - from;
          if (kind === 3 && pos > from) {
            sp = tsw$push(m, sp, op, pos, from);
          }
          break;
        }
        case 5:
          sp = tsw$push(m, sp, op, pos, 0);
          break;
        case 6: {
          const from = pos;
          const b = tsw$at(code, op + 3);
          for (let left: i64 = b >> 1; left > 0; left--) {
            const more = tsw$fits(m, a, s, pos);
            if (more === 0) {
              break;
            }
            pos += more;
          }
          m.steps -= pos - from;
          if ((b & 1) === 0 && pos > from) {
            sp = tsw$push(m, sp, op, pos, from);
          }
          break;
        }
        case 8:
          sp = tsw$push(m, sp, tsw$at(code, op + 3), pos, -1);
          tsw$put(room, slots + a * 2, sp);
          tsw$put(room, slots + a * 2 + 1, pos);
          break;
        case 7:
          tsw$put(room, slots + a * 2, sp);
          tsw$put(room, slots + a * 2 + 1, pos);
          break;
        case 9:
          if (sp > base) {
            sp = tsw$push(m, sp, -a, tsw$at(room, a), -1);
          }
          tsw$put(room, a, pos);
          break;
        case 10:
          if (a < 0x80 ? pos < size && tsw$byte(s, pos) === a : pos < size && tsw$code(s, pos) === a) {
            pos += tsw$at(code, op + 3);
          } else {
            ok = false;
          }
          break;
        case 11: {
          const more = tsw$fits(m, a, s, pos);
          pos += more;
          ok = more > 0;
          break;
        }
        case 12:
          for (let left: i64 = tsw$at(code, op + 3); left > 0 && ok; left--) {
            const more = tsw$fits(m, a, s, pos);
            pos += more;
            ok = more > 0;
          }
          break;
        case 13:
          ok = pos === 0;
          break;
        case 14:
          ok = pos === size;
          break;
        case 15:
          ok = pos === 0 || tsw$lineEnd(s, tsw$before(s, pos));
          break;
        case 16:
          ok = pos === size || tsw$lineEnd(s, pos);
          break;
        case 17: {
          const left = pos > 0 && tsw$fits(m, a, s, tsw$before(s, pos)) > 0;
          const right = tsw$fits(m, a, s, pos) > 0;
          ok = (left !== right) === (tsw$at(code, op + 3) === 1);
          break;
        }
        case 18:
          for (let slot: i64 = a; slot < tsw$at(code, op + 3); slot++) {
            const old = tsw$at(room, slot);
            if (old >= 0) {
              if (sp > base) {
                sp = tsw$push(m, sp, -slot, old, -1);
              }
              tsw$put(room, slot, -1);
            }
          }
          break;
        case 19:
        case 20: {
          const held = tsw$at(room, slots + a * 2);
          sp = tsw$settledLook(m, held, sp);
          pos = tsw$at(room, slots + a * 2 + 1);
          if (kind === 20) {
            tsw$put(room, held - 3, -1000001);
            ok = false;
          }
          break;
        }
        case 21:
        case 22: {
          const from = tsw$at(room, a);
          const count = tsw$at(room, a + 1) - from;
          if (from >= 0 && tsw$at(room, a + 1) >= 0) {
            const at = kind === 21 ? pos : pos - count;
            ok = at >= 0 && at + count <= size && tsw$sameText(s, from, at, count);
            pos = kind === 21 ? pos + count : at;
          }
          break;
        }
        case 23:
        case 24: {
          ok = pos > 0;
          if (ok) {
            pos = tsw$before(s, pos);
            ok = kind === 23 ? tsw$code(s, pos) === a : tsw$fits(m, a, s, pos) > 0;
          }
          break;
        }
      }
    }
    while (!ok) {
      if (sp === base) {
        return -1;
      }
      sp -= 3;
      const what = tsw$at(room, sp);
      const at = tsw$at(room, sp + 1);
      const low = tsw$at(room, sp + 2);
      if (what < 0) {
        if (what > -1000000) {
          tsw$put(room, -what, at);
        }
        continue;
      }
      m.steps--;
      if (m.steps < 0) {
        if (m.refers) {
          tsw$spend();
        } else if (!m.slow) {
          return -2;
        }
      }
      ok = true;
      next = what;
      pos = at;
      if (low < 0) {
        continue;
      }
      if (tsw$at(code, what) === 5) {
        const more = tsw$fits(m, tsw$at(code, what + 2), s, pos);
        pos += more;
        ok = more > 0;
      } else {
        pos = tsw$before(s, pos);
        if (pos > low) {
          sp = tsw$push(m, sp, what, pos, low);
        }
        next = tsw$at(code, what + 1);
      }
    }
    op = next;
  }
}

function tsw$foundAny(p: tsw$RegExp, s: string, from: i64, spots: i64[] | null): boolean {
  const m = p.made;
  if (m === null) {
    return tsw$foundBy(p.id, s, from, spots);
  }
  const size = tsw$bytes(s);
  const head = m.slots + m.looks * 2;
  if (m.room.length < head) {
    tsw$resize(m.room, head + 60);
  }
  m.steps = 32 * size + 1024;
  m.slow = false;
  let start: i64 = from;
  let end: i64 = -1;
  while (true) {
    if (m.first >= 0 && m.anchored) {
      if (tsw$fits(m, m.first, s, start) === 0) {
        break;
      }
    } else if (m.first >= 0) {
      start = tsw$run(m.sets, m.first, s, start, 0);
      if (start >= size) {
        break;
      }
    }
    end = tsw$tried(m, s, start);
    if (end === -2) {
      const words = ((size + 1) * m.marks >> 5) + 1;
      if (m.room.length < head + words + 60) {
        tsw$resize(m.room, head + words + 60);
      }
      for (let i: i64 = 0; i < words; i++) {
        tsw$put(m.room, head + i, 0);
      }
      m.slow = true;
      continue;
    }
    if (end >= 0 || m.anchored || start >= size) {
      break;
    }
    start += tsw$width(tsw$code(s, start));
  }
  if (end >= 0 && spots !== null) {
    tsw$put(spots, 0, start);
    tsw$put(spots, 1, end);
    for (let i: i64 = 2; i < spots.length; i++) {
      tsw$put(spots, i, tsw$at(m.room, i));
    }
  }
  if (m.room.length > 4096) {
    tsw$resize(m.room, 0);
  }
  return end >= 0;
}
