const tsw$LISTED = 0x9000;
const tsw$HANGUL = 0xfffe;
const tsw$PAIRS = 544;
const tsw$ENDS = 0x4000;
const tsw$MORE = 0x8000;
const tsw$FOLLOWS = 0x10000;
const tsw$JOINS = 0x20000;
const tsw$ENDS_OPEN = 0x40000;
const tsw$SPLITS = 0x80000;
const tsw$JOINS_MARKS = 0x100000;
const tsw$HARD = -1;

function tsw$String$localeCompare(s: string, other: string): i64 {
  const size = tsw$bytes(s);
  const otherSize = tsw$bytes(other);
  const least = size < otherSize ? size : otherSize;
  let from = 0;
  while (from < least && tsw$byte(s, from) === tsw$byte(other, from)) {
    from++;
  }
  if (from === size && from === otherSize) {
    return 0;
  }
  while (from > 0 && from < size && from < otherSize && (tsw$byte(s, from) & 0xc0) === 0x80) {
    from--;
  }
  while (from > 0 && (tsw$followsAt(s, size, from) || tsw$followsAt(other, otherSize, from))) {
    from = tsw$before(s, from);
  }
  for (let level = 0; level < 3; level++) {
    let a = from;
    let b = from;
    let first = 0;
    do {
      a = tsw$weighed(s, size, a, level);
      b = tsw$weighed(other, otherSize, b, level);
      if (a === tsw$HARD || b === tsw$HARD) {
        return tsw$orderedLists(tsw$elements(s, from), tsw$elements(other, from));
      }
      first = tsw$weightIn(a);
      const second = tsw$weightIn(b);
      if (first !== second) {
        return first < second ? -1 : 1;
      }
    } while (first !== 0);
  }
  return 0;
}

function tsw$weightIn(state: i64): i64 {
  if (state < 0) {
    return ~state >> 32;
  }
  const weight = state >> 47;
  return weight < tsw$LISTED ? weight : tsw$word(weight - tsw$LISTED);
}

function tsw$cellOf(code: i64): i64 {
  const group = tsw$half(code >> 10) << 6;
  const block = tsw$word(group + ((code >> 4) & 63));
  const cell = tsw$half(((block & 0xffff) << 4) + (code & 15));
  return cell > 0 && cell < tsw$LISTED ? cell + (block >> 16) : cell;
}

function tsw$isEntry(cell: i64): boolean {
  return cell >= tsw$LISTED && cell < tsw$HANGUL;
}

function tsw$infoAt(entry: i64): i64 {
  return (tsw$word(entry) & tsw$MORE) !== 0 ? tsw$word(entry - 1) : 0;
}

function tsw$infoOf(code: i64): i64 {
  const cell = tsw$cellOf(code);
  return tsw$isEntry(cell) ? tsw$infoAt(cell - tsw$LISTED) : 0;
}

function tsw$followsAt(s: string, size: i64, at: i64): boolean {
  return (
    at < size &&
    tsw$byte(s, at) >= 0x80 &&
    (tsw$infoOf(tsw$code(s, at)) & tsw$FOLLOWS) !== 0
  );
}

function tsw$farKey(code: i64, cell: i64): i64 {
  return cell === 0 ? code + 0x200000 : code < 0x4e00 ? code + 0x20000 : code + 0x10000;
}

function tsw$levelOf(word: i64, level: i64): i64 {
  return level === 0 ? word >> 16 : level === 1 ? (word >> 5) & 0x1ff : word & 31;
}

