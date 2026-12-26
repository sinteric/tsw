function tsw$top(x: number): i64 {
  return (tsw$bits(x) >> 32) & 2147483647;
}

function tsw$front(x: number): number {
  return tsw$real(tsw$bits(x) & -4294967296);
}

function tsw$power(n: i64): number {
  return tsw$real((n + 1023) << 52);
}

function tsw$scaled(x: number, n: i64): number {
  if (n > 1023) {
    return x * 2 * tsw$power(n - 1);
  }
  if (n < -1021) {
    return x * tsw$power(n + 200) * tsw$power(-200);
  }
  return x * tsw$power(n);
}

function tsw$Math$exp(x: number): number {
  if (x === 1) {
    return Math.E;
  }
  const top = tsw$top(x);
  if (top >= 1082532651) {
    if (x !== x) {
      return x;
    }
    if (x > 709.782712893384) {
      return Infinity;
    }
    if (x < -745.1332191019411) {
      return 0;
    }
  }
  let k = 0.0;
  if (top > 1071001154) {
    k = Math.trunc(1.4426950408889634 * x + (x < 0 ? -0.5 : 0.5));
  } else if (top <= 1043333120) {
    return 1 + x;
  }
  const hi = x - k * 0.6931471803691238;
  const lo = k * 1.9082149292705877e-10;
  const r = hi - lo;
  const z = r * r;
  const c = r - z * (0.16666666666666602 + z * (-0.0027777777777015593 + z * (6.613756321437934e-5 + z * (-1.6533902205465252e-6 + z * 4.1381367970572385e-8))));
  const y = 1 + (r * c / (2 - c) - lo + hi);
  return k === 0 ? y : tsw$scaled(y, toI64(k));
}

function tsw$Math$expm1(x: number): number {
  const top = tsw$top(x);
  if (top >= 1078159482) {
    if (x !== x) {
      return x;
    }
    if (x < 0) {
      return -1;
    }
    if (x > 709.782712893384) {
      return Infinity;
    }
  }
  if (top < 1016070144) {
    return x;
  }
  let k: i64 = 0;
  if (top > 1071001154) {
    k = top < 1072734898 ? (x < 0 ? -1 : 1) : toI64(1.4426950408889634 * x + (x < 0 ? -0.5 : 0.5));
  }
  const t = toF64(k);
  const hi = x - t * 0.6931471803691238;
  const lo = t * 1.9082149292705877e-10;
  const r = hi - lo;
  const c = hi - r - lo;
  const half = 0.5 * r;
  const z = r * half;
  const p = 1 + z * (-0.03333333333333313 + z * (0.0015873015872548146 + z * (-7.93650757867488e-5 + z * (4.008217827329362e-6 + z * -2.0109921818362437e-7))));
  const q = 3 - p * half;
  let e = z * ((p - q) / (6 - r * q));
  if (k === 0) {
    return r - (r * e - z);
  }
  e = r * (e - c) - c - z;
  if (k === -1) {
    return 0.5 * (r - e) - 0.5;
  }
  if (k === 1) {
    return r < -0.25 ? -2 * (e - (r + 0.5)) : 1 + 2 * (r - e);
  }
  if (k < 0 || k > 56) {
    return tsw$scaled(r - e + 1, k) - 1;
  }
  const back = tsw$power(-k);
  return (k < 20 ? r - e + (1 - back) : r - (e + back) + 1) * tsw$power(k);
}

function tsw$raised(x: number): i64 {
  return tsw$bits(x < 2.2250738585072014e-308 ? x * 18014398509481984 : x) + 2638149301829632;
}

function tsw$steps(x: number): number {
  return toF64((tsw$raised(x) >> 52) - (x < 2.2250738585072014e-308 ? 1077 : 1023));
}

function tsw$within(x: number): number {
  return tsw$real((tsw$raised(x) & 4503599627370495) + 4604544269498187776) - 1;
}

function tsw$series(f: number): number {
  const s = f / (2 + f);
  const z = s * s;
  const w = z * z;
  const half = 0.5 * f * f;
  const even = w * (0.3999999999940942 + w * (0.22222198432149784 + w * 0.15313837699209373));
  const odd = z * (0.6666666666666735 + w * (0.2857142874366239 + w * (0.1818357216161805 + w * 0.14798198605116586)));
  return s * (half + (odd + even));
}

