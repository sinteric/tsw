type tsw$Call = {
  at: i64;
  code: i32;
  passes: boolean;
  asked: i64;
  ready: boolean;
  by: tsw$Call | null;
  child: tsw$Call | null;
  group: tsw$Together | null;
  error: Error | null;
};

type tsw$Queue = {
  next: tsw$Call[];
  first: i64;
  asked: tsw$Call[];
  count: i64;
};

type tsw$Together = {
  calls: tsw$Call[];
  left: i64;
  by: tsw$Call | null;
  error: Error | null;
  queue: tsw$Queue;
  outer: boolean;
};

function tsw$opened(): tsw$Together {
  const before = tsw$queue();
  const queue: tsw$Queue = before ?? { next: [], first: 0, asked: [], count: 0 };
  tsw$queued(queue);
  return { calls: [], left: 0, by: null, error: null, queue, outer: before === null };
}

function tsw$innermost(c: tsw$Call): tsw$Call {
  let at = c;
  while (at.passes && at.child !== null) {
    at = at.child;
  }
  return at;
}

function tsw$begun(g: tsw$Together, c: tsw$Call): void {
  const own = tsw$innermost(c);
  if (own.passes && own.at < 0 && own.error !== null) {
    throw own.error;
  }
  c.group = g;
  g.calls.push(c);
}

function tsw$broke(g: tsw$Together, e: Error): void {
  g.error = e;
}

function tsw$attached(q: tsw$Queue, c: tsw$Call): void {
  const own = tsw$innermost(c);
  if (own.at < 0 || own.ready) {
    q.next.push(own);
  }
}

function tsw$moves(q: tsw$Queue, c: tsw$Call): void {
  if (c.passes) {
    c.ready = true;
  } else {
    q.next.push(c);
  }
}

function tsw$asks(c: tsw$Call): void {
  const q = tsw$queue();
  if (q !== null) {
    q.count += 1;
    c.asked = q.count;
    tsw$answer(q.count);
  }
}

function tsw$asked(c: tsw$Call, ready: boolean): boolean {
  const q = tsw$queue();
  if (q === null) {
    return !ready;
  }
  if (ready) {
    tsw$moves(q, c);
  } else {
    q.asked.push(c);
  }
  return true;
}

function tsw$called(c: tsw$Call, child: tsw$Call): boolean {
  const q = tsw$queue();
  if (q === null) {
    return child.at >= 0;
  }
  child.by = c;
  c.child = child;
  if (!c.passes) {
    tsw$attached(q, child);
  }
  return true;
}

function tsw$goes(q: tsw$Queue, c: tsw$Call): void {
  if (c.at >= 0) {
    tsw$answer(c.asked);
    tsw$wake(c);
    if (c.at >= 0) {
      return;
    }
    if (!c.passes) {
      q.next.push(c);
      return;
    }
  }
  let ended = c;
  while (true) {
    const g = ended.group;
    if (g !== null) {
      g.error ??= ended.error;
      g.left -= 1;
      if (g.left === 0 && g.by !== null) {
        q.next.push(g.by);
      }
      return;
    }
    const by = ended.by;
    if (by === null) {
      return;
    }
    tsw$wake(by);
    if (by.at >= 0) {
      return;
    }
    if (!by.passes) {
      q.next.push(by);
      return;
    }
    ended = by;
  }
}

function tsw$drained(g: tsw$Together): boolean {
  const q = g.queue;
  while (q.first < q.next.length) {
    const c = tsw$at(q.next, q.first);
    q.first += 1;
    tsw$goes(q, c);
  }
  q.next = [];
  q.first = 0;
  tsw$queued(null);
  tsw$answer(0);
  return g.left > 0;
}

function tsw$waits(g: tsw$Together, owner: tsw$Call): boolean {
  g.left = g.calls.length;
  for (const c of g.calls) {
    tsw$attached(g.queue, c);
  }
  if (g.outer) {
    return tsw$drained(g);
  }
  g.by = owner;
  if (g.left === 0) {
    tsw$moves(g.queue, owner);
  }
  return true;
}

function tsw$again(g: tsw$Together): boolean {
  if (!g.outer) {
    return false;
  }
  const q = g.queue;
  const n = tsw$answered();
  const i = q.asked.findIndex((c) => c.asked === n);
  assert(i >= 0);
  const c = tsw$at(q.asked, i);
  const last = q.asked.pop();
  if (last !== null && last.asked !== n) {
    q.asked[i] = last;
  }
  tsw$queued(q);
  q.next.push(c);
  return tsw$drained(g);
}

function tsw$ended(g: tsw$Together): void {
  if (g.error !== null) {
    throw g.error;
  }
}

function tsw$Promise$all<T, R>(
  xs: readonly T[],
  f: (x: T, i: i64) => Promise<R>,
): tsw$Together {
  const g = tsw$opened();
  try {
    const n = xs.length;
    for (let i = 0; i < n && i < xs.length; i++) {
      tsw$begun(g, tsw$begin(f(tsw$at(xs, i), i)));
    }
  } catch (e) {
    if (e instanceof Error) {
      tsw$broke(g, e);
    }
  }
  return g;
}

function tsw$Promise$_given<R>(g: tsw$Together): R[] {
  const all: R[] = [];
  for (const c of g.calls) {
    all.push(tsw$gave<R>(c));
  }
  return all;
}

function tsw$begunAt(g: tsw$Together, i: i64): tsw$Call {
  return tsw$at(g.calls, i);
}
