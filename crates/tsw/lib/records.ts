type tsw$Record<K, V> = { table: tsw$Table<K>; held: V[] };

type tsw$Partial<K, V> = { table: tsw$Table<K>; held: V[] };

type tsw$Keyed<K, V> = { order: K[]; held: V[] };

function tsw$whole(s: string): i64 {
  const n = tsw$bytes(s);
  if (n === 0 || n > 10) {
    return -1;
  }
  let v = tsw$code(s, 0) - 48;
  if (v < 0 || v > 9 || (v === 0 && n > 1)) {
    return -1;
  }
  for (let i = 1; i < n; i++) {
    const c = tsw$code(s, i) - 48;
    if (c < 0 || c > 9) {
      return -1;
    }
    v = v * 10 + c;
  }
  return v < 4294967295 ? v : -1;
}

function tsw$ordered<K, T>(keys: readonly K[], xs: T[]): T[] {
  const front: { name: i64; at: i64 }[] = [];
  for (let i = 0; i < keys.length; i++) {
    const name = tsw$whole(`${tsw$at(keys, i)}`);
    if (name >= 0) {
      front.push({ name, at: i });
    }
  }
  if (front.length === 0) {
    return xs;
  }
  front.sort((a, b) => a.name - b.name);
  const out: T[] = [];
  for (const f of front) {
    out.push(tsw$at(xs, f.at));
  }
  for (let i = 0; i < keys.length; i++) {
    if (tsw$whole(`${tsw$at(keys, i)}`) < 0) {
      out.push(tsw$at(xs, i));
    }
  }
  return out;
}

function tsw$pairs<K, V>(keys: readonly K[], values: readonly V[]): [K, V][] {
  const out: [K, V][] = [];
  for (let i = 0; i < keys.length; i++) {
    out.push([tsw$at(keys, i), tsw$at(values, i)]);
  }
  return out;
}

function tsw$Record$_with<K, V>(m: tsw$Map<K, V>, keys: readonly K[], values: readonly V[]): tsw$Map<K, V> {
  for (let i = 0; i < keys.length; i++) {
    tsw$Map$set(m, tsw$at(keys, i), tsw$at(values, i));
  }
  return m;
}

function tsw$Record$_over<K, V>(m: tsw$Map<K, V>, from: tsw$ReadonlyMap<K, V>): tsw$Map<K, V> {
  return tsw$Record$_with(m, tsw$Record$keys(from), tsw$Record$values(from));
}

function tsw$Record$_all<K, V>(m: tsw$Map<K, V>, from: tsw$Keyed<K, V>): tsw$Map<K, V> {
  return tsw$Record$_with(m, from.order, tsw$Keyed$values(from));
}

function tsw$Record$keys<K, V>(m: tsw$ReadonlyMap<K, V>): K[] {
  const keys = tsw$live(m.table.keys, m.table);
  return tsw$ordered(keys, keys);
}

function tsw$Record$values<K, V>(m: tsw$ReadonlyMap<K, V>): V[] {
  return tsw$ordered(tsw$live(m.table.keys, m.table), tsw$live(m.held, m.table));
}

function tsw$Record$entries<K, V>(m: tsw$ReadonlyMap<K, V>): [K, V][] {
  return tsw$pairs(tsw$Record$keys(m), tsw$Record$values(m));
}

function tsw$Record$_out<K, V>(m: tsw$ReadonlyMap<K, V>): [readonly K[], readonly V[]] {
  return [tsw$Record$keys(m), tsw$Record$values(m)];
}

function tsw$Record$_in<K, V>(keys: readonly K[], held: readonly V[]): tsw$Map<K, V> | null {
  return tsw$Map$_in(keys, held);
}

function tsw$Keyed$_out<K, V>(r: tsw$Keyed<K, V>): [readonly K[], readonly V[]] {
  return [r.order, tsw$Keyed$values(r)];
}

function tsw$Keyed$_in<K, V>(keys: readonly K[], held: readonly V[]): tsw$Keyed<K, V> | null {
  const seen = tsw$Set$_from(keys);
  return tsw$Set$_size(seen) === keys.length ? tsw$Keyed$_from(keys.slice(), held) : null;
}

function tsw$Keyed$_from<K, V>(keys: K[], values: readonly V[]): tsw$Keyed<K, V> {
  const held: V[] = [];
  tsw$resize(held, values.length);
  tsw$forget(held, 0, values.length);
  for (let i = 0; i < keys.length; i++) {
    held[tsw$rank(tsw$at(keys, i))] = tsw$at(values, i);
  }
  return { order: tsw$ordered(keys, keys), held };
}

function tsw$Keyed$_whole<K, V>(m: tsw$ReadonlyMap<K, V>, count: i64): tsw$Keyed<K, V> {
  assert(tsw$Map$_size(m) === count);
  return tsw$Keyed$_from(tsw$Record$keys(m), tsw$Record$values(m));
}

function tsw$Keyed$_copy<K, V>(from: tsw$Keyed<K, V>): tsw$Keyed<K, V> {
  return { order: from.order.slice(), held: from.held.slice() };
}

function tsw$Keyed$_set<K, V>(r: tsw$Keyed<K, V>, key: K, value: V): tsw$Keyed<K, V> {
  r.held[tsw$rank(key)] = value;
  return r;
}

function tsw$Keyed$_with<K, V>(r: tsw$Keyed<K, V>, keys: readonly K[], values: readonly V[]): tsw$Keyed<K, V> {
  for (let i = 0; i < keys.length; i++) {
    r.held[tsw$rank(tsw$at(keys, i))] = tsw$at(values, i);
  }
  return r;
}

function tsw$Keyed$_over<K, V>(r: tsw$Keyed<K, V>, from: tsw$Keyed<K, V>): tsw$Keyed<K, V> {
  r.held = from.held.slice();
  return r;
}

function tsw$Keyed$_some<K, V>(r: tsw$Keyed<K, V>, from: tsw$ReadonlyMap<K, V>): tsw$Keyed<K, V> {
  return tsw$Keyed$_with(r, tsw$Record$keys(from), tsw$Record$values(from));
}

function tsw$Keyed$keys<K, V>(r: tsw$Keyed<K, V>): K[] {
  return r.order.slice();
}

function tsw$Keyed$values<K, V>(r: tsw$Keyed<K, V>): V[] {
  const out: V[] = [];
  for (const k of r.order) {
    out.push(tsw$at(r.held, tsw$rank(k)));
  }
  return out;
}

function tsw$Keyed$entries<K, V>(r: tsw$Keyed<K, V>): [K, V][] {
  return tsw$pairs(r.order, tsw$Keyed$values(r));
}

function tsw$texts<K>(keys: readonly K[]): string[] {
  const out: string[] = [];
  for (const k of keys) {
    out.push(`${k}`);
  }
  return out;
}

function tsw$Record$keys$text<K, V>(m: tsw$ReadonlyMap<K, V>): string[] {
  return tsw$texts(tsw$Record$keys(m));
}

function tsw$Record$entries$text<K, V>(m: tsw$ReadonlyMap<K, V>): [string, V][] {
  return tsw$pairs(tsw$Record$keys$text(m), tsw$Record$values(m));
}

function tsw$Keyed$keys$text<K, V>(r: tsw$Keyed<K, V>): string[] {
  return tsw$texts(r.order);
}

function tsw$Keyed$entries$text<K, V>(r: tsw$Keyed<K, V>): [string, V][] {
  return tsw$pairs(tsw$texts(r.order), tsw$Keyed$values(r));
}
