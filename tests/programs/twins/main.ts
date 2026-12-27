import { area as squareArea, type Shape as Square, Box as SquareBox, LIMIT } from "./square.ts";
import * as circle from "./circle.ts";
import { area, Late, type Shape, first as last } from "./index.ts";
import { Map as Pairs, count } from "./lib/pairs.ts";

export { area as squared, scale as times, scale as again } from "./square.ts";
export * from "./lib/given.ts";

type Row = { id: i64; shape: Shape };

type Shown = { id: i64; area: i64; LIMIT: i64; START: i64 };

const START: i64 = 100;

const both = { area: LIMIT, START };

function scale(n: i64): i64 {
  return n * 10;
}

class Box {
  constructor(readonly n: i64) {}
  static of(n: i64): Box {
    return new Box(n + START);
  }
  show(): string {
    return `main ${this.n}`;
  }
}

export function areas(n: i64): i64[] {
  const a: Square = { side: n };
  const b: Shape = { r: n };
  const c: circle.Shape = b;
  return [squareArea(a), area(b), circle.area(c), scale(n), circle.twice(n), both.area, both.START];
}

export function boxes(n: i64): string {
  const all = [Box.of(n).show(), new SquareBox(n).show(), circle.Box.of(n).show()];
  return all.join(", ");
}

export function kinds(n: i64): string {
  const x: Box | SquareBox = n % 2 === 0 ? new Box(n) : new SquareBox(n);
  if (x instanceof SquareBox) {
    return `square ${x.show()}`;
  }
  return `own ${x.show()}`;
}

export function shadowed(area: i64): i64 {
  const LIMIT: i64 = 5;
  const squareArea = (circle: i64) => circle + LIMIT;
  function twice(n: i64): i64 {
    return n * 2 + circle.twice(n);
  }
  return squareArea(area) + twice(area) + circle.area({ r: area });
}

export function rows(n: i64): string {
  const all: Row[] = [{ id: n, shape: { r: n } }];
  const more: Shown[] = all.map(({ id, shape }) => ({ id, area: area(shape), LIMIT, START }));
  return JSON.stringify(more);
}

export function errors(n: i64): string {
  try {
    if (n > 2) {
      throw new Late("late");
    }
    return `${circle.fail(n)}`;
  } catch (e) {
    if (e instanceof Late) {
      return `main ${e.message}`;
    }
    if (e instanceof circle.Failed) {
      return `circle ${e.message}`;
    }
    throw e;
  }
}

export function pairs(n: i64): string {
  const own = new Pairs();
  own.set(n, n + 1);
  own.set(n, n + 2);
  const m = new Map<i64, i64>();
  m.set(n, 1);
  m.set(n, 2);
  return `${own.size()} ${m.size} ${count(n)}`;
}

export function lasts(n: i64): i64 {
  return last([n, n + 1, n + 2]) ?? 0;
}