function tsw$weighed(s: string, size: i64, state: i64, level: i64): i64 {
  const known = state < 0 ? ~state & 0xffffffff : state;
  let at = known & 0xffffffff;
  let entry = (known >> 32) & 0x7fff;
  while (true) {
    while (entry !== 0) {
      const word = tsw$word(entry);
      entry = (word & tsw$ENDS) !== 0 ? 0 : entry + 1;
      const weight = tsw$levelOf(word, level);
      if (weight !== 0) {
        return (weight << 47) | (entry << 32) | at;
      }
    }
    if (at >= size) {
      return at;
    }
    const code = tsw$code(s, at);
    const cell = tsw$cellOf(code);
    const next = at + tsw$width(code);
    if (!tsw$isEntry(cell)) {
      if (cell === tsw$HANGUL) {
        entry = tsw$PAIRS + ((code - 0xac00) % 588) * 2;
      } else if (level === 0 && (cell === 0 || cell > tsw$HANGUL)) {
        return ~((tsw$farKey(code, cell) << 32) | next);
      }
      const lead = cell === tsw$HANGUL ? tsw$cellOf(0x1100 + idiv(code - 0xac00, 588)) : cell;
      const weight = level === 0 ? lead : level;
      return (weight << 47) | (entry << 32) | next;
    }
    entry = cell - tsw$LISTED;
    at = next;
    const info = tsw$infoAt(entry);
    if (info !== 0) {
      const joined = tsw$joinedAt(s, size, at, entry, info);
      if (joined === tsw$HARD) {
        return joined;
      }
      entry = joined >> 32;
      at = joined & 0xffffffff;
    }
  }
}

function tsw$joinedAt(s: string, size: i64, after: i64, from: i64, about: i64): i64 {
  let at = after;
  let entry = from;
  let info = about;
  if ((info & 0xffff) !== 0 && !tsw$marksInOrder(s, size, at)) {
    return tsw$HARD;
  }
  while ((info & (tsw$JOINS | tsw$ENDS_OPEN)) !== 0 && at < size) {
    const code = tsw$code(s, at);
    const next = code < 0x80 ? 0 : tsw$infoOf(code);
    if ((next & tsw$FOLLOWS) === 0) {
      break;
    }
    const to = (info & tsw$JOINS) === 0 ? 0 : tsw$joinedBy(entry, code);
    if (to === 0) {
      const marks = (next & 0xff) !== 0 && (info & tsw$JOINS_MARKS) !== 0;
      if (marks || ((info & tsw$ENDS_OPEN) | (next & tsw$SPLITS)) !== 0) {
        return tsw$HARD;
      }
      break;
    }
    if ((next & 0xffff) !== 0 && !tsw$marksInOrder(s, size, at + tsw$width(code))) {
      return tsw$HARD;
    }
    entry = to;
    at += tsw$width(code);
    info = tsw$infoAt(entry);
  }
  return (entry << 32) | at;
}

function tsw$marksInOrder(s: string, size: i64, after: i64): boolean {
  const here = tsw$before(s, after);
  let last = tsw$infoOf(tsw$code(s, here)) & 0xffff;
  if ((last & 0xff) !== 0 && here > 0) {
    const before = tsw$infoOf(tsw$code(s, tsw$before(s, here)));
    if ((before & 0xff) !== 0) {
      return true;
    }
    if (((before >> 8) & 0xff) > (last & 0xff)) {
      return false;
    }
  }
  let at = after;
  while (at < size && tsw$byte(s, at) >= 0x80) {
    const code = tsw$code(s, at);
    const next = tsw$infoOf(code);
    if ((next & 0xff) === 0) {
      return true;
    }
    if (last >> 8 > (next & 0xff)) {
      return false;
    }
    last = next & 0xffff;
    at += tsw$width(code);
  }
  return true;
}

