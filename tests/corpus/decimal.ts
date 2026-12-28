export function parsed(s: string): string {
  const p = parseDecimal(s);
  if (p === null) {
    return "none";
  }
  return p.toString();
}

export function joined(s: string, t: string): string {
  const a = parseDecimal(s);
  if (a === null) {
    return "none";
  }
  const b = parseDecimal(t);
  if (b === null) {
    return "none";
  }
  return `${a.add(b)} ${a.sub(b)} ${a.mul(b)} ${a.cmp(b)}`;
}

export function invoice(qty: i64, cents: i64): string {
  const price = toDecimal(cents).div(decimal("100"));
  const sub = price.mul(toDecimal(qty));
  const tax = sub.mul(decimal("0.1")).round(2);
  return `${sub} + ${tax} = ${sub.add(tax)}`;
}

export function share(total: i64, n: i64): string {
  return toDecimal(total).div(toDecimal(n)).toString();
}

export function rounded(n: i64, k: i64): string {
  return toDecimal(n).div(decimal("7")).round(k).toString();
}

export function compare(a: i64, b: i64): i64 {
  return toDecimal(a).div(decimal("3")).cmp(toDecimal(b).div(decimal("-3.5")));
}

export function order(a: i64, b: i64): boolean {
  const x = toDecimal(a).div(decimal("4"));
  const y = toDecimal(b).mul(decimal("0.25"));
  return x.lt(y) === !x.ge(y) && x.le(y) === !x.gt(y) && x.eq(y) === (x.cmp(y) === 0);
}

export function signs(n: i64): string {
  const x = toDecimal(n).div(decimal("-4"));
  const pad = decimal("0.00");
  return `${x.neg()} ${x.abs()} ${x.sub(x)} ${x.add(pad)} ${decimal("0").sub(x)}`;
}

export function fixed(n: i64): string {
  const x = toDecimal(n).div(decimal("8"));
  const pad = decimal("0.00");
  return `${x.toFixed(0)} ${x.toFixed(2)} ${x.neg().toFixed(3)} ${x.toFixed(28)} ${toDecimal(n).toFixed(2)} ${toDecimal(n).add(pad).toFixed(0)}`;
}

export function fixedTo(n: i64, k: i64): string {
  const x = toDecimal(n).div(decimal("8"));
  return `${x.toFixed(k % 2 === 0 ? 0 : 2)} ${x.toFixed(k)}`;
}

export function fixedAt(n: i64, k: i64): string {
  const x = toDecimal(n).div(decimal("8"));
  const p = places(k);
  if (p === null) {
    return `no ${k}`;
  }
  return `${p} ${x.toFixed(p)} ${x.neg().toFixed(p)}`;
}

export function money(cents: i64, qty: i64): string {
  const price = toDecimal(cents).div(decimal("100"));
  const total = price.mul(toDecimal(qty)).mul(decimal("1.075"));
  return `${price.toFixed(2)} x ${qty} = ${total.toFixed(2)} (${total.round(2)})`;
}

export function grow(n: i64): string {
  let x = decimal("1.1");
  for (let i = 0; i < n; i++) {
    x = x.mul(decimal("1.1"));
  }
  return x.toString();
}

export function halves(n: i64): string {
  const x = toDecimal(n).div(decimal("2")).round(0);
  const y = toDecimal(n).mul(decimal("0.005")).round(2);
  return `${x} ${y}`;
}

export function parsedAt(k: i64): string {
  const xs = [
    "12.50",
    "-0",
    "-0.00",
    "007",
    "1.",
    ".",
    "-",
    ".5",
    "+1",
    "1e3",
    "79228162514264337593543950335",
    "79228162514264337593543950336",
    "0.0000000000000000000000000001",
    "0.00000000000000000000000000001",
    "７",
    "12 ",
    "-12.345",
    "-7922816251426433759354395033.5",
  ];
  let out = "";
  for (const s of xs) {
    const p = parseDecimal(s);
    if (p === null) {
      out = `${out}|none`;
    } else {
      out = `${out}|${p}`;
    }
  }
  return `${out}#${xs[k] ?? "-"}`;
}