function tsw$outside(x: number): boolean {
  return !(x > 0 && x < Infinity) || x === 1;
}

function tsw$edge(x: number): number {
  if (x === 0) {
    return -Infinity;
  }
  return x < 0 ? NaN : x === 1 ? 0 : x;
}

function tsw$Math$log(x: number): number {
  if (tsw$outside(x)) {
    return tsw$edge(x);
  }
  const f = tsw$within(x);
  const k = tsw$steps(x);
  const half = 0.5 * f * f;
  return tsw$series(f) + k * 1.9082149292705877e-10 - half + f + k * 0.6931471803691238;
}

function tsw$based(x: number, high: number, low: number, two: number, rest: number): number {
  if (tsw$outside(x)) {
    return tsw$edge(x);
  }
  const f = tsw$within(x);
  const k = tsw$steps(x);
  const half = 0.5 * f * f;
  const hi = tsw$front(f - half);
  const lo = f - hi - half + tsw$series(f);
  const main = hi * high;
  const y = k * two;
  const w = y + main;
  return k * rest + (lo + hi) * low + lo * high + (y - w + main) + w;
}

function tsw$Math$log2(x: number): number {
  return tsw$based(x, 1.4426950407214463, 1.6751713164886512e-10, 1, 0);
}

function tsw$Math$log10(x: number): number {
  return tsw$based(x, 0.4342944818781689, 2.5082946711645275e-11, 0.30102999566361177, 3.694239077158931e-13);
}

function tsw$Math$log1p(x: number): number {
  if (!(x > -1 && x < Infinity)) {
    return x === -1 ? -Infinity : x < -1 ? NaN : x;
  }
  if (tsw$top(x) < 1017118720) {
    return x;
  }
  if (x > -0.2928932188134524 && x < 0.41421356237309503) {
    return tsw$series(x) - 0.5 * x * x + x;
  }
  const u = 1 + x;
  const f = tsw$within(u);
  const k = tsw$steps(u);
  const c = k >= 54 ? 0 : (k >= 2 ? 1 - (u - x) : x - (u - 1)) / u;
  const half = 0.5 * f * f;
  return tsw$series(f) + (k * 1.9082149292705877e-10 + c) - half + f + k * 0.6931471803691238;
}

function tsw$beyond(x: number, y: number): number {
  const ax = Math.abs(x);
  if (y !== y || x !== x || ax === 1) {
    return NaN;
  }
  return ax > 1 === y > 0 ? Infinity : 0;
}