function tsw$joinedBy(entry: i64, code: i64): i64 {
  let at = entry;
  while ((tsw$word(at) & tsw$ENDS) === 0) {
    at++;
  }
  let low = 0;
  let high = tsw$word(at + 1);
  while (low < high) {
    const middle = (low + high) >> 1;
    const found = tsw$word(at + 2 + middle * 2);
    if (found === code) {
      return tsw$word(at + 3 + middle * 2);
    }
    if (found < code) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return 0;
}

function tsw$markOf(code: i64): i64 {
  return tsw$infoOf(code) & 0xff;
}

function tsw$putOrdered(codes: i64[], code: i64): void {
  const mark = tsw$markOf(code);
  let at = codes.length;
  codes.push(code);
  while (mark !== 0 && at > 0 && tsw$markOf(tsw$at(codes, at - 1)) > mark) {
    codes[at] = tsw$at(codes, at - 1);
    at--;
  }
  codes[at] = code;
}

function tsw$splitCodes(s: string, from: i64): i64[] {
  const size = tsw$bytes(s);
  const codes: i64[] = [];
  let at = from;
  while (at < size) {
    const code = tsw$code(s, at);
    at += tsw$width(code);
    if ((tsw$infoOf(code) & tsw$SPLITS) === 0) {
      tsw$putOrdered(codes, code);
      continue;
    }
    let part = tsw$cellOf(code) - tsw$LISTED;
    while ((tsw$word(part) & tsw$ENDS) === 0) {
      part++;
    }
    do {
      part++;
      tsw$putOrdered(codes, tsw$word(part) & 0x1fffff);
    } while (tsw$word(part) >> 31 === 0);
  }
  return codes;
}

function tsw$elements(s: string, from: i64): i64[] {
  const codes = tsw$splitCodes(s, from);
  const out: i64[] = [];
  for (let i = 0; i < codes.length; i++) {
    const code = tsw$at(codes, i);
    if (code < 0) {
      continue;
    }
    const cell = tsw$cellOf(code);
    if (tsw$isEntry(cell)) {
      tsw$putWords(out, tsw$joinedIn(codes, i, cell - tsw$LISTED));
    } else if (cell === tsw$HANGUL) {
      out.push((tsw$cellOf(0x1100 + idiv(code - 0xac00, 588)) << 16) | 0x22);
      tsw$putWords(out, tsw$PAIRS + ((code - 0xac00) % 588) * 2);
    } else {
      const far = cell === 0 || cell > tsw$HANGUL;
      out.push(((far ? tsw$farKey(code, cell) : cell) << 16) | 0x22);
    }
  }
  return out;
}

function tsw$putWords(out: i64[], from: i64): void {
  let at = from - 1;
  do {
    at++;
    const word = tsw$word(at);
    const first = word >> 16;
    out.push(((first < tsw$LISTED ? first : tsw$word(first - tsw$LISTED)) << 16) | (word & 0x3fff));
  } while ((tsw$word(at) & tsw$ENDS) === 0);
}

function tsw$joinedIn(codes: i64[], at: i64, from: i64): i64 {
  let entry = from;
  let info = tsw$infoAt(entry);
  let passed = 0;
  for (let i = at + 1; i < codes.length && (info & tsw$JOINS) !== 0; i++) {
    const code = tsw$at(codes, i);
    const mark = code < 0 ? 0 : tsw$markOf(code);
    if (code < 0 || (passed !== 0 && mark === passed)) {
      continue;
    }
    const to = passed !== 0 && mark === 0 ? 0 : tsw$joinedBy(entry, code);
    if (to !== 0) {
      entry = to;
      info = tsw$infoAt(entry);
      codes[i] = -1;
    } else if (mark === 0) {
      break;
    } else {
      passed = mark;
    }
  }
  return entry;
}

function tsw$orderedLists(a: i64[], b: i64[]): i64 {
  for (let level = 0; level < 3; level++) {
    let i = 0;
    let j = 0;
    let first = 0;
    do {
      first = 0;
      while (i < a.length && first === 0) {
        first = tsw$levelOf(tsw$at(a, i), level);
        i++;
      }
      let second = 0;
      while (j < b.length && second === 0) {
        second = tsw$levelOf(tsw$at(b, j), level);
        j++;
      }
      if (first !== second) {
        return first < second ? -1 : 1;
      }
    } while (first !== 0);
  }
  return 0;
}
