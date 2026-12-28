function tsw$start(at: i64, n: i64): i64 {
  if (at < 0) {
    return at + n < 0 ? 0 : at + n;
  }
  return at > n ? n : at;
}

function tsw$insert<T>(xs: T[], at: i64, skip: i64, items: readonly T[]): void {
  const n = xs.length;
  const more = items.length;
  const after = n - at - skip;
  if (more > skip) {
    tsw$resize(xs, n - skip + more);
  }
  tsw$copy(xs, at + more, xs, at + skip, after);
  tsw$copy(xs, at, items, 0, more);
  if (more < skip) {
    tsw$resize(xs, n - skip + more);
  }
}

function tsw$Array$at<T>(xs: readonly T[], at: i64): T | null {
  return xs[at < 0 ? at + xs.length : at];
}

function tsw$Array$push<T>(xs: T[], ...items: T[]): i64 {
  const n = xs.length;
  tsw$resize(xs, n + items.length);
  tsw$copy(xs, n, items, 0, items.length);
  return xs.length;
}

function tsw$Array$pop<T>(xs: T[]): T | null {
  const last = xs.length - 1;
  if (last < 0) {
    return null;
  }
  const x = tsw$at(xs, last);
  tsw$resize(xs, last);
  return x;
}

function tsw$Array$shift<T>(xs: T[]): T | null {
  const left = xs.length - 1;
  if (left < 0) {
    return null;
  }
  const x = tsw$at(xs, 0);
  tsw$copy(xs, 0, xs, 1, left);
  tsw$resize(xs, left);
  return x;
}

function tsw$Array$unshift<T>(xs: T[], ...items: T[]): i64 {
  tsw$insert(xs, 0, 0, items);
  return xs.length;
}

function tsw$Array$splice<T>(xs: T[], start: i64, count?: i64, ...items: T[]): T[] {
  const n = xs.length;
  const at = tsw$start(start, n);
  const skip = tsw$count(count ?? n, n - at);
  const gone = xs.slice(at, at + skip);
  tsw$insert(xs, at, skip, items);
  return gone;
}

function tsw$count(count: i64, most: i64): i64 {
  if (count > most) {
    return most;
  }
  return count < 0 ? 0 : count;
}

function tsw$Array$toSpliced<T>(xs: readonly T[], start: i64, count?: i64, ...items: T[]): T[] {
  const n = xs.length;
  const at = tsw$start(start, n);
  const skip = tsw$count(count ?? n, n - at);
  const out: T[] = [];
  tsw$resize(out, n - skip + items.length);
  tsw$copy(out, 0, xs, 0, at);
  tsw$copy(out, at, items, 0, items.length);
  tsw$copy(out, at + items.length, xs, at + skip, n - at - skip);
  return out;
}

function tsw$Array$with<T>(xs: readonly T[], at: i64, value: T): T[] {
  const i = at < 0 ? at + xs.length : at;
  const out = xs.slice();
  out[i] = value;
  return out;
}

function tsw$Array$concat<T>(xs: readonly T[], ...lists: (readonly T[])[]): T[] {
  let n = xs.length;
  for (const list of lists) {
    n += list.length;
  }
  const out: T[] = [];
  tsw$resize(out, n);
  tsw$copy(out, 0, xs, 0, xs.length);
  let at = xs.length;
  for (const list of lists) {
    tsw$copy(out, at, list, 0, list.length);
    at += list.length;
  }
  return out;
}

function tsw$Array$flat<T>(xs: readonly (readonly T[])[]): T[] {
  let n = 0;
  for (const list of xs) {
    n += list.length;
  }
  const out: T[] = [];
  tsw$resize(out, n);
  let at = 0;
  for (const list of xs) {
    tsw$copy(out, at, list, 0, list.length);
    at += list.length;
  }
  return out;
}

function tsw$Array$flatMap<T, U>(xs: readonly T[], change: (value: T, index: i64) => readonly U[]): U[] {
  const out: U[] = [];
  const n = xs.length;
  for (let i = 0; i < n && i < xs.length; i++) {
    const list = change(tsw$at(xs, i), i);
    const at = out.length;
    const more = list.length;
    tsw$resize(out, at + more);
    tsw$copy(out, at, list, 0, more);
  }
  return out;
}

