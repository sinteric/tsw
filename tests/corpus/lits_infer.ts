type Kind = "open" | "done";
const START = "open";
function count(k: Kind, n: i64): i64 {
  return k === "open" ? n : n * 2;
}
export function f(n: i64): i64 {
  const k = "done";
  const s = "zz";
  const t = `${s}!`;
  return count(k, n) + count(START, n) + t.length + k.length;
}
export function g(n: i64): string {
  const k = "done";
  const ks: Kind[] = [k, "open"];
  return `${ks.length}` + k + (ks.includes(k) ? "y" : "n");
}

type Speed = "slow" | "fast" | "stop";

export function lastCaseFalls(n: i64): i64 {
  const s: Speed = n > 6 ? "fast" : n > 3 ? "slow" : "stop";
  let out = 1;
  switch (s) {
    case "slow":
      out = 2;
      break;
    case "stop":
      if (n < 0) {
        break;
      }
      out += 5;
      break;
    default:
      out = 9;
  }
  switch (s) {
    case "slow":
      out += 3;
      break;
    default:
  }
  switch (s) {
    case "fast":
    case "stop":
      out *= 10;
      break;
    case "slow":
      if (n === 5) {
        return -1;
      }
      out *= 20;
  }
  return out;
}
