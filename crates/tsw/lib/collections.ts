type tsw$Table<K> = {
  keys: K[];
  marks: i32[];
  slots: i32[];
  first: i64;
  gone: i64;
  walked: boolean;
  next: tsw$Table<K> | null;
  moved: i32[];
  stale: boolean;
};

type tsw$Cursor<K> = { table: tsw$Table<K>; at: i64 };

type tsw$Map<K, V> = { table: tsw$Table<K>; held: V[] };

type tsw$ReadonlyMap<K, V> = { readonly table: tsw$Table<K>; readonly held: readonly V[] };

type tsw$Set<K> = { table: tsw$Table<K> };

type tsw$ReadonlySet<K> = { readonly table: tsw$Table<K> };

type tsw$Keys<K> = { table: tsw$Table<K>; at: i64 };

type tsw$Values<K, V> = { table: tsw$Table<K>; at: i64; from: tsw$ReadonlyMap<K, V> };

type tsw$Entries<K, V> = { table: tsw$Table<K>; at: i64; from: tsw$ReadonlyMap<K, V> };

type tsw$Twice<K> = { table: tsw$Table<K>; at: i64 };

type tsw$Items<T> = { list: readonly T[]; at: i64 };

type tsw$Places<T> = { list: readonly T[]; at: i64 };

type tsw$Numbered<T> = { list: readonly T[]; at: i64 };

type tsw$Generator<T> = { at: i64; code: i64; held: T; closing: boolean };

type tsw$Next<T> = { done: false; value: T } | { done: true; value?: T };

function tsw$table<K>(walked: boolean): tsw$Table<K> {
  return {
    keys: [],
    marks: [],
    slots: [],
    first: 0,
    gone: 0,
    walked,
    next: null,
    moved: [],
    stale: false,
  };
}

function tsw$rehash<K>(t: tsw$Table<K>): void {
  const marks = t.marks;
  const slots = t.slots;
  tsw$forget(slots, 0, slots.length);
  for (let i = 0; i < marks.length; i++) {
    if (tsw$at(marks, i) >= 0) {
      const mark = tsw$hash(tsw$at(t.keys, i));
      marks[i] = mark;
      if (slots.length > 0) {
        tsw$slot(slots, mark, i + 1);
      }
    }
  }
  t.stale = false;
}

function tsw$look<K>(t: tsw$Table<K>, k: Readonly<K>, mark: i32): i64 {
  if (tsw$byPlace(k) && t.stale) {
    tsw$rehash(t);
  }
  const marks = t.marks;
  const slots = t.slots;
  if (slots.length === 0) {
    const n = marks.length;
    for (let i = 0; i < n; i++) {
      if (tsw$at(marks, i) === mark && tsw$same(tsw$at(t.keys, i), k)) {
        return i;
      }
    }
    return -1;
  }
  const last: i64 = slots.length - 1;
  let at: i64 = toI64(mark) & last;
  while (true) {
    const i = toI64(tsw$at(slots, at)) - 1;
    if (i < 0) {
      return -1;
    }
    if (tsw$at(marks, i) === mark && tsw$same(tsw$at(t.keys, i), k)) {
      return i;
    }
    at = (at + 1) & last;
  }
}

function tsw$enter<K>(t: tsw$Table<K>, k: K, mark: i32): void {
  t.keys.push(tsw$key(k));
  const n = t.marks.push(mark);
  if (t.slots.length > 0) {
    tsw$slot(t.slots, mark, n);
  }
}

function tsw$slot(slots: i32[], mark: i32, place: i64): void {
  const last: i64 = slots.length - 1;
  let at: i64 = toI64(mark) & last;
  while (tsw$at(slots, at) !== 0) {
    at = (at + 1) & last;
  }
  slots[at] = toI32(place);
}

function tsw$full<K>(t: tsw$Table<K>): boolean {
  const n = t.marks.length;
  return n >= 8 && n * 4 >= t.slots.length * 3;
}

function tsw$sparse<K>(t: tsw$Table<K>): boolean {
  return t.gone >= 16 && t.gone * 2 > t.marks.length;
}