function tsw$powered(ax: number, y: number): number {
  let high = 0.0;
  let low = 0.0;
  if (Math.abs(y) > 2147483648 && Math.abs(ax - 1) < 0.00000095367431640625) {
    const t = ax - 1;
    const w = t * t * (0.5 - t * (0.3333333333333333 - t * 0.25));
    const u = 1.4426950216293335 * t;
    const v = t * 1.9259629911266175e-8 - w * 1.4426950408889634;
    high = tsw$front(u + v);
    low = v - (high - u);
  } else {
    const small = ax < 2.2250738585072014e-308;
    const bits = tsw$bits(small ? ax * 9007199254740992 : ax);
    let n = (bits >> 52) - (small ? 1076 : 1023);
    const part = bits & 4503599627370495;
    const whole = part >> 32;
    const mid = whole > 235662 && whole < 767610;
    let base: i64 = part + 4607182418800017408;
    if (whole >= 767610) {
      n += 1;
      base = part + 4602678819172646912;
    }
    const a = tsw$real(base);
    const near = mid ? 1.5 : 1;
    const u = a - near;
    const v = 1 / (a + near);
    const s = u * v;
    const sh = tsw$front(s);
    const th = tsw$real((((base >> 33) | 536870912) + 524288 + (mid ? 262144 : 0)) << 32);
    const tl = a - (th - near);
    const sl = v * (u - sh * th - sh * tl);
    const z = s * s;
    const r = z * z * (0.5999999999999946 + z * (0.4285714285785502 + z * (0.33333332981837743 + z * (0.272728123808534 + z * (0.23066074577556175 + z * 0.20697501780033842))))) + sl * (sh + s);
    const zz = sh * sh;
    const qh = tsw$front(3 + zz + r);
    const ql = r - (qh - 3 - zz);
    const p = sh * qh;
    const q = sl * qh + ql * s;
    const ph = tsw$front(p + q);
    const pl = q - (ph - p);
    const main = 0.9617967009544373 * ph;
    const rest = -7.028461650952758e-9 * ph + pl * 0.9617966939259756 + (mid ? 1.350039202129749e-8 : 0);
    const more = mid ? 0.5849624872207642 : 0;
    const t = toF64(n);
    high = tsw$front(main + rest + more + t);
    low = rest - (high - t - more - main);
  }
  const front = tsw$front(y);
  const lo = (y - front) * high + y * low;
  const hi = front * high;
  const z = lo + hi;
  if (z >= 1024 && (z > 1024 || lo + 8.008566259537294e-17 > z - hi)) {
    return Infinity;
  }
  if (z <= -1075 && (z < -1075 || lo <= z - hi)) {
    return 0;
  }
  const n = Math.abs(z) > 0.5 ? (z < 0 ? Math.ceil(z - 0.5) : Math.floor(z + 0.5)) : 0;
  const rest = hi - n;
  const t = tsw$front(lo + rest);
  const u = t * 0.6931471824645996;
  const v = (lo - (t - rest)) * 0.6931471805599453 + t * -1.904654299957768e-9;
  const w = u + v;
  const x = v - (w - u);
  const ww = w * w;
  const c = w - ww * (0.16666666666666602 + ww * (-0.0027777777777015593 + ww * (6.613756321437934e-5 + ww * (-1.6533902205465252e-6 + ww * 4.1381367970572385e-8))));
  const r = w * c / (c - 2) - (x + w * x);
  return tsw$scaled(1 - (r - w), toI64(n));
}

function tsw$Math$pow(x: number, y: number): number {
  if (y === 0) {
    return 1;
  }
  if (y - y !== 0 || x !== x) {
    return tsw$beyond(x, y);
  }
  if (y === 1) {
    return x;
  }
  if (y === 2) {
    return x * x;
  }
  if (y === -1) {
    return 1 / x;
  }
  if (y === 0.5 && x >= 0) {
    return Math.sqrt(x + 0);
  }
  const ax = Math.abs(x);
  const whole = Math.trunc(y) === y;
  const odd = whole && Math.abs(y) < 9007199254740992 && (toI64(y) & 1) === 1;
  if (ax === 0 || ax === Infinity || ax === 1) {
    const r = ax === 1 ? 1 : ax === 0 === y > 0 ? 0 : Infinity;
    if (x === -1 && !whole) {
      return NaN;
    }
    return odd && tsw$bits(x) < 0 ? -r : r;
  }
  if (x > 0) {
    return tsw$powered(ax, y);
  }
  if (!whole) {
    return NaN;
  }
  return odd ? -tsw$powered(ax, y) : tsw$powered(ax, y);
}

function tsw$Math$cbrt(x: number): number {
  if (x - x !== 0 || x === 0) {
    return x;
  }
  const ax = Math.abs(x);
  const small = ax < 2.2250738585072014e-308;
  const third = idiv(tsw$bits(small ? ax * 18014398509481984 : ax) >> 32, 3);
  let t = tsw$real((third + (small ? 696219795 : 715094163)) << 32);
  const r = t * t * (t / ax);
  t = t * (1.87595182427177 + r * (-1.8849797954337717 + r * 1.6214297201053545) + r * r * r * (-0.758397934778766 + r * 0.14599619288661245));
  t = tsw$real((tsw$bits(t) + 2147483648) & -1073741824);
  const q = ax / (t * t);
  t = t + t * ((q - t) / (t + t + q));
  return x < 0 ? -t : t;
}

function tsw$sized(most: number): number {
  return most > 1e150 ? 2.409919865102884e-181 : most < 1e-150 ? 4.149515568880993e+180 : 1;
}