function tsw$Array$findLast<T>(xs: readonly T[], test: (value: T, index: i64) => boolean): T | null {
  for (let i = xs.length - 1; i >= 0; i--) {
    if (i < xs.length) {
      const x = tsw$at(xs, i);
      if (test(x, i)) {
        return x;
      }
    }
  }
  return null;
}

function tsw$Array$findLastIndex<T>(xs: readonly T[], test: (value: T, index: i64) => boolean): i64 {
  for (let i = xs.length - 1; i >= 0; i--) {
    if (i < xs.length && test(tsw$at(xs, i), i)) {
      return i;
    }
  }
  return -1;
}

function tsw$Array$reduceRight<T, U>(xs: readonly T[], step: (total: U, value: T, index: i64) => U, start: U): U {
  let total = start;
  for (let i = xs.length - 1; i >= 0; i--) {
    if (i < xs.length) {
      total = step(total, tsw$at(xs, i), i);
    }
  }
  return total;
}

function tsw$Array$sort$texts<T>(xs: T[]): T[] {
  return xs.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

function tsw$Array$toSorted$texts<T>(xs: readonly T[]): T[] {
  return xs.toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

function tsw$Array$reduceRight$first<T>(xs: readonly T[], step: (total: T, value: T, index: i64) => T): T {
  assert(xs.length > 0);
  let total = tsw$at(xs, xs.length - 1);
  for (let i = xs.length - 2; i >= 0; i--) {
    if (i < xs.length) {
      total = step(total, tsw$at(xs, i), i);
    }
  }
  return total;
}

function tsw$Array$lastIndexOf<T>(xs: readonly T[], value: Readonly<T>, from?: i64): i64 {
  const n = xs.length;
  let i = n - 1;
  if (from != null && from < n) {
    i = from < 0 ? from + n : from;
  }
  while (i >= 0) {
    if (tsw$at(xs, i) === value) {
      return i;
    }
    i--;
  }
  return -1;
}

function tsw$Array$indexOf<T>(xs: readonly T[], value: Readonly<T>, from: i64): i64 {
  const at = tsw$start(from, xs.length);
  const found = xs.slice(at).indexOf(value);
  return found < 0 ? found : found + at;
}

function tsw$Array$includes<T>(xs: readonly T[], value: Readonly<T>, from: i64): boolean {
  return xs.slice(from).includes(value);
}

function tsw$Array$fill<T>(xs: T[], value: T, start?: i64, end?: i64): T[] {
  const n = xs.length;
  const to = tsw$start(end ?? n, n);
  for (let i = tsw$start(start ?? 0, n); i < to; i++) {
    xs[i] = value;
  }
  return xs;
}

function tsw$Array$fill$count(length: i64): i64 {
  if (length < 0 || length > 4294967295) {
    const none: i64[] = [];
    tsw$resize(none, length);
  }
  return length;
}

function tsw$Array$fill$new<T>(length: i64, value: T): T[] {
  const out: T[] = [];
  tsw$resize(out, length);
  for (let i = 0; i < length; i++) {
    out[i] = value;
  }
  return out;
}

function tsw$Array$from$from<U>(places: { length: i64 }, make: (nothing: unknown, index: i64) => U): U[] {
  const out: U[] = [];
  const n = places.length;
  for (let i = 0; i < n; i++) {
    out.push(make(tsw$nothing(), i));
  }
  return out;
}

function tsw$Array$from$_places(places: { length: i64 }): unknown[] {
  const out: unknown[] = [];
  const n = places.length;
  for (let i = 0; i < n; i++) {
    out.push(tsw$nothing());
  }
  return out;
}

function tsw$Array$from$copy<T>(xs: readonly T[]): T[] {
  return xs.slice();
}

function tsw$Array$from$map<T, U>(xs: readonly T[], change: (value: T, index: i64) => U): U[] {
  return xs.map(change);
}
