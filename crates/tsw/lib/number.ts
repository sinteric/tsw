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

function tsw$digit(value: i64): u8 {
  return toU8(value < 10 ? 48 + value : 87 + value);
}

function tsw$Number$toString$whole(x: i64, radix: i64): string {
  assert(radix >= 2 && radix <= 36);
  const out: u8[] = [];
  let left = x;
  do {
    out.push(tsw$digit(Math.abs(left % radix)));
    left = idiv(left, radix);
  } while (left !== 0);
  if (x < 0) {
    out.push(45);
  }
  return tsw$written(out.reverse());
}

function tsw$Number$toString$unsigned(x: u64, radix: i64): string {
  if (x <= 9223372036854775807) {
    return tsw$Number$toString$whole(toI64(x), radix);
  }
  assert(radix >= 2 && radix <= 36);
  const by = toU64(radix);
  const front = tsw$Number$toString$whole(toI64(idiv(x, by)), radix);
  return front + tsw$Number$toString$whole(toI64(x % by), radix);
}

function tsw$fronted(whole: number, radix: number): string {
  const by = toI64(radix);
  if (whole < 9007199254740992) {
    return tsw$Number$toString$whole(toI64(whole), by);
  }
  const out: u8[] = [];
  const [limbs] = tsw$limbs(whole);
  let top = limbs.length;
  while (top > 0) {
    let rest: i64 = 0;
    for (let i = top - 1; i >= 0; i--) {
      const all = rest * 1000000000 + tsw$at(limbs, i);
      limbs[i] = idiv(all, by);
      rest = all % by;
    }
    out.push(tsw$digit(rest));
    while (top > 0 && tsw$at(limbs, top - 1) === 0) {
      top -= 1;
    }
  }
  return tsw$written(out.reverse());
}

function tsw$fraction(whole: number, part: number, ulp: number, radix: number): string {
  const digits: u8[] = [46];
  let left = part;
  let near = ulp;
  let up = false;
  while (left >= near && !up) {
    left *= radix;
    near *= radix;
    const digit = Math.trunc(left);
    left -= digit;
    digits.push(tsw$digit(toI64(digit)));
    up = (left > 0.5 || (left === 0.5 && digit % 2 === 1)) && left + near > 1;
  }
  if (up) {
    const most = tsw$digit(toI64(radix) - 1);
    while (digits.at(-1) === most) {
      digits.pop();
    }
    const last = digits.length - 1;
    if (last > 0) {
      const digit = tsw$at(digits, last);
      digits[last] = digit === 57 ? 97 : digit + 1;
    }
  }
  const only = digits.length === 1;
  const front = tsw$fronted(only && up ? whole + 1 : whole, radix);
  return only ? front : front + tsw$written(digits);
}

function tsw$Number$toString$number(x: number, radix: i64): string {
  assert(radix >= 2 && radix <= 36);
  if (radix === 10 || x - x !== 0) {
    return String(x);
  }
  const size = Math.abs(x);
  const whole = Math.trunc(size);
  const ulp = Math.max(5e-324, 0.5 * (tsw$real(tsw$bits(size) + 1) - size));
  const text = tsw$fraction(whole, size - whole, ulp, toF64(radix));
  return x < 0 ? "-" + text : text;
}

function tsw$times(limbs: i64[], by: i64): void {
  let carry: i64 = 0;
  for (let i = 0; i < limbs.length; i++) {
    const all = tsw$at(limbs, i) * by + carry;
    carry = idiv(all, 1000000000);
    limbs[i] = all - carry * 1000000000;
  }
  if (carry > 0) {
    limbs.push(carry);
  }
}

function tsw$limbs(x: number): [i64[], i64] {
  const bits = tsw$bits(x);
  const top = bits >> 52;
  let whole = (bits & 0xfffffffffffff) + (top === 0 ? 0 : 0x10000000000000);
  let twos = (top === 0 ? 1 : top) - 1075;
  while (twos < 0 && (whole & 1) === 0) {
    whole >>= 1;
    twos += 1;
  }
  const limbs: i64[] = [whole % 1000000000, idiv(whole, 1000000000)];
  const small: i64 = twos < 0 ? 5 : 2;
  const most: i64 = twos < 0 ? 12 : 29;
  let left = Math.abs(twos);
  while (left > 0) {
    const step = Math.min(left, most);
    let by: i64 = 1;
    for (let i = 0; i < step; i++) {
      by *= small;
    }
    tsw$times(limbs, by);
    left -= step;
  }
  return [limbs, twos];
}

function tsw$leading(limbs: i64[], count: i64): u8[] {
  const out: u8[] = [];
  let top = limbs.length - 1;
  while (tsw$at(limbs, top) === 0) {
    top -= 1;
  }
  let by: i64 = 100000000;
  while (by > tsw$at(limbs, top)) {
    by = idiv(by, 10);
  }
  for (let i = top; i >= 0 && out.length < count; i--) {
    let limb = tsw$at(limbs, i);
    while (by > 0) {
      const digit = idiv(limb, by);
      out.push(toU8(48 + digit));
      limb -= digit * by;
      by = idiv(by, 10);
    }
    by = 100000000;
  }
  return out;
}

