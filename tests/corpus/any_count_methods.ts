interface Adds {
  add(...xs: i64[]): i64;
  label: string;
}
class Adder implements Adds {
  label = "c";
  total = 0;
  add(...xs: i64[]): i64 {
    for (const x of xs) this.total += x;
    return this.total;
  }
}
export function methodsInTypes(n: i64): string {
  const all: Adds[] = [
    new Adder(),
    { label: "p", add: (first = 7, ...more) => first + more.length },
    {
      label: "q",
      add(...xs) {
        return xs.length + n;
      },
    },
  ];
  return all
    .map((s) => `${s.label} ${s.add()} ${s.add(n)} ${s.add(n, 2, 3)} ${s.add(...[n, n])}`)
    .join(";");
}
