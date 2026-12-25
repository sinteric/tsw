class NotFound extends Error {
  id: i64;
  constructor(id: i64) {
    super(`no item ${id}`);
    this.name = "NotFound";
    this.id = id;
  }
  twice(): i64 { return this.id * 2; }
}
class Deep extends NotFound {
  extra: string = "x";
  constructor(n: i64) { super(n + 1); this.extra = this.message + "!"; }
}
class Plain extends Error {}
class Named extends Error { name = "Named"; code: i64 = 7; }
function go(n: i64): i64 {
  if (n === 0) throw new NotFound(4);
  if (n === 1) throw new Deep(9);
  if (n === 2) throw new Plain("plain");
  if (n === 3) throw new Named("nm");
  if (n === 5) throw new Plain();
  return n;
}
export function f(n: i64): string {
  try { return `${go(n)}`; } catch (e) {
    if (e instanceof Deep) return `deep ${e.id} ${e.extra} ${e.twice()} ${e}`;
    if (e instanceof NotFound) return `nf ${e.id} ${e.twice()} ${e}`;
    if (e instanceof Named) return `named ${e.code} ${e}`;
    if (e instanceof Error) return `other ${e.name} ${e.message} ${e}`;
    return "none";
  }
}
export function re(n: i64): string {
  try { return `${go(n)}`; } catch (e) {
    if (e instanceof Deep) return "deep";
    throw e;
  }
}
export function direct(n: i64): i64 { return go(n); }
