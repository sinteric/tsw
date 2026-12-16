type Todo = { id: i64; title: string; done: boolean; hours: i64 };

declare function rows(n: i64, build: (i: i64) => i64): void;
declare function onClick(row: i64, f: () => i64): void;
declare function paintRow(id: i64, title: string, done: boolean): i64;

export function view(n: i64): i64 {
  const items: Todo[] = [];
  for (let i = 0; i < n; i++) {
    items.push({ id: i, title: `task number ${i}`, done: i % 3 === 0, hours: i % 7 });
  }
  for (const it of items) {
    const id = it.id;
    onClick(id, () => id * 2);
  }
  rows(n, (i) => {
    const t = items[i];
    if (t === null) {
      return 0;
    }
    return paintRow(t.id, t.title, t.done);
  });
  return n;
}
