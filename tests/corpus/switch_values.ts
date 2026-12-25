export function name(n: i64): string {
  switch (n) {
    case 0:
      return "zero";
    case 1:
    case 2:
      return "few";
    default:
      return "many";
  }
}

export function word(s: string): i64 {
  let r = 0;
  switch (s) {
    case "a":
      r = 1;
      break;
    case "bb":
      r = 2;
      break;
  }
  return r;
}

export function band(n: f64): string {
  switch (true) {
    case n < 0:
      return "neg";
    case n === 0:
      return "zero";
    case n > 100:
      return "big";
    default:
      return "pos";
  }
}

export function maybe(n: i64): string {
  const x = n > 3 ? null : `v${n}`;
  switch (x) {
    case null:
      return "none";
    case "v1":
      return "one";
    default:
      return x;
  }
}

export function flag(b: boolean): string {
  switch (b) {
    case true:
      return "yes";
    case false:
      return "no";
    default:
      return "never";
  }
}

const LIMIT = 3;
export function limit(n: i64): string {
  switch (n % 5) {
    case LIMIT:
      return "limit";
    case LIMIT - 1: {
      const near = "near";
      return near;
    }
  }
  return "far";
}

export function plus(count = 5, name = "x"): string {
  return `${name}${count}`;
}

export function looped(n: i64): i64 {
  let s = 0;
  for (let i = 0; i < 6; i++) {
    switch (i) {
      case 1:
        continue;
      case 4:
        break;
      default:
        s += i;
    }
    s += 10;
  }
  return s;
}

export function dup(n: i64): i64 {
  switch (n) {
    case 1:
      return 10;
    case 1:
      return 20;
    case 2:
      break;
    default:
      return 30;
  }
  return 40;
}
export function calls(n: i64): string {
  const log: string[] = [];
  const f = (s: string, v: i64): i64 => {
    log.push(s);
    return v;
  };
  switch (f("on", n)) {
    case f("a", 1):
      log.push("A");
      break;
    case f("b", 2):
    case f("c", 3):
      log.push("BC");
      break;
    case f("d", 4):
      log.push("D");
  }
  return log.join(" ");
}
export function changing(n: i64): string {
  let x = n;
  const bump = (): i64 => {
    x++;
    return 100;
  };
  switch (x) {
    case bump():
      return "bump";
    case n:
      return "same";
    default:
      return "other";
  }
}
type Size = "s" | "m" | "l";
export function sizes(n: i64): string {
  const s: Size | null = n > 10 ? null : n > 5 ? "l" : n > 2 ? "m" : "s";
  switch (s) {
    case "s":
      return "small";
    case null:
      return "none";
    default: {
      const big: "m" | "l" = s;
      return big;
    }
  }
}
export function inLoop(n: i64): i64 {
  let total = 0;
  for (let i = 0; i < 5; i++) {
    let j = 0;
    do {
      j++;
      switch (i + j) {
        case 3:
          continue;
        case 5:
          break;
        case 7:
          break;
      }
      total += i * j;
    } while (j < n && j < 9);
    total += 100;
  }
  return total;
}
export function narrowedAfter(n: i64): string {
  let s: string | null = n > 1 ? "x" : null;
  switch (s) {
    case null:
      s = "was null";
      break;
    case "x":
      break;
  }
  return s;
}
export function num(x: f64): string {
  switch (x) {
    case 0:
      return "zero";
    case 1.5:
      return "one and a half";
  }
  return "other";
}
export function both(b: boolean): string {
  switch (b) {
    case true:
      return "y";
    case false:
      return "n";
  }
}
export function all(n: i64): string {
  const s: Size | null = n > 10 ? null : n > 5 ? "l" : n > 2 ? "m" : "s";
  switch (s) {
    case "s":
    case "l":
      return "small or large";
    case null:
      return "none";
    case "m":
      return "medium";
  }
}

export function ifs(n: i64): string {
  const x = n > 3 ? null : `v${n}`;
  if (x === null) return "none";
  if (x === "v1") return "one";
  return x;
}
export function nullCase(n: i64): string {
  const x = n > 3 ? null : `v${n}`;
  switch (x) {
    case null:
      return "none";
    default:
      return x;
  }
}
