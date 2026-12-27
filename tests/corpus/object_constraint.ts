type Store<S extends object> = { get(): S; set(next: Partial<S>): S };
function merge<S extends object>(a: S, b: Partial<S>): S { return { ...a, ...b }; }
function count<T extends object>(xs: T[]): i64 { return xs.length; }
export function a(n: i64): string { const s = merge({ n, name: "a" }, { name: "b" }); return `${s.n} ${s.name} ${count([s, s])}`; }
export function b(): string { return `${count([new Map<string, i64>()])} ${count([[1]])}`; }
