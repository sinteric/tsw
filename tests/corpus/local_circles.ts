type Node = { name: string; kids: Node[] };
export function tree(n: i64): string {
  const root: Node = { name: "r", kids: [{ name: "a", kids: [] }, { name: "b", kids: [{ name: "c", kids: [] }] }] };
  let seen = 0;
  const show = (x: Node): string => {
    seen += 1;
    return `${x.name}(${all(x.kids)})`;
  };
  const all = (xs: Node[]): string => xs.map((x) => show(x)).join(",");
  return `${show(root)} ${seen} ${n}`;
}
export function parse(n: i64): i64 {
  const text = `1+(2*${n > 9 ? 9 : n < 0 ? 0 : n})+3*(4+5)`;
  let at = 0;
  function sum(): i64 {
    let v = product();
    while (at < text.length && text[at] === "+") {
      at += 1;
      v += product();
    }
    return v;
  }
  function product(): i64 {
    let v = atom();
    while (at < text.length && text[at] === "*") {
      at += 1;
      v *= atom();
    }
    return v;
  }
  function atom(): i64 {
    if (text[at] === "(") {
      at += 1;
      const v = sum();
      at += 1;
      return v;
    }
    const c = parseI64(text[at] ?? "0") ?? 0;
    at += 1;
    return c;
  }
  return sum();
}
function make(limit: i64): (n: i64) => boolean {
  function even(k: i64): boolean {
    return k <= 0 ? k === 0 : odd(k - 1);
  }
  const odd = (k: i64): boolean => (k <= 0 ? false : k < limit && even(k - 1));
  return even;
}
export function made(n: i64): string {
  const f = make(5);
  const g = make(100);
  return `${f(n % 200)} ${g(n % 200)} ${f === f} ${f === g}`;
}
function counts(): { up: (n: i64) => i64; down: (n: i64) => i64 } {
  let calls = 0;
  const up = (n: i64): i64 => { calls += 1; return n <= 0 ? calls : down(n - 1); };
  const down = (n: i64): i64 => { calls += 100; return n <= 0 ? calls : up(n - 1); };
  return { up, down };
}
export function counted(n: i64): string {
  const { up, down } = counts();
  return `${up(n % 50)} ${down(3)} ${up(2)}`;
}
export function later(n: i64): i64 {
  const f = () => limit + g(1);
  const limit = n % 100;
  const g = (k: i64) => k + limit;
  return f();
}
