type User = { name: string; age: i64 | null; tags: string[] };
export function called(n: i64): string {
  const texts = [n, 2].map(String);
  const some = [n, 0, 1.5].map(String);
  const yes = [n, 0].map(Boolean);
  const u: User = { name: "a", age: n > 1 ? n : null, tags: [] };
  const known = Boolean(u.age !== null && u.age > 2);
  const here = [u, null].map(Boolean);
  const flags = [true, false].map(String).join("|");
  return `${texts.join()} ${some.join()} ${yes.join()} ${known} ${here.join()} ${flags} ${["x", ""].map(Boolean).join()} ${Boolean(u.name)}`;
}
function shown<T extends string | number>(xs: T[]): string { return xs.map(String).join(); }
export function sent(n: i64): string { return shown([n]) + shown(["a"]); }