function tsw$remove<K>(t: tsw$Table<K>, i: i64): void {
  const marks = t.marks;
  marks[i] = -1;
  tsw$forget(t.keys, i, 1);
  t.gone += 1;
  let first = t.first;
  while (first < marks.length && tsw$at(marks, first) < 0) {
    first += 1;
  }
  t.first = first;
}

function tsw$kept<T>(xs: T[], marks: readonly i32[], apart: boolean): T[] {
  const out: T[] = apart ? [] : xs;
  let to = 0;
  for (let i = 0; i < marks.length; i++) {
    if (tsw$at(marks, i) >= 0) {
      const x = tsw$at(xs, i);
      if (apart) {
        out.push(x);
      } else {
        out[to] = x;
      }
      to += 1;
    }
  }
  if (!apart) {
    tsw$forget(out, to, out.length - to);
    tsw$resize(out, to);
  }
  return out;
}

function tsw$packed<K>(t: tsw$Table<K>): tsw$Table<K> {
  const marks = t.marks;
  const out = t.walked ? tsw$table<K>(true) : t;
  if (t.walked) {
    const moved: i32[] = [];
    let live: i32 = 0;
    for (const mark of marks) {
      moved.push(live);
      if (mark >= 0) {
        live += 1;
      }
    }
    moved.push(live);
    t.moved = moved;
    t.next = out;
  }
  out.keys = tsw$kept(t.keys, marks, t.walked);
  out.marks = tsw$kept(marks, marks, t.walked);
  out.gone = 0;
  out.first = 0;
  return out;
}

function tsw$index<K>(t: tsw$Table<K>): void {
  const n = t.marks.length;
  if (n < 8) {
    t.slots = [];
    return;
  }
  let size = 16;
  while (size * 3 < n * 8) {
    size *= 2;
  }
  const slots: i32[] = [];
  tsw$resize(slots, size);
  tsw$forget(slots, 0, size);
  for (let i = 0; i < n; i++) {
    const mark = tsw$at(t.marks, i);
    if (mark >= 0) {
      tsw$slot(slots, mark, i + 1);
    }
  }
  t.slots = slots;
}

function tsw$cleared<K>(t: tsw$Table<K>): tsw$Table<K> {
  const out = tsw$table<K>(t.walked);
  t.next = out;
  return out;
}

function tsw$here<K>(c: tsw$Cursor<K>): tsw$Table<K> {
  let t = c.table;
  while (true) {
    const next = t.next;
    if (next === null) {
      break;
    }
    c.at = c.at < t.moved.length ? toI64(tsw$at(t.moved, c.at)) : 0;
    t = next;
  }
  c.table = t;
  return t;
}

function tsw$step<K>(c: tsw$Cursor<K>): boolean {
  if (c.at < 0) {
    return false;
  }
  const t = tsw$here(c);
  const marks = t.marks;
  let at = c.at < t.first ? t.first : c.at;
  while (at < marks.length && tsw$at(marks, at) < 0) {
    at += 1;
  }
  const more = at < marks.length;
  c.at = more ? at + 1 : -1;
  return more;
}

function tsw$Keys$_item<K>(c: tsw$Keys<K>): K {
  return tsw$at(c.table.keys, c.at - 1);
}

function tsw$Keys$_list<K>(c: tsw$Keys<K>, most: i64): K[] {
  const out: K[] = [];
  while (out.length !== most && tsw$step<K>(c)) {
    out.push(tsw$Keys$_item(c));
  }
  return out;
}

function tsw$Keys$next<K>(c: tsw$Keys<K>): tsw$Next<K> {
  return tsw$step<K>(c) ? { done: false, value: tsw$Keys$_item(c) } : { done: true };
}

function tsw$Values$_item<K, V>(c: tsw$Values<K, V>): V {
  return tsw$at(c.from.held, c.at - 1);
}

function tsw$Values$_list<K, V>(c: tsw$Values<K, V>, most: i64): V[] {
  const out: V[] = [];
  while (out.length !== most && tsw$step<K>(c)) {
    out.push(tsw$Values$_item(c));
  }
  return out;
}

