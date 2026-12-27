const FIRST = ["Anna", "Émile", "Zoë", "Łukasz", "anna", "Björn", "Chloé", "김", "이", "박", "Åsa", "Renée"];
const LAST = ["Smith", "Müller", "García", "민준", "서연", "Nowak", "O'Neil", "de la Cruz"];

function names(n: i64, plain: boolean): string[] {
  const out: string[] = [];
  let seed = 7;
  for (let i = 0; i < n; i++) {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    const row = idiv(seed, 65536);
    if (plain) {
      out.push(`person ${row % 9973} ${i}`);
    } else {
      out.push(`${FIRST[row % 12] ?? ""} ${LAST[idiv(row, 12) % 8] ?? ""} ${i}`);
    }
  }
  return out;
}

function sum(xs: string[]): i64 {
  let total = 0;
  for (const [i, x] of xs.entries()) {
    total += (i % 7) * x.length;
  }
  return total;
}

export function made(n: i64): i64 {
  return sum(names(n, true));
}

export function madeWorld(n: i64): i64 {
  return sum(names(n, false));
}

export function byNumber(n: i64): i64 {
  return sum(names(n, true).toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0)));
}

export function byOrder(n: i64): i64 {
  return sum(names(n, true).toSorted((a, b) => a.localeCompare(b)));
}

export function byNumberWorld(n: i64): i64 {
  return sum(names(n, false).toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0)));
}

export function byOrderWorld(n: i64): i64 {
  return sum(names(n, false).toSorted((a, b) => a.localeCompare(b)));
}
