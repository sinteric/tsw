class Query<T> {
  #parts: string[] = [];
  #n = 0;
  constructor(private readonly seed: T) {}
  where(p: string): this { this.#parts.push(p); return this; }
  limit(n: i64): this { this.#n = n; return this; }
  both<K>(k: K, show: (k: K) => string): this { return this.where(show(k)); }
  text(): string { const me: this = this; return `${me.#parts.join("&")}:${this.#n}`; }
  first(): T { return this.seed; }
}
class Fault extends Error { code = 0; with(code: i64): this { this.code = code; return this; } }
export function run(n: i64): string {
  const q = new Query("s").where("a").limit(n).both(4, (k) => `${k}`);
  return `${q.text()} ${q.first()} ${new Fault("x").with(n).code}`;
}