function tsw$Values$next<K, V>(c: tsw$Values<K, V>): tsw$Next<V> {
  return tsw$step<K>(c) ? { done: false, value: tsw$Values$_item(c) } : { done: true };
}

function tsw$Entries$_first<K, V>(c: tsw$Entries<K, V>): K {
  return tsw$at(c.table.keys, c.at - 1);
}

function tsw$Entries$_second<K, V>(c: tsw$Entries<K, V>): V {
  return tsw$at(c.from.held, c.at - 1);
}

function tsw$Entries$_item<K, V>(c: tsw$Entries<K, V>): [K, V] {
  return [tsw$Entries$_first(c), tsw$Entries$_second(c)];
}

function tsw$Entries$_list<K, V>(c: tsw$Entries<K, V>, most: i64): [K, V][] {
  const out: [K, V][] = [];
  while (out.length !== most && tsw$step<K>(c)) {
    out.push(tsw$Entries$_item(c));
  }
  return out;
}

function tsw$Entries$next<K, V>(c: tsw$Entries<K, V>): tsw$Next<[K, V]> {
  return tsw$step<K>(c) ? { done: false, value: tsw$Entries$_item(c) } : { done: true };
}

function tsw$Twice$_first<K>(c: tsw$Twice<K>): K {
  return tsw$at(c.table.keys, c.at - 1);
}

function tsw$Twice$_second<K>(c: tsw$Twice<K>): K {
  return tsw$at(c.table.keys, c.at - 1);
}

function tsw$Twice$_item<K>(c: tsw$Twice<K>): [K, K] {
  const k = tsw$Twice$_first(c);
  return [k, k];
}

function tsw$Twice$_list<K>(c: tsw$Twice<K>, most: i64): [K, K][] {
  const out: [K, K][] = [];
  while (out.length !== most && tsw$step<K>(c)) {
    out.push(tsw$Twice$_item(c));
  }
  return out;
}

function tsw$Twice$next<K>(c: tsw$Twice<K>): tsw$Next<[K, K]> {
  return tsw$step<K>(c) ? { done: false, value: tsw$Twice$_item(c) } : { done: true };
}

function tsw$Generator$_step<T>(c: tsw$Generator<T>): boolean {
  if (c.at === -1) {
    return false;
  }
  assert(c.at >= 0);
  tsw$resume(c);
  return c.at !== -1;
}

function tsw$Generator$_item<T>(c: tsw$Generator<T>): T {
  return c.held;
}

function tsw$Generator$_list<T>(c: tsw$Generator<T>, most: i64): T[] {
  const out: T[] = [];
  while (out.length !== most && tsw$Generator$_step(c)) {
    out.push(c.held);
  }
  if (most >= 0) {
    tsw$Generator$_close(c);
  }
  return out;
}

function tsw$Generator$_close<T>(c: tsw$Generator<T>): void {
  if (c.at > 0) {
    c.closing = true;
    tsw$resume(c);
  } else {
    c.at = -1;
  }
}

function tsw$Generator$next<T>(c: tsw$Generator<T>): tsw$Next<T> {
  return tsw$Generator$_step(c) ? { done: false, value: c.held } : { done: true };
}

function tsw$Items$_step<T>(c: tsw$Items<T>): boolean {
  const more = c.at >= 0 && c.at < c.list.length;
  c.at = more ? c.at + 1 : -1;
  return more;
}

function tsw$Items$_item<T>(c: tsw$Items<T>): T {
  return tsw$at(c.list, c.at - 1);
}

function tsw$Items$_list<T>(c: tsw$Items<T>, most: i64): T[] {
  const out: T[] = [];
  while (out.length !== most && tsw$Items$_step(c)) {
    out.push(tsw$Items$_item(c));
  }
  return out;
}

function tsw$Items$next<T>(c: tsw$Items<T>): tsw$Next<T> {
  return tsw$Items$_step(c) ? { done: false, value: tsw$Items$_item(c) } : { done: true };
}

function tsw$Places$_step<T>(c: tsw$Places<T>): boolean {
  const more = c.at >= 0 && c.at < c.list.length;
  c.at = more ? c.at + 1 : -1;
  return more;
}

