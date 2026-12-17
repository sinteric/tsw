type Size = "small" | "large";

function nums(n: i64): i64[] {
  const xs: i64[] = [];
  for (let i = 0; i < n % 9; i++) {
    xs.push((n * (i + 3)) % 7);
  }
  return xs;
}

export function hasNum(n: i64, k: i64): boolean {
  return nums(n).includes(k % 7);
}

export function whereNum(n: i64, k: i64): i64 {
  return nums(n).indexOf(k % 7);
}

export function hasFloat(x: f64, y: f64): boolean {
  const xs: f64[] = [x, 0 / 0, -0, 1.5];
  return xs.includes(y) && xs.includes(0 / 0) && xs.includes(0);
}

export function whereNaN(x: f64): i64 {
  const xs: f64[] = [x, 0 / 0];
  return xs.indexOf(0 / 0) + xs.indexOf(x) * 10;
}

export function hasWord(n: i64): boolean {
  const words: string[] = ["a", "bb", `c${n % 3}`];
  return words.includes(`c${n % 5}`) || words.includes("zz");
}

export function hasSize(n: i64): i64 {
  const sizes: Size[] = ["small"];
  if (n % 2 === 0) {
    sizes.push("large");
  }
  return (sizes.includes("large") ? 1 : 0) + sizes.indexOf("small") * 10;
}

export function sliceSum(n: i64, a: i64, b: i64): i64 {
  const xs = nums(n);
  const ys = xs.slice(a % 12 - 6, b % 12 - 6);
  let s = ys.length * 1000;
  for (const y of ys) {
    s = s * 3 + y;
  }
  ys.push(5);
  return s + (xs.length - ys.length);
}

export function sliceFrom(n: i64, a: i64): i64 {
  const xs = nums(n);
  const ys = xs.slice(a % 20 - 10);
  const zs = xs.slice();
  zs.push(1);
  return ys.length * 100 + zs.length + (ys[0] ?? 9) * 1000;
}

export function sliceBig(n: i64): i64 {
  const xs = nums(n);
  return xs.slice(9007199254740991).length + xs.slice(-9007199254740991, 9007199254740991).length * 10;
}

export function reversed(n: i64): i64 {
  const xs = nums(n);
  const ys = xs.toReversed();
  const zs = xs.reverse();
  let s = 0;
  for (let i = 0; i < xs.length; i++) {
    s = s * 7 + (xs[i] ?? 0) + (ys[i] ?? 0) * 3 + (zs[i] ?? 0);
  }
  return s;
}

export function reverseWords(n: i64): string {
  const ws: string[] = ["x", `y${n % 4}`, "z"];
  return ws.reverse().join(",") + "|" + ws.toReversed().join(",");
}

export function rounded(x: f64): f64 {
  return Math.round(x) + Math.round(x * 0.5) * 3 + Math.round(-x / 3);
}

export function roundEdges(k: i64): f64 {
  const xs: f64[] = [0.49999999999999994, -0.5, 2.5, -2.5, -0.4, 0.5, 4503599627370495.5, -0];
  const x = xs[k % 8] ?? 0;
  return 1 / Math.round(x) + Math.round(x);
}