function tsw$Math$hypot$two(x: number, y: number): number {
  const most = Math.max(Math.abs(x), Math.abs(y));
  if (Math.abs(x) === Infinity || Math.abs(y) === Infinity) {
    return Infinity;
  }
  const by = tsw$sized(most);
  const a = x * by;
  const b = y * by;
  return Math.sqrt(a * a + b * b) / by;
}

function tsw$Math$hypot(...sides: number[]): number {
  let most = 0.0;
  let far = false;
  for (let i = 0; i < sides.length; i++) {
    const side = Math.abs(tsw$at(sides, i));
    most = Math.max(most, side);
    far = far || side === Infinity;
  }
  if (far) {
    return Infinity;
  }
  const by = tsw$sized(most);
  let sum = 0.0;
  for (let i = 0; i < sides.length; i++) {
    const side = tsw$at(sides, i) * by;
    sum += side * side;
  }
  return Math.sqrt(sum) / by;
}

const tsw$TWO_PI: readonly u32[] = [
  0, 0, 2734261102, 1313084713, 4230436817, 4113882560,
  3680671129, 1011060801, 4266746795, 3736847713, 3072618042, 1112396512,
  105459434, 164729372, 4263373596, 2972297022, 3900847605, 784024708,
  3919343654, 3026157121, 965858873, 2203269620, 2625920907, 3187222587,
  536385535, 3724908559, 4012839307, 1510632735, 1832287951, 667617719,
  1330003814, 2657085997, 1965537991, 3957715323, 1023883767, 2320667370,
  1811636145, 529358088, 1443049542,
];

function tsw$far(x: number): number[] {
  const bits = tsw$bits(Math.abs(x));
  const from = (bits >> 52) - 1077 + 64;
  const word = from >> 5;
  const shift = toU64(from & 31);
  const m = (bits & 4503599627370495) | 4503599627370496;
  const mh = toU64(m >> 32);
  const ml = toU64(m & 4294967295);
  const out: u64[] = [0, 0, 0, 0, 0, 0];
  let carryLow: u64 = 0;
  let carryHigh: u64 = 0;
  let before: u64 = 0;
  for (let i = 5; i >= 0; i--) {
    const a = toU64(tsw$at(tsw$TWO_PI, word + i));
    const b = toU64(tsw$at(tsw$TWO_PI, word + i + 1));
    const w = ((a << shift) & 4294967295) | (b >> (32 - shift));
    const low = w * ml + carryLow;
    const high = before * mh + (low & 4294967295) + carryHigh;
    carryLow = low >> 32;
    carryHigh = high >> 32;
    before = w;
    out[i] = high & 4294967295;
  }
  const first = out[0]!;
  let n = toI64(first >> 30);
  const flip = ((first >> 29) & 1) === 1;
  if (flip) {
    n += 1;
  }
  let hi = 0.0;
  let lo = 0.0;
  let unit = 9.313225746154785e-10;
  for (let i = 0; i < 6; i++) {
    const own = i === 0 ? first & 1073741823 : out[i]!;
    const t = toF64(toI64(flip ? (i === 0 ? 1073741823 : 4294967295) - own : own)) * unit;
    const s = hi + t;
    lo += t - (s - hi);
    hi = s;
    unit *= 2.3283064365386963e-10;
  }
  const h = tsw$real(tsw$bits(hi) & -134217728);
  const l = hi - h;
  const main = h * 1.5707963109016418;
  const more = h * 1.5893254712295857e-8 + l * 1.5707963109016418;
  const rest = more + (l * 1.5893254712295857e-8 + hi * 6.123233995736766e-17 + lo * 1.5707963267948966);
  const y = main + rest;
  const left = main - y + rest;
  const turns = toF64(n);
  if (x < 0) {
    return flip ? [-turns, y, left] : [-turns, -y, -left];
  }
  return flip ? [turns, -y, -left] : [turns, y, left];
}

function tsw$turns(x: number): number {
  return x * 0.6366197723675814 + 6755399441055744 - 6755399441055744;
}

