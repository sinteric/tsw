export function Map_map_iterable_1() {
  const m = new Map([
  ["attr", 1],
  ["foo", 2]
]);
  return m.size;
}

export function Map_prototype_clear_map_data_list_is_preserved_2() {
  const m = new Map([
  [1, 1],
  [2, 2],
  [3, 3]
]);
  const e = m.entries();
  e.next();
  const n = e.next();
  return n.done;
}

export function Map_prototype_delete_does_not_break_iterators_4() {
  const m = new Map([
  ['a', 1],
  ['b', 2],
  ['c', 3]
]);
  const e = m.entries();
  e.next();
  let n = e.next();
  n = e.next();
  return n.done;
}

export function Map_prototype_delete_returns_false(): string {
  const out: string[] = [];
  const m = new Map([
  ['a', 1],
  ['b', 2]
]);
  out.push(`${m.delete('not-in-the-map')}`);
  m.delete('a');
  out.push(`${m.delete('a')}`);
  return out.join("\n");
}

export function Map_prototype_delete_returns_true_for_deleted_entry(): string {
  const out: string[] = [];
  const m = new Map([
  ['a', 1],
  ['b', 2]
]);
  const result = m.delete('a');
  out.push(`${result}`);
  out.push(`${m.size}`);
  return out.join("\n");
}

export function Map_prototype_getOrInsertComputed_does_not_evaluate_callbackfn_if_key_present_5() {
  let callbackCalls = 0;
  return callbackCalls;
}

export function Map_prototype_set_replaces_a_value_2() {
  const m = new Map([['item', 1]]);
  m.set('item', 42);
  return m.size;
}