function tsw$Places$_item<T>(c: tsw$Places<T>): i64 {
  return c.at - 1;
}

function tsw$Places$_list<T>(c: tsw$Places<T>, most: i64): i64[] {
  const out: i64[] = [];
  while (out.length !== most && tsw$Places$_step(c)) {
    out.push(tsw$Places$_item(c));
  }
  return out;
}

function tsw$Places$next<T>(c: tsw$Places<T>): tsw$Next<i64> {
  return tsw$Places$_step(c) ? { done: false, value: tsw$Places$_item(c) } : { done: true };
}

function tsw$Numbered$_step<T>(c: tsw$Numbered<T>): boolean {
  const more = c.at >= 0 && c.at < c.list.length;
  c.at = more ? c.at + 1 : -1;
  return more;
}

function tsw$Numbered$_first<T>(c: tsw$Numbered<T>): i64 {
  return c.at - 1;
}

function tsw$Numbered$_second<T>(c: tsw$Numbered<T>): T {
  return tsw$at(c.list, c.at - 1);
}

function tsw$Numbered$_item<T>(c: tsw$Numbered<T>): [i64, T] {
  return [c.at - 1, tsw$at(c.list, c.at - 1)];
}

function tsw$Numbered$_list<T>(c: tsw$Numbered<T>, most: i64): [i64, T][] {
  const out: [i64, T][] = [];
  while (out.length !== most && tsw$Numbered$_step(c)) {
    out.push(tsw$Numbered$_item(c));
  }
  return out;
}

function tsw$Numbered$next<T>(c: tsw$Numbered<T>): tsw$Next<[i64, T]> {
  return tsw$Numbered$_step(c) ? { done: false, value: tsw$Numbered$_item(c) } : { done: true };
}

function tsw$Array$values<T>(xs: readonly T[]): tsw$Items<T> {
  return { list: xs, at: 0 };
}

function tsw$Array$keys<T>(xs: readonly T[]): tsw$Places<T> {
  return { list: xs, at: 0 };
}

function tsw$Array$entries<T>(xs: readonly T[]): tsw$Numbered<T> {
  return { list: xs, at: 0 };
}

function tsw$Map$_new<K, V>(): tsw$Map<K, V> {
  return { table: tsw$table<K>(false), held: [] };
}

function tsw$Map$_from<K, V>(entries: readonly (readonly [K, V])[]): tsw$Map<K, V> {
  const out = tsw$Map$_new<K, V>();
  for (const [k, v] of entries) {
    tsw$Map$set(out, k, v);
  }
  return out;
}

function tsw$Map$_copy<K, V>(from: tsw$ReadonlyMap<K, V>): tsw$Map<K, V> {
  const t = tsw$copied(from.table);
  return { table: t, held: tsw$live(from.held, from.table) };
}

function tsw$live<K, T>(xs: readonly T[], t: tsw$Table<K>): T[] {
  if (t.gone === 0) {
    return xs.slice();
  }
  const out: T[] = [];
  for (let i = 0; i < xs.length; i++) {
    if (tsw$at(t.marks, i) >= 0) {
      out.push(tsw$at(xs, i));
    }
  }
  return out;
}

function tsw$copied<K>(from: tsw$Table<K>): tsw$Table<K> {
  const out = tsw$table<K>(false);
  out.keys = tsw$live(from.keys, from);
  out.marks = tsw$live(from.marks, from);
  out.stale = from.stale;
  if (from.gone === 0) {
    out.slots = from.slots.slice();
  } else {
    tsw$index(out);
  }
  return out;
}

function tsw$Map$_out<K, V>(m: tsw$ReadonlyMap<K, V>): [readonly K[], readonly V[]] {
  const t = m.table;
  return t.gone === 0 ? [t.keys, m.held] : [tsw$live(t.keys, t), tsw$live(m.held, t)];
}

function tsw$Map$_in<K, V>(keys: readonly K[], held: readonly V[]): tsw$Map<K, V> | null {
  const out = tsw$Map$_new<K, V>();
  for (let i = 0; i < keys.length; i++) {
    tsw$Map$set(out, tsw$at(keys, i), tsw$at(held, i));
  }
  return tsw$Map$_size(out) === keys.length ? out : null;
}