function tsw$left(x: number, f: number, second: boolean): number {
  let r = x - f * 1.5707963267341256;
  let w = f * 6.077100506506192e-11;
  let y = r - w;
  const e = tsw$top(x) >> 20;
  if (e - (tsw$top(y) >> 20) > 16) {
    let t = r;
    w = f * 6.077100506303966e-11;
    r = t - w;
    w = f * 2.0222662487959506e-21 - (t - r - w);
    y = r - w;
    if (e - (tsw$top(y) >> 20) > 49) {
      t = r;
      w = f * 2.0222662487111665e-21;
      r = t - w;
      w = f * 8.4784276603689e-32 - (t - r - w);
      y = r - w;
    }
  }
  return second ? r - y - w : y;
}

function tsw$sine(x: number, rest: number): number {
  const z = x * x;
  const w = z * z;
  const r = 0.00833333333332249 + z * (-0.0001984126982985795 + z * 2.7557313707070068e-6) + z * w * (-2.5050760253406863e-8 + z * 1.58969099521155e-10);
  const v = z * x;
  return x - (z * (0.5 * rest - v * r) - rest - v * -0.16666666666666632);
}

function tsw$cosine(x: number, rest: number): number {
  const z = x * x;
  const w = z * z;
  const r = z * (0.0416666666666666 + z * (-0.001388888888887411 + z * 2.480158728947673e-5)) + w * w * (-2.7557314351390663e-7 + z * (2.087572321298175e-9 + z * -1.1359647557788195e-11));
  const half = 0.5 * z;
  const one = 1 - half;
  return one + (1 - one - half + (z * r - x * rest));
}

function tsw$quarter(n: i64, y: number, rest: number): number {
  const v = (n & 1) === 0 ? tsw$sine(y, rest) : tsw$cosine(y, rest);
  return (n & 2) === 0 ? v : -v;
}

function tsw$Math$sin(x: number): number {
  const top = tsw$top(x);
  if (top <= 1072243195) {
    return top < 1045430272 ? x : tsw$sine(x, 0);
  }
  if (top >= 2146435072) {
    return NaN;
  }
  if (top >= 1094263291) {
    const t = tsw$far(x);
    return tsw$quarter(toI64(t[0]!), t[1]!, t[2]!);
  }
  const f = tsw$turns(x);
  return tsw$quarter(toI64(f), tsw$left(x, f, false), tsw$left(x, f, true));
}

function tsw$Math$cos(x: number): number {
  const top = tsw$top(x);
  if (top <= 1072243195) {
    return tsw$cosine(x, 0);
  }
  if (top >= 2146435072) {
    return NaN;
  }
  if (top >= 1094263291) {
    const t = tsw$far(x);
    return tsw$quarter(toI64(t[0]!) + 1, t[1]!, t[2]!);
  }
  const f = tsw$turns(x);
  return tsw$quarter(toI64(f) + 1, tsw$left(x, f, false), tsw$left(x, f, true));
}

function tsw$tangent(from: number, rest: number, odd: boolean): number {
  const big = Math.abs(from) >= 0.6743354797363281;
  let x = from;
  let y = rest;
  if (big) {
    x = 0.7853981633974483 - Math.abs(from) + (3.061616997868383e-17 - (from < 0 ? -rest : rest));
    y = 0;
  }
  const z = x * x;
  const w = z * z;
  const p = 0.13333333333320124 + w * (0.021869488294859542 + w * (0.0035920791075913124 + w * (0.0005880412408202641 + w * (7.817944429395571e-5 + w * -1.8558637485527546e-5))));
  const q = z * (0.05396825397622605 + w * (0.0088632398235993 + w * (0.0014562094543252903 + w * (0.0002464631348184699 + w * (7.140724913826082e-5 + w * 2.590730518636337e-5)))));
  const s = z * x;
  const r = y + z * (s * (p + q) + y) + s * 0.3333333333333341;
  const t = x + r;
  if (big) {
    const one = odd ? -1.0 : 1.0;
    const v = one - 2 * (x + (r - t * t / (t + one)));
    return from < 0 ? -v : v;
  }
  if (!odd) {
    return t;
  }
  const front = tsw$front(t);
  const a = -1 / t;
  const af = tsw$front(a);
  return af + a * (1 + af * front + af * (r - (front - x)));
}

