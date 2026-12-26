function tsw$parseF64(s: string): number | null {
  const value = tsw$readReal(s, false);
  if (value === null || value - value !== 0) {
    return null;
  }
  return Math.abs(value) < 9007199254740992 || tsw$keepsDigits(s, String(value)) ? value : null;
}

function tsw$parseF32(s: string): f32 | null {
  const near = tsw$readReal(s, false);
  if (near === null) {
    return null;
  }
  const between = Math.abs(near) < 1.2e-38 || (tsw$bits(near) & 536870911) === 268435456;
  const value = toF32(between ? (tsw$readReal(s, true) ?? 0) : near);
  if (value - value !== 0) {
    return null;
  }
  return Math.abs(value) < 16777216 || tsw$keepsDigits(s, String(value)) ? value : null;
}

function tsw$readReal(s: string, toOdd: boolean): number | null {
  const size = tsw$bytes(s);
  const sign = size > 0 ? tsw$byte(s, 0) : 0;
  const first: i64 = sign === 45 || sign === 43 ? 1 : 0;
  let at = first;
  let point = false;
  let some = false;
  let whole: i64 = 0;
  let kept: i64 = 0;
  let odd = false;
  let ten: i64 = 0;
  while (at < size) {
    const c = tsw$byte(s, at) - 48;
    if (c === -2 && !point) {
      point = true;
    } else if (c < 0 || c > 9) {
      break;
    } else {
      some = true;
      if (kept < 18) {
        whole = whole * 10 + c;
        kept = whole === 0 ? 0 : kept + 1;
        ten -= point ? 1 : 0;
      } else {
        odd = odd || c !== 0;
        ten += point ? 0 : 1;
      }
    }
    at++;
  }
  const end = at;
  const e = at < size && (tsw$byte(s, at) | 32) === 101 ? tsw$parseTen(s, at + 1) : null;
  if (!some || (end < size && e === null)) {
    return null;
  }
  const power = ten + (e ?? 0);
  const value = tsw$nearestTo(s, first, whole, odd, power, end, toOdd);
  return sign === 45 ? -value : value;
}

function tsw$parseTen(s: string, from: i64): i64 | null {
  const size = tsw$bytes(s);
  const sign = from < size ? tsw$byte(s, from) : 0;
  let at = sign === 45 || sign === 43 ? from + 1 : from;
  if (at === size) {
    return null;
  }
  let ten: i64 = 0;
  while (at < size) {
    const c = tsw$byte(s, at) - 48;
    if (c < 0 || c > 9) {
      return null;
    }
    ten = ten < 1000000000000 ? ten * 10 + c : ten;
    at++;
  }
  return sign === 45 ? -ten : ten;
}

function tsw$keepsDigits(s: string, shown: string): boolean {
  const size = tsw$bytes(s);
  let at: i64 = 0;
  while (at < size && tsw$byte(s, at) <= 48) {
    at++;
  }
  for (let i = at; i < size; i++) {
    if (tsw$byte(s, i) < 48 || tsw$byte(s, i) > 57) {
      return true;
    }
  }
  for (let i: i64 = 0; i < tsw$bytes(shown) && tsw$byte(shown, i) !== 101; i++) {
    const c = tsw$byte(shown, i);
    if (c < 48) {
      continue;
    }
    if (at === size || tsw$byte(s, at) !== c) {
      return false;
    }
    at++;
  }
  while (at < size && tsw$byte(s, at) === 48) {
    at++;
  }
  return at === size;
}

function tsw$tenTo(n: i64): number {
  let ten: number = 1;
  for (let i: i64 = 0; i < n; i++) {
    ten *= 10;
  }
  return ten;
}

function tsw$nearestTo(s: string, first: i64, whole: i64, odd: boolean, power: i64, end: i64, toOdd: boolean): number {
  if (whole === 0 || power < -400) {
    return 0;
  }
  if (power > 400) {
    return Infinity;
  }
  if (!toOdd && !odd && whole <= 9007199254740992 && power >= -22 && power <= 22) {
    return power < 0 ? tsw$real(tsw$bits(toF64(whole) / tsw$tenTo(-power))) : toF64(whole) * tsw$tenTo(power);
  }
  if (!toOdd && !odd && power >= -20 && power < 0) {
    return tsw$nearestPart(toU64(whole), -power);
  }
  const low = tsw$nearestReal([toU64(whole % 4294967296), toU64(whole >> 32)], power, toOdd);
  if (!odd || low === tsw$nearestReal([toU64((whole + 1) % 4294967296), toU64((whole + 1) >> 32)], power, toOdd)) {
    return low;
  }
  const digits: u64[] = [0];
  let ten: i64 = 0;
  let count: i64 = 0;
  let point = false;
  let more = false;
  for (let at = first; at < end; at++) {
    const c = tsw$byte(s, at) - 48;
    if (c < 0) {
      point = true;
      continue;
    }
    if (count < 800) {
      tsw$limbsTimes(digits, 10, toU64(c));
      count += count > 0 || c > 0 ? 1 : 0;
      ten -= point ? 1 : 0;
    } else {
      more = more || c > 0;
      ten += point ? 0 : 1;
    }
  }
  if (more) {
    tsw$limbsTimes(digits, 10, 1);
    ten--;
  }
  return tsw$nearestReal(digits, power - tsw$tenOf(s, first, end) + ten, toOdd);
}

function tsw$nearestPart(whole: u64, power: i64): number {
  let under: u64 = 1;
  for (let i: i64 = 0; i < power; i++) {
    under *= 5;
  }
  const most = toU64(17 + idiv((20 - power) * 7, 3));
  const small = toU64(1) << (63 - most);
  let value = idiv(whole, under);
  let rest = whole % under;
  let down = -power;
  while (value < 18014398509481984) {
    const by: u64 = value < small ? most : 9;
    const next = rest << by;
    value = (value << by) + idiv(next, under);
    rest = next % under;
    down -= toI64(by);
  }
  return tsw$roundedReal(value, rest > 0, down, false);
}

