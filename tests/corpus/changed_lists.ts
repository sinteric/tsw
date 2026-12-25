function add(xs: i64[], n: i64): i64 {
  xs.push(n);
  return n;
}

function digits(xs: readonly i64[]): i64 {
  let s = 0;
  for (const x of xs) {
    s = s * 10 + x % 10;
  }
  return s;
}

export function spreadBeforePush(n: i64): i64 {
  const xs = [n, 2];
  return digits([...xs, add(xs, 5), ...xs]);
}

export function searchAfterPush(n: i64): i64 {
  const xs = [n, 2];
  const at = xs.indexOf(add(xs, 77));
  return at + (xs.includes(add(xs, 78)) ? 100 : 0);
}

export function sliceAfterPush(n: i64): i64 {
  const xs = [n, 2];
  return digits(xs.slice(0, add(xs, 3))) * 1000 + digits(xs.slice(-add(xs, 2)));
}

export function reduceFromPushed(n: i64): i64 {
  const xs = [n % 10, 2];
  return xs.reduce((s, x) => s * 10 + x, add(xs, 3));
}

export function pushWhileSorting(n: i64): i64 {
  const xs = [3, n, 2, 9, 4, 1];
  let k = 0;
  xs.sort((p, q) => {
    k += 1;
    if (k < 4) {
      xs.push(k);
    }
    return p - q;
  });
  return digits(xs.slice(0, 6));
}

export function pushInAssignment(n: i64): i64 {
  const xs = [n % 10, 2];
  xs[1] += add(xs, 3);
  xs[0] = add(xs, 4);
  return digits(xs);
}

export function pushWhileMapping(n: i64): i64 {
  const xs = [n, 2];
  const ys = xs.map((x) => {
    xs.push(x);
    return x * 2;
  });
  return digits(ys) * 100 + xs.length;
}

export function pushWhileWalking(n: i64): i64 {
  const xs = [n, 2, 7];
  let seen = 0;
  xs.forEach((x, i) => {
    seen += 1;
    if (i < 2) {
      add(xs, x);
    }
  });
  return seen * 100 + xs.filter((x) => add(xs, x) > 0).length;
}