function tsw$Math$tan(x: number): number {
  const top = tsw$top(x);
  if (top <= 1072243195) {
    return top < 1044381696 ? x : tsw$tangent(x, 0, false);
  }
  if (top >= 2146435072) {
    return NaN;
  }
  if (top >= 1094263291) {
    const t = tsw$far(x);
    return tsw$tangent(t[1]!, t[2]!, (toI64(t[0]!) & 1) === 1);
  }
  const f = tsw$turns(x);
  return tsw$tangent(tsw$left(x, f, false), tsw$left(x, f, true), (toI64(f) & 1) === 1);
}

function tsw$arc(z: number): number {
  const p = z * (0.16666666666666666 + z * (-0.3255658186224009 + z * (0.20121253213486293 + z * (-0.04005553450067941 + z * (0.0007915349942898145 + z * 3.479331075960212e-5)))));
  return p / (1 + z * (-2.403394911734414 + z * (2.0209457602335057 + z * (-0.6882839716054533 + z * 0.07703815055590194))));
}

function tsw$Math$asin(x: number): number {
  const ax = Math.abs(x);
  if (!(ax < 1)) {
    return ax === 1 ? x * 1.5707963267948966 : NaN;
  }
  if (ax < 0.5) {
    return tsw$top(x) < 1045430272 ? x : x + x * tsw$arc(x * x);
  }
  const z = (1 - ax) * 0.5;
  const s = Math.sqrt(z);
  const r = tsw$arc(z);
  let y = 0.0;
  if (tsw$top(x) >= 1072640819) {
    y = 1.5707963267948966 - (2 * (s + s * r) - 6.123233995736766e-17);
  } else {
    const f = tsw$front(s);
    const c = (z - f * f) / (s + f);
    y = 0.7853981633974483 - (2 * s * r - (6.123233995736766e-17 - 2 * c) - (0.7853981633974483 - 2 * f));
  }
  return x < 0 ? -y : y;
}

function tsw$Math$acos(x: number): number {
  const ax = Math.abs(x);
  if (!(ax < 1)) {
    return x === 1 ? 0 : x === -1 ? 3.141592653589793 : NaN;
  }
  if (ax < 0.5) {
    return 1.5707963267948966 - (x - (6.123233995736766e-17 - x * tsw$arc(x * x)));
  }
  const z = (1 - ax) * 0.5;
  const s = Math.sqrt(z);
  if (x < 0) {
    return 2 * (1.5707963267948966 - (s + (tsw$arc(z) * s - 6.123233995736766e-17)));
  }
  const f = tsw$front(s);
  const c = (z - f * f) / (s + f);
  return 2 * (f + (tsw$arc(z) * s + c));
}

function tsw$Math$atan(from: number): number {
  const ax = Math.abs(from);
  if (!(ax < 73786976294838210000)) {
    return from !== from ? from : from < 0 ? -1.5707963267948966 : 1.5707963267948966;
  }
  if (tsw$top(from) < 1044381696) {
    return from;
  }
  let x = from;
  let hi = 0.0;
  let lo = 0.0;
  if (ax >= 2.4375) {
    x = -1 / ax;
    hi = 1.5707963267948966;
    lo = 6.123233995736766e-17;
  } else if (ax >= 1.1875) {
    x = (ax - 1.5) / (1 + 1.5 * ax);
    hi = 0.982793723247329;
    lo = 1.3903311031230998e-17;
  } else if (ax >= 0.6875) {
    x = (ax - 1) / (ax + 1);
    hi = 0.7853981633974483;
    lo = 3.061616997868383e-17;
  } else if (ax >= 0.4375) {
    x = (2 * ax - 1) / (2 + ax);
    hi = 0.4636476090008061;
    lo = 2.2698777452961687e-17;
  }
  const z = x * x;
  const w = z * z;
  const p = z * (0.3333333333333293 + w * (0.14285714272503466 + w * (0.09090887133436507 + w * (0.06661073137387531 + w * (0.049768779946159324 + w * 0.016285820115365782)))));
  const q = w * (-0.19999999999876483 + w * (-0.11111110405462356 + w * (-0.0769187620504483 + w * (-0.058335701337905735 + w * -0.036531572744216916))));
  if (ax < 0.4375) {
    return x - x * (p + q);
  }
  const y = hi - (x * (p + q) - lo - x);
  return from < 0 ? -y : y;
}

