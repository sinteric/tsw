export function base(x: number, radix: i64): string {
  return `${x.toString(radix)} ${(x / 7).toString(radix)} ${(-x * 1e17).toString(radix)}`;
}

export function wholeBase(n: i64, radix: i64): string {
  return n.toString(radix);
}

export function bases(n: i64): string {
  const small = toU8(n & 255);
  const wide = toU64(n & 0x7fffffffffffffff) * 2 + 1;
  return `${n.toString()} ${n.toString(16)} ${n.toString(2)} ${n.toString(36)} ${small.toString(16)} ${wide.toString()} ${wide.toString(36)} ${wide.toString(7)}`;
}

export function everyBase(x: number): string {
  const out: string[] = [];
  for (let radix = 2; radix <= 36; radix++) {
    out.push(x.toString(radix));
    out.push((0.1 * radix).toString(radix));
    out.push((1 / 3 + radix).toString(radix));
  }
  return out.join(" ");
}

export function digits(x: number, count: i64): string {
  return `${x.toPrecision(count)} ${(x / 3).toPrecision(count)} ${(x * 1e-9).toPrecision(count)} ${(x * 1e25).toPrecision(count)}`;
}

export function scientific(x: number, count: i64): string {
  return `${x.toExponential(count)} ${(x / 3).toExponential(count)} ${(x * 1e-9).toExponential(count)} ${(x * 1e25).toExponential(count)}`;
}

export function shortest(x: number): string {
  return `${x.toExponential()} ${(x / 3).toExponential()} ${(x * 1e-9).toExponential()} ${(x * 1e25).toExponential()} ${x.toString()}`;
}

export function wholeDigits(n: i64): string {
  const near = n % 1000000000;
  return `${n.toExponential()} ${near.toExponential(2)} ${near.toPrecision(4)} ${near.toPrecision(12)}`;
}

export function singles(x: number): string {
  const y = toF32(x / 3);
  return `${y.toString()} ${y.toString(16)} ${y.toExponential()} ${y.toExponential(5)} ${y.toPrecision(9)}`;
}

export function halves(): string {
  const xs = [0.5, 1.5, 2.5, 0.25, 0.125, 1.25, 9.5, 99.5, 0.95, 1e21, 123456, 1e-7, 5e-324, 1.7976931348623157e308];
  return xs
    .map((x) => `${x.toPrecision(1)} ${x.toPrecision(2)} ${x.toPrecision(100)} ${x.toExponential(0)} ${x.toExponential(100)} ${x.toString(2)}`)
    .join("\n");
}

export function kinds(yes: boolean, n: i64): string {
  const side: "left" | "right" = n > 0 ? "right" : "left";
  const text = "a".toString();
  return yes.toString() + side.toString() + text + ((n > 0 ? 1.5 : null)?.toString(2) ?? "none");
}

export function spread(seed: i64): string {
  const out: string[] = [];
  let left = seed & 0xffffff;
  for (let i = 0; i < 40; i++) {
    left = (left * 1103515245 + 12345) & 0x7fffffff;
    const x = (left / 2147483648 - 0.5) * 2 ** ((left % 201) - 100);
    out.push(x.toString(2 + (left % 35)));
    out.push(x.toPrecision(1 + (left % 40)));
    out.push(x.toExponential(left % 30));
    out.push(x.toExponential());
  }
  return out.join(" ");
}