function tsw$Map$_size<K, V>(m: tsw$ReadonlyMap<K, V>): i64 {
  return m.table.marks.length - m.table.gone;
}

function tsw$Map$get<K, V>(m: tsw$ReadonlyMap<K, V>, key: Readonly<K>): V | null {
  const i = tsw$look<K>(m.table, key, tsw$hash(key));
  return i < 0 ? null : tsw$at(m.held, i);
}

function tsw$Map$has<K, V>(m: tsw$ReadonlyMap<K, V>, key: Readonly<K>): boolean {
  return tsw$look<K>(m.table, key, tsw$hash(key)) >= 0;
}

function tsw$Map$_pack<K, V>(m: tsw$Map<K, V>): void {
  const t = m.table;
  m.held = tsw$kept(m.held, t.marks, t.walked);
  m.table = tsw$packed(t);
}

function tsw$Map$set<K, V>(m: tsw$Map<K, V>, key: K, value: V): tsw$Map<K, V> {
  const mark = tsw$hash(key);
  const i = tsw$look<K>(m.table, key, mark);
  if (i >= 0) {
    m.held[i] = value;
    return m;
  }
  if (tsw$full(m.table)) {
    if (m.table.gone > 0) {
      tsw$Map$_pack(m);
    }
    tsw$index(m.table);
  }
  tsw$enter(m.table, key, mark);
  m.held.push(value);
  return m;
}

function tsw$Map$delete<K, V>(m: tsw$Map<K, V>, key: Readonly<K>): boolean {
  const i = tsw$look<K>(m.table, key, tsw$hash(key));
  if (i < 0) {
    return false;
  }
  tsw$remove(m.table, i);
  tsw$forget(m.held, i, 1);
  if (tsw$sparse(m.table)) {
    tsw$Map$_pack(m);
    tsw$index(m.table);
  }
  return true;
}

function tsw$Map$clear<K, V>(m: tsw$Map<K, V>): void {
  m.table = tsw$cleared(m.table);
  m.held = [];
}

function tsw$Map$keys<K, V>(m: tsw$ReadonlyMap<K, V>): tsw$Keys<K> {
  m.table.walked = true;
  return { table: m.table, at: 0 };
}

function tsw$Map$values<K, V>(m: tsw$ReadonlyMap<K, V>): tsw$Values<K, V> {
  m.table.walked = true;
  return { table: m.table, at: 0, from: m };
}

function tsw$Map$entries<K, V>(m: tsw$ReadonlyMap<K, V>): tsw$Entries<K, V> {
  m.table.walked = true;
  return { table: m.table, at: 0, from: m };
}

function tsw$Map$groupBy<K, T>(xs: readonly T[], key: (value: T, index: i64) => K): tsw$Map<K, T[]> {
  const out = tsw$Map$_new<K, T[]>();
  for (let i = 0; i < xs.length; i++) {
    const x = tsw$at(xs, i);
    const k = key(x, i);
    const group = tsw$Map$get(out, k);
    if (group === null) {
      tsw$Map$set(out, k, [x]);
    } else {
      group.push(x);
    }
  }
  return out;
}

function tsw$Set$_new<K>(): tsw$Set<K> {
  return { table: tsw$table<K>(false) };
}

function tsw$Set$_from<K>(values: readonly K[]): tsw$Set<K> {
  const out = tsw$Set$_new<K>();
  for (const k of values) {
    tsw$Set$add(out, k);
  }
  return out;
}

function tsw$Set$_copy<K>(from: tsw$ReadonlySet<K>): tsw$Set<K> {
  return { table: tsw$copied(from.table) };
}

function tsw$Set$_out<K>(s: tsw$ReadonlySet<K>): readonly K[] {
  return s.table.gone === 0 ? s.table.keys : tsw$live(s.table.keys, s.table);
}

function tsw$Set$_in<K>(keys: readonly K[]): tsw$Set<K> | null {
  const out = tsw$Set$_from(keys);
  return tsw$Set$_size(out) === keys.length ? out : null;
}

function tsw$Set$_size<K>(s: tsw$ReadonlySet<K>): i64 {
  return s.table.marks.length - s.table.gone;
}