function tsw$Math$atan2(y: number, x: number): number {
  if (x !== x || y !== y) {
    return NaN;
  }
  const left = tsw$bits(x) < 0;
  const down = tsw$bits(y) < 0;
  const ax = Math.abs(x);
  const ay = Math.abs(y);
  let a = 0.0;
  if (ay === 0) {
    a = left ? 3.141592653589793 : 0;
  } else if (ax === Infinity) {
    a = ay === Infinity ? (left ? 2.356194490192345 : 0.7853981633974483) : left ? 3.141592653589793 : 0;
  } else if (ax === 0 || ay === Infinity || tsw$top(y) > tsw$top(x) + 67108864) {
    a = 1.5707963267948966;
  } else {
    const z = left && tsw$top(y) + 67108864 < tsw$top(x) ? 0 : tsw$Math$atan(ay / ax);
    a = left ? 3.141592653589793 - (z - 1.2246467991473532e-16) : z;
  }
  return down ? -a : a;
}

function tsw$Math$sinh(x: number): number {
  const ax = Math.abs(x);
  const half = x < 0 ? -0.5 : 0.5;
  if (ax < 709.7822265625) {
    if (tsw$top(x) < 1045430272) {
      return x;
    }
    const t = tsw$Math$expm1(ax);
    return ax < 1 ? half * (2 * t - t * t / (t + 1)) : half * (t + t / (t + 1));
  }
  return 2 * half * tsw$vast(ax);
}

function tsw$Math$cosh(x: number): number {
  const ax = Math.abs(x);
  if (ax < 0.6931467056274414) {
    const t = tsw$Math$expm1(ax);
    return 1 + t * t / (2 * (1 + t));
  }
  if (ax < 709.7822265625) {
    const t = tsw$Math$exp(ax);
    return 0.5 * (t + 1 / t);
  }
  return tsw$vast(ax);
}

function tsw$vast(ax: number): number {
  const scale = 2.247116418577895e307;
  return tsw$Math$exp(ax - 1416.0996898839683) * scale * scale;
}

function tsw$Math$tanh(x: number): number {
  const ax = Math.abs(x);
  let t = ax;
  if (ax >= 0.5493063926696777) {
    t = ax > 20 ? 1 : 1 - 2 / (tsw$Math$expm1(2 * ax) + 2);
  } else if (ax >= 0.2554128170013428) {
    t = tsw$Math$expm1(2 * ax);
    t = t / (t + 2);
  } else if (ax >= 2.2250738585072014e-308) {
    t = tsw$Math$expm1(-2 * ax);
    t = -t / (t + 2);
  } else {
    return x;
  }
  return x < 0 ? -t : t;
}

function tsw$Math$asinh(x: number): number {
  const ax = Math.abs(x);
  if (ax < 1.4901161193847656e-8) {
    return x;
  }
  let y = 0.0;
  if (ax >= 67108864) {
    y = tsw$Math$log(ax) + 0.6931471805599453;
  } else if (ax >= 2) {
    y = tsw$Math$log(2 * ax + 1 / (Math.sqrt(ax * ax + 1) + ax));
  } else {
    y = tsw$Math$log1p(ax + ax * ax / (Math.sqrt(ax * ax + 1) + 1));
  }
  return x < 0 ? -y : y;
}

function tsw$Math$acosh(x: number): number {
  const t = x - 1;
  if (!(x >= 1)) {
    return NaN;
  }
  if (x < 2) {
    return tsw$Math$log1p(t + Math.sqrt(t * t + 2 * t));
  }
  if (x < 67108864) {
    return tsw$Math$log(2 * x - 1 / (x + Math.sqrt(x * x - 1)));
  }
  return tsw$Math$log(x) + 0.6931471805599453;
}

function tsw$Math$atanh(x: number): number {
  const ax = Math.abs(x);
  if (ax < 2.3283064365386963e-10) {
    return x;
  }
  const y = 0.5 * tsw$Math$log1p(ax < 0.5 ? 2 * ax + 2 * ax * ax / (1 - ax) : 2 * (ax / (1 - ax)));
  return x < 0 ? -y : y;
}
