export * from "./list.ts";
export { text } from "./money.ts";

export function twice(n: i64): i64 {
  return n * 2;
}

export function labelled(n: i64): string {
  return `#${twice(n)}`;
}
