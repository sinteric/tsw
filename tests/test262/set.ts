export function Set_prototype_add_will_not_add_duplicate_entry_initial_iterable(): string {
  const out: string[] = [];
  const s = new Set([1]);
  out.push(`${s.size}`);
  s.add(1);
  out.push(`${s.size}`);
  return out.join("\n");
}

export function Set_prototype_add_will_not_add_duplicate_entry_normalizes_zero(): string {
  const out: string[] = [];
  const s = new Set([-0]);
  out.push(`${s.size}`);
  s.add(-0);
  out.push(`${s.size}`);
  s.add(0);
  out.push(`${s.size}`);
  return out.join("\n");
}

export function Set_prototype_clear_clears_all_contents_from_iterable_1() {
  const s = new Set([1, 2, 3]);
  return s.size;
}

export function Set_prototype_clear_clears_all_contents_from_iterable_3() {
  const s = new Set([1, 2, 3]);
  return s.has(1);
}

export function Set_prototype_clear_clears_all_contents_from_iterable_4() {
  const s = new Set([1, 2, 3]);
  return s.has(2);
}

export function Set_prototype_clear_clears_all_contents_from_iterable_5() {
  const s = new Set([1, 2, 3]);
  return s.has(3);
}

export function Set_prototype_delete_delete_entry_initial_iterable(): string {
  const out: string[] = [];
  const s = new Set([1]);
  out.push(`${s.size}`);
  const result = s.delete(1);
  out.push(`${s.size}`);
  out.push(`${result}`);
  return out.join("\n");
}

export function Set_prototype_delete_delete_entry_normalizes_zero_1() {
  const s = new Set([-0]);
  return s.size;
}

export function Set_prototype_difference_subclass_receiver_methods_4() {
  let sizeCount = 0;
  return sizeCount;
}

export function Set_prototype_difference_subclass_receiver_methods_5() {
  let hasCount = 0;
  return hasCount;
}

export function Set_prototype_difference_subclass_receiver_methods_6() {
  let keysCount = 0;
  return keysCount;
}

export function Set_prototype_forEach_throws_when_callback_throws(): string {
  const out: string[] = [];
  const s = new Set([1]);
  let counter = 0;
  try { s.forEach(() => {
    counter++;
    throw new Error();
  }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${counter}`);
  return out.join("\n");
}

export function Set_prototype_isDisjointFrom_compares_itself(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  out.push(`${s1.isDisjointFrom(s1)}`);
  return out.join("\n");
}

export function Set_prototype_isDisjointFrom_compares_same_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([1, 2]);
  out.push(`${s1.isDisjointFrom(s2)}`);
  return out.join("\n");
}

export function Set_prototype_isDisjointFrom_compares_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([2, 3]);
  out.push(`${s1.isDisjointFrom(s2)}`);
  const s3 = new Set([3]);
  out.push(`${s1.isDisjointFrom(s3)}`);
  return out.join("\n");
}

export function Set_prototype_isSubsetOf_compares_itself(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  out.push(`${s1.isSubsetOf(s1)}`);
  return out.join("\n");
}

export function Set_prototype_isSubsetOf_compares_same_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([1, 2]);
  out.push(`${s1.isSubsetOf(s2)}`);
  return out.join("\n");
}

export function Set_prototype_isSubsetOf_compares_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([2, 3]);
  out.push(`${s1.isSubsetOf(s2)}`);
  const s3 = new Set([1, 2, 3]);
  out.push(`${s1.isSubsetOf(s3)}`);
  return out.join("\n");
}

export function Set_prototype_isSupersetOf_compares_itself(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  out.push(`${s1.isSupersetOf(s1)}`);
  return out.join("\n");
}

export function Set_prototype_isSupersetOf_compares_same_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([1, 2]);
  out.push(`${s1.isSupersetOf(s2)}`);
  return out.join("\n");
}

export function Set_prototype_isSupersetOf_compares_sets(): string {
  const out: string[] = [];
  const s1 = new Set([1, 2]);
  const s2 = new Set([2, 3]);
  out.push(`${s1.isSupersetOf(s2)}`);
  const s3 = new Set([1]);
  out.push(`${s1.isSupersetOf(s3)}`);
  return out.join("\n");
}

export function Set_set_iterable(): string {
  const out: string[] = [];
  const s = new Set([1, 2]);
  out.push(`${s.size}`);
  return out.join("\n");
}