function tsw$tenOf(s: string, first: i64, end: i64): i64 {
  let kept: i64 = 0;
  let ten: i64 = 0;
  let point = false;
  for (let at = first; at < end; at++) {
    const c = tsw$byte(s, at) - 48;
    if (c < 0) {
      point = true;
    } else if (kept < 18) {
      kept += kept > 0 || c > 0 ? 1 : 0;
      ten -= point ? 1 : 0;
    } else {
      ten += point ? 0 : 1;
    }
  }
  return ten;
}

function tsw$limbsTimes(limbs: u64[], by: u64, more: u64): void {
  let carry = more;
  for (let i = 0; i < limbs.length; i++) {
    const v = tsw$at(limbs, i) * by + carry;
    tsw$put(limbs, i, v % 4294967296);
    carry = v >> 32;
  }
  if (carry > 0) {
    limbs.push(carry);
  }
}

function tsw$timesFive(limbs: u64[], power: i64): void {
  let left = power;
  while (left >= 13) {
    tsw$limbsTimes(limbs, 1220703125, 0);
    left -= 13;
  }
  let by: u64 = 1;
  for (let i: i64 = 0; i < left; i++) {
    by *= 5;
  }
  tsw$limbsTimes(limbs, by, 0);
}

function tsw$limbBits(limbs: u64[]): i64 {
  while (limbs.length > 1 && tsw$at(limbs, limbs.length - 1) === 0) {
    limbs.pop();
  }
  let top = tsw$at(limbs, limbs.length - 1);
  let bits = (limbs.length - 1) * 32;
  while (top > 0) {
    top = top >> 1;
    bits++;
  }
  return bits;
}

function tsw$movedUp(limbs: readonly u64[], by: i64): u64[] {
  const out: u64[] = [];
  for (let i: i64 = 0; i < idiv(by, 32); i++) {
    out.push(0);
  }
  const small = toU64(by % 32);
  let carry: u64 = 0;
  for (const limb of limbs) {
    const v = (limb << small) + carry;
    out.push(v % 4294967296);
    carry = v >> 32;
  }
  out.push(carry);
  return out;
}

function tsw$nearestReal(digits: u64[], power: i64, toOdd: boolean): number {
  const under: u64[] = [1];
  tsw$timesFive(power < 0 ? under : digits, power < 0 ? -power : power);
  const wide = tsw$limbBits(digits);
  const deep = tsw$limbBits(under);
  let down = (32 - deep % 32) % 32;
  let up = 63 + deep + down - wide;
  while (up < 0) {
    up += 32;
    down += 32;
  }
  const lower = tsw$movedUp(under, down);
  tsw$limbBits(lower);
  const rest = tsw$movedUp(digits, up);
  while (rest.length < lower.length + 2) {
    rest.push(0);
  }
  const high = tsw$limbDigit(rest, lower, 1);
  const low = tsw$limbDigit(rest, lower, 0);
  return tsw$roundedReal(high * 4294967296 + low, rest.some((x) => x > 0), down - up + power, toOdd);
}

function tsw$limbDigit(rest: u64[], lower: readonly u64[], at: i64): u64 {
  const n = lower.length;
  const top = tsw$at(lower, n - 1);
  const next = n > 1 ? tsw$at(lower, n - 2) : 0;
  const after = n > 1 ? tsw$at(rest, at + n - 2) : 0;
  const front = tsw$at(rest, at + n) * 4294967296 + tsw$at(rest, at + n - 1);
  let digit = idiv(front, top);
  let left = front % top;
  while (left < 4294967296 && (digit >= 4294967296 || digit * next > left * 4294967296 + after)) {
    digit--;
    left += top;
  }
  let carry: u64 = 0;
  let borrow: u64 = 0;
  for (let i = 0; i < n; i++) {
    const part = digit * tsw$at(lower, i) + carry;
    carry = part >> 32;
    const less = part % 4294967296 + borrow;
    const own = tsw$at(rest, at + i);
    borrow = own < less ? 1 : 0;
    tsw$put(rest, at + i, own + borrow * 4294967296 - less);
  }
  const own = tsw$at(rest, at + n);
  if (own >= carry + borrow) {
    tsw$put(rest, at + n, own - carry - borrow);
    return digit;
  }
  let back: u64 = 0;
  for (let i = 0; i < n; i++) {
    const sum = tsw$at(rest, at + i) + tsw$at(lower, i) + back;
    tsw$put(rest, at + i, sum % 4294967296);
    back = sum >> 32;
  }
  tsw$put(rest, at + n, 0);
  return digit - 1;
}

function tsw$roundedReal(value: u64, more: boolean, power: i64, toOdd: boolean): number {
  let high = value;
  let top = power + 63;
  while (high < 9223372036854775808) {
    high = high << 1;
    top--;
  }
  const drop = top < -1022 ? -1011 - top : 11;
  if (top > 1023 || drop > 64) {
    return top > 0 ? Infinity : 0;
  }
  const kept: u64 = drop === 64 ? 0 : high >> toU64(drop);
  const half: u64 = toU64(1) << toU64(drop - 1);
  const rest = drop === 64 ? high : high - (kept << toU64(drop));
  const even = kept % 2 === 0;
  const up = toOdd ? even && (more || rest > 0) : rest > half || (rest === half && (more || !even));
  const made = toI64(kept) + (up ? 1 : 0);
  return tsw$real(top < -1022 ? made : ((top + 1022) << 52) + made);
}
