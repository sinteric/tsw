declare class Signal<T> { get(): T; }
declare function plain(v: string): i64;
declare function either(v: string | Signal<string>): i64;
declare function plainNum(v: i64): i64;
declare function eitherNum(v: i64 | string): i64;

export function today(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + plain("abc");
  }
  return x;
}

export function tagged(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + either("abc");
  }
  return x;
}

export function todayNum(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + plainNum(i);
  }
  return x;
}

export function taggedNum(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = x + eitherNum(i);
  }
  return x;
}
