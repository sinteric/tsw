function tsw$Number$isNaN$number(x: number): boolean {
  return x !== x;
}

function tsw$Number$isNaN$whole<T>(x: T): boolean {
  return false;
}

function tsw$Number$isFinite$number(x: number): boolean {
  return x - x === 0;
}

function tsw$Number$isFinite$whole<T>(x: T): boolean {
  return true;
}

function tsw$Number$isInteger$number(x: number): boolean {
  return x - x === 0 && Math.trunc(x) === x;
}

function tsw$Number$isInteger$whole<T>(x: T): boolean {
  return true;
}

function tsw$Number$isSafeInteger$number(x: number): boolean {
  return tsw$Number$isInteger$number(x) && Math.abs(x) <= 9007199254740991;
}

function tsw$Number$isSafeInteger$whole(x: i64): boolean {
  return x >= -9007199254740991 && x <= 9007199254740991;
}

function tsw$Math$sign<T>(x: T): T {
  return x > 0 ? 1 : x < 0 ? -1 : x;
}

function tsw$Math$max$more<T>(first: T, more: readonly T[]): T {
  let most = first;
  for (let i = 0; i < more.length; i++) {
    most = Math.max(most, tsw$at(more, i));
  }
  return most;
}

function tsw$Math$max$only<T>(values: readonly T[]): T {
  return tsw$Math$max$more(values[0]!, values);
}

function tsw$Math$min$more<T>(first: T, more: readonly T[]): T {
  let least = first;
  for (let i = 0; i < more.length; i++) {
    least = Math.min(least, tsw$at(more, i));
  }
  return least;
}

function tsw$Math$min$only<T>(values: readonly T[]): T {
  return tsw$Math$min$more(values[0]!, values);
}
