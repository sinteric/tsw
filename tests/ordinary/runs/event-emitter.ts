type Cart = { items: string[]; total: i64 };

export function heard(n: i64): string {
  const store = new Store<Cart>({ items: [], total: 0 });
  const said: string[] = [];
  const stop = store.subscribe((next, previous) => {
    said.push(`${previous.total}>${next.total}`);
  });
  const count = (next: Cart): void => {
    said.push(`#${next.items.length}`);
  };
  const first = store.subscribe(count);
  store.subscribe(count);
  store.setState((s) => ({ items: [...s.items, "pen"], total: s.total + n }));
  store.setState((s) => s);
  store.setState((s) => ({ ...s }));
  stop();
  stop();
  first();
  store.setState((s) => ({ items: [], total: s.total * 2 }));
  return `${said.join(" ")} ${store.getState().total}`;
}

export function plain(n: i64): string {
  const store = new Store(n);
  let calls = 0;
  store.subscribe(() => {
    calls += 1;
  });
  store.setState((s) => s + 0);
  store.setState((s) => s % 5);
  store.setState((s) => s % 5);
  return `${store.getState()} ${calls}`;
}