function tsw$Set$has<K>(s: tsw$ReadonlySet<K>, value: Readonly<K>): boolean {
  return tsw$look<K>(s.table, value, tsw$hash(value)) >= 0;
}

function tsw$Set$add<K>(s: tsw$Set<K>, value: K): tsw$Set<K> {
  const mark = tsw$hash(value);
  if (tsw$look<K>(s.table, value, mark) >= 0) {
    return s;
  }
  if (tsw$full(s.table)) {
    if (s.table.gone > 0) {
      s.table = tsw$packed(s.table);
    }
    tsw$index(s.table);
  }
  tsw$enter(s.table, value, mark);
  return s;
}

function tsw$Set$delete<K>(s: tsw$Set<K>, value: Readonly<K>): boolean {
  const i = tsw$look<K>(s.table, value, tsw$hash(value));
  if (i < 0) {
    return false;
  }
  tsw$remove(s.table, i);
  if (tsw$sparse(s.table)) {
    s.table = tsw$packed(s.table);
    tsw$index(s.table);
  }
  return true;
}

function tsw$Set$clear<K>(s: tsw$Set<K>): void {
  s.table = tsw$cleared(s.table);
}

function tsw$Set$values<K>(s: tsw$ReadonlySet<K>): tsw$Keys<K> {
  s.table.walked = true;
  return { table: s.table, at: 0 };
}

function tsw$Set$keys<K>(s: tsw$ReadonlySet<K>): tsw$Keys<K> {
  return tsw$Set$values(s);
}

function tsw$Set$entries<K>(s: tsw$ReadonlySet<K>): tsw$Twice<K> {
  s.table.walked = true;
  return { table: s.table, at: 0 };
}

function tsw$Set$union<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): tsw$Set<K> {
  const out = tsw$Set$_copy(s);
  const c = tsw$Set$values(other);
  while (tsw$step<K>(c)) {
    tsw$Set$add(out, tsw$Keys$_item(c));
  }
  return out;
}

function tsw$Set$intersection<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): tsw$Set<K> {
  const small = tsw$Set$_size(s) <= tsw$Set$_size(other);
  return tsw$chosen(small ? s : other, small ? other : s, true);
}

function tsw$Set$difference<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): tsw$Set<K> {
  return tsw$chosen(s, other, false);
}

function tsw$chosen<K>(from: tsw$ReadonlySet<K>, by: tsw$ReadonlySet<K>, there: boolean): tsw$Set<K> {
  const out = tsw$Set$_new<K>();
  const c = tsw$Set$values(from);
  while (tsw$step<K>(c)) {
    const k = tsw$Keys$_item(c);
    if (tsw$Set$has(by, k) === there) {
      tsw$Set$add(out, k);
    }
  }
  return out;
}

function tsw$Set$symmetricDifference<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): tsw$Set<K> {
  const out = tsw$Set$difference(s, other);
  const c = tsw$Set$values(other);
  while (tsw$step<K>(c)) {
    const k = tsw$Keys$_item(c);
    if (!tsw$Set$has(s, k)) {
      tsw$Set$add(out, k);
    }
  }
  return out;
}

function tsw$Set$isSubsetOf<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): boolean {
  if (tsw$Set$_size(s) > tsw$Set$_size(other)) {
    return false;
  }
  const c = tsw$Set$values(s);
  while (tsw$step<K>(c)) {
    if (!tsw$Set$has(other, tsw$Keys$_item(c))) {
      return false;
    }
  }
  return true;
}

function tsw$Set$isSupersetOf<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): boolean {
  return tsw$Set$isSubsetOf(other, s);
}

function tsw$Set$isDisjointFrom<K>(s: tsw$ReadonlySet<K>, other: tsw$ReadonlySet<K>): boolean {
  const small = tsw$Set$_size(s) <= tsw$Set$_size(other);
  const by = small ? other : s;
  const c = tsw$Set$values(small ? s : other);
  while (tsw$step<K>(c)) {
    if (tsw$Set$has(by, tsw$Keys$_item(c))) {
      return false;
    }
  }
  return true;
}