function tsw$size(limbs: i64[]): i64 {
  let top = limbs.length - 1;
  while (tsw$at(limbs, top) === 0) {
    top -= 1;
  }
  let size = top * 9;
  for (let left = tsw$at(limbs, top); left > 0; left = idiv(left, 10)) {
    size += 1;
  }
  return size;
}

function tsw$rounded(x: number, count: i64): [string, i64] {
  if (x === 0) {
    return ["0".repeat(count), 0];
  }
  const [limbs, twos] = tsw$limbs(x);
  const digits = tsw$leading(limbs, count + 1);
  let power = tsw$size(limbs) - 1 + Math.min(twos, 0);
  const up = digits.length > count && tsw$at(digits, count) >= 53;
  while (digits.length > count) {
    digits.pop();
  }
  if (up) {
    while (digits.at(-1) === 57) {
      digits.pop();
    }
    if (digits.length === 0) {
      digits.push(49);
      power += 1;
    } else {
      digits[digits.length - 1] = tsw$at(digits, digits.length - 1) + 1;
    }
  }
  while (digits.length < count) {
    digits.push(48);
  }
  return [tsw$written(digits), power];
}

function tsw$scientific(digits: string, power: i64): string {
  const rest = digits.slice(1);
  const point = rest === "" ? "" : ".";
  return digits.slice(0, 1) + point + rest + (power < 0 ? "e-" : "e+") + String(Math.abs(power));
}

function tsw$Number$toExponential$digits(x: number, count: i64): string {
  assert(count >= 0 && count <= 100);
  if (x - x !== 0) {
    return String(x);
  }
  const [digits, power] = tsw$rounded(Math.abs(x), count + 1);
  const text = tsw$scientific(digits, power);
  return x < 0 ? "-" + text : text;
}

function tsw$Number$toExponential$short(text: string): string {
  if (text === "NaN" || text.endsWith("Infinity")) {
    return text;
  }
  const minus = text.startsWith("-");
  const size = minus ? text.slice(1) : text;
  const cut = size.indexOf("e");
  const number = cut < 0 ? size : size.slice(0, cut);
  const power = cut < 0 ? 0 : (parseI64(size.slice(cut + (size[cut + 1] === "+" ? 2 : 1))) ?? 0);
  const point = number.indexOf(".");
  const front = point < 0 ? number.length : point;
  const all = point < 0 ? number : number.slice(0, point) + number.slice(point + 1);
  let from = 0;
  while (from < all.length - 1 && tsw$code(all, from) === 48) {
    from += 1;
  }
  let to = all.length;
  while (to > from + 1 && tsw$code(all, to - 1) === 48) {
    to -= 1;
  }
  const digits = all.slice(from, to);
  const shown = tsw$scientific(digits, digits === "0" ? 0 : power + front - 1 - from);
  return minus ? "-" + shown : shown;
}

function tsw$Number$toFixed$count(n: i64): Places {
  const count = places(n);
  assert(count !== null);
  return count;
}

function tsw$Number$toPrecision(x: number, count: i64): string {
  assert(count >= 1 && count <= 100);
  if (x - x !== 0) {
    return String(x);
  }
  const [digits, power] = tsw$rounded(Math.abs(x), count);
  const minus = x < 0 ? "-" : "";
  if (power < -6 || power >= count) {
    return minus + tsw$scientific(digits, power);
  }
  if (power === count - 1) {
    return minus + digits;
  }
  return power < 0
    ? minus + "0." + "0".repeat(-1 - power) + digits
    : minus + digits.slice(0, power + 1) + "." + digits.slice(power + 1);
}

function tsw$digitOf(c: i64): i64 {
  if (c >= 48 && c <= 57) {
    return c - 48;
  }
  const small = c | 32;
  return small >= 97 && small <= 122 ? small - 87 : 99;
}

function tsw$parseI64(s: string, radix: i64): i64 | null {
  assert(radix >= 2 && radix <= 36);
  const size = tsw$bytes(s);
  const sign = size > 0 ? tsw$byte(s, 0) : 0;
  const first: i64 = sign === 45 || sign === 43 ? 1 : 0;
  if (first === size) {
    return null;
  }
  let value: i64 = 0;
  for (let at = first; at < size; at++) {
    const digit = tsw$digitOf(tsw$byte(s, at));
    if (digit >= radix || value < idiv(-9223372036854775808 + digit, radix)) {
      return null;
    }
    value = value * radix - digit;
  }
  if (sign === 45) {
    return value;
  }
  return value === -9223372036854775808 ? null : -value;
}
