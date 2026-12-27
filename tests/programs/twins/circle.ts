import { scale as half } from "./square.ts";
import * as square from "./square.ts";

export { scale as twice, Box as Other } from "./square.ts";

export type Shape = { r: i64 };

const START: i64 = 1000;

export class Failed extends Error {}

export function area({ r }: Shape): i64 {
  return r * r * 3 + square.area({ side: r });
}

export class Box {
  #n: i64;
  static readonly made = "circle";
  private constructor(n: i64) {
    this.#n = n;
  }
  static of(n: i64): Box {
    return new Box(half(n) + START);
  }
  show(): string {
    return `${Box.made} ${this.#n}`;
  }
}

export function fail(n: i64): i64 {
  if (n % 2 === 0) {
    throw new Failed(`no ${n}`);
  }
  return n;
}
