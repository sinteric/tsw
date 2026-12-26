type Row = { id: i64; tags: string[] };

declare function loadNum(n: i64): Promise<i64>;

export function pairs(n: i64, stop: i64): string {
  let out = "";
  outer: for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (j === i + 1) {
        continue outer;
      }
      if (i * j > stop) {
        break outer;
      }
      out += `${i}${j} `;
    }
    out += "| ";
  }
  return out;
}

export function whiles(n: i64): i64 {
  let left = n > 40 ? 40 : n;
  let seen = 0;
  again: while (left > 0) {
    left -= 1;
    let k = 0;
    do {
      k += 1;
      seen += k;
      if (k === 3) {
        continue again;
      }
      if (seen > 90) {
        break again;
      }
    } while (k < left);
    seen += 100;
  }
  return seen * 100 + left;
}

export function doubled(n: i64): i64 {
  let turns = 0;
  round: do {
    turns += 1;
    for (const c of "abc") {
      if (c === "b" && turns < 3) {
        continue round;
      }
      if (turns > n) {
        break round;
      }
    }
    turns += 10;
  } while (turns < 30);
  return turns;
}

export function blocks(n: i64): string {
  let out = "";
  part: {
    if (n < 0) {
      break part;
    }
    out += "a";
    inner: {
      if (n % 2 === 0) {
        break inner;
      }
      if (n % 3 === 0) {
        break part;
      }
      out += "b";
    }
    out += "c";
  }
  only: if (n > 5) {
    if (n > 8) {
      break only;
    }
    out += "d";
  }
  return `${out}.`;
}

export function rows(n: i64): string {
  const all: Row[] = [
    { id: 1, tags: ["x", "y"] },
    { id: 2, tags: ["y", "z", "x"] },
    { id: 3, tags: [] },
    { id: 4, tags: ["w"] },
  ];
  const found: string[] = [];
  next: for (const { id, tags } of all) {
    for (const tag of tags) {
      switch (tag) {
        case "x":
          continue next;
        case "w":
          break next;
        case "z":
          found.push(`z${id}`);
          break;
        default:
          found.push(tag);
      }
      if (id === n) {
        break next;
      }
    }
    found.push(`${id}`);
  }
  return found.join();
}

export function keys(n: i64): string {
  const counts = new Map<string, i64[]>([["a", [1, 2]], ["b", [3, 4, 5]], ["c", [n]]]);
  let out = "";
  walk: for (const [name, all] of counts) {
    for (const k of all) {
      if (k === 2) {
        continue walk;
      }
      if (k === n) {
        out += "!";
        break walk;
      }
      out += `${name}${k}`;
    }
  }
  return out;
}

export function through(n: i64): string {
  let out = "";
  outer: for (let i = 0; i < 4; i++) {
    for (const way of ["skip", "stop", "plain", "back"]) {
      try {
        if (way === "skip" && i === 0) {
          continue outer;
        }
        if (way === "stop" && i === n) {
          break outer;
        }
        if (way === "plain") {
          continue;
        }
        if (way === "back" && i === 2) {
          return `${out}<`;
        }
        if (i === 1 && way === "stop") {
          throw new Error("mid");
        }
      } catch (e) {
        out += "e";
        continue outer;
      } finally {
        out += `${i}${way.slice(0, 2)} `;
      }
    }
    out += "; ";
  }
  return `${out}>`;
}

export function known(name: string | null, n: i64): i64 {
  let size = 0;
  look: for (let i = 0; i < 3; i++) {
    while (true) {
      if (name === null) {
        break look;
      }
      size += name.length;
      if (size > n) {
        continue look;
      }
    }
  }
  return name === null ? -1 : name.length + size;
}

export function several(n: i64): i64 {
  let sum = 0;
  one: two: for (let i = 0; i < 9; i++) {
    for (let j = 0; ; j++) {
      if (j > i) {
        continue one;
      }
      if (i + j > n) {
        break two;
      }
      sum += i * j;
    }
  }
  return sum;
}

export function chosen(kind: string, n: i64): i64 {
  pick: switch (kind) {
    case "a":
      for (let i = 0; i < 5; i++) {
        if (i === n) {
          break pick;
        }
      }
      return 1;
    default:
      return 2;
  }
  return 3;
}

export function inside(n: i64): string {
  return [1, 2, 3, 4]
    .map((x) => {
      let sum = 0;
      outer: for (let i = 0; i < x; i++) {
        for (let j = 0; j < x; j++) {
          if (j === n) {
            continue outer;
          }
          if (i > n) {
            break outer;
          }
          sum += i + j;
        }
      }
      return sum;
    })
    .join();
}

export async function waits(n: i64): Promise<string> {
  let out = "";
  outer: for (let i = 0; i < 4; i++) {
    let j = 0;
    while ((await loadNum(j)) >= 0) {
      j += 1;
      if (j === i) {
        continue outer;
      }
      if (j > n + 1) {
        out += "stop";
        break outer;
      }
      part: {
        if ((await loadNum(i)) % 2 === 0) {
          break part;
        }
        out += "odd ";
      }
      out += `${i}${j} `;
    }
  }
  return out;
}
