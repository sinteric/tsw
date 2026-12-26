type Size = "small" | "big";
interface Row {
  id: i64;
  name: string;
  size: Size;
  due: string | null;
  note?: string;
  price: decimal;
  spot: [i64, string];
  shapes: Shape[];
  tags: Record<string, i64>;
  counts: Partial<Record<Size, u8>>;
  done: boolean;
}
type Shape = { kind: "circle"; r: number } | { kind: "box"; w: number; h: f32 };
type Tree = { name: string; kids: Tree[] };
type Pair<A, B> = { first: A; second: B };
type Answer = { ok: true; rows: Row[] } | { ok: false; why: string };
type Numbers = { a: i8; b: i16; c: i32; d: u16; e: u32; f: u64; g: f64; h: f32 };

function row(k: i64): Row {
  const shapes: Shape[] = [];
  for (let i = 0; i < k % 4; i++) {
    shapes.push(i % 2 === 0 ? { kind: "circle", r: toF64(k) / 8 } : { kind: "box", w: toF64(i), h: 0.1 });
  }
  const tags: Record<string, i64> = {};
  for (let i = 0; i < k % 3; i++) {
    tags[`t "${i * 7}"`] = i - k;
  }
  const made: Row = {
    id: k * 1000003,
    name: `n\t"${k}"\\ 가😀`,
    size: k % 2 === 0 ? "small" : "big",
    due: k % 3 === 0 ? null : "2026-12-26",
    price: decimal("12.50").mul(toDecimal(k)),
    spot: [k, "/"],
    shapes,
    tags,
    counts: k % 2 === 0 ? { big: 3 } : {},
    done: k % 5 === 0,
  };
  return k % 2 === 0 ? made : { ...made, note: "\u0001\b\f\n\r\u007f" };
}

export function written(k: i64): string {
  const r: Row = row(k % 50);
  return JSON.stringify(r);
}

export function indented(k: i64): string {
  const r: Row = row(k % 50);
  const space = [1, 2, 4, 12, 0][k % 5] ?? 2;
  return JSON.stringify(r, null, space) + JSON.stringify(r, null, k % 2 === 0 ? "\t" : "--");
}

function readRow(text: string): string {
  const read = parseJson<Row>(text);
  if (!read.ok) {
    return "no";
  }
  const back: Row = read.value;
  return JSON.stringify(back);
}

export function backAgain(k: i64): boolean {
  const r: Row = row(k % 50);
  const text = JSON.stringify(r);
  return readRow(text) === text && readRow(JSON.stringify(r, null, 2)) === text;
}

export function cut(k: i64): string {
  const r: Row = row(k % 7);
  const text = JSON.stringify(r);
  return readRow(text.slice(0, k % (text.length + 1)));
}

export function changed(k: i64): string {
  const r: Row = row(k % 7);
  const text = JSON.stringify(r);
  const at = (k * 7919) % text.length;
  const put = ["\"", "{", "}", "[", "]", ",", ":", "0", "-", "e", ".", " ", "\\", "null", "\n", "\u0001"][k % 16] ?? "";
  return readRow(text.slice(0, at) + put + text.slice(at + k % 2)) + readRow(text.replace(put, ""));
}

const NUMBERS: readonly string[] = [
  "0", "-0", "0.0", "-0.0", "1", "-1", "127", "128", "-128", "-129", "255", "256", "32767", "-32768", "65535",
  "65536", "2147483647", "2147483648", "4294967295", "4294967296", "9223372036854775807", "9223372036854775808",
  "-9223372036854775808", "18446744073709551615", "18446744073709551616", "14.0", "1.5e3", "1.5e0", "1e2", "100e-2",
  "1e400", "1e-400", "1e99999999999999999999", "0e99999999999999999999", "0.1", "0.30000000000000004", "1e23", "5e-324",
  "1.7976931348623157e308", "1.7976931348623159e308", "9007199254740993", "9007199254740992", "16777217", "16777216",
  "3.4028235e38", "3.5e38", "7.038531e-26", "1.4e-45", "01", "1.", ".5", "+1", "--1", "1e", "1e+", "0x10", "NaN",
  "Infinity", "-", "1 2", "", " 7 ", "\"7\"", "null", "true", "[7]", "12.50", "1.50e1", "79228162514264337593543950335",
  "79228162514264337593543950336", "1e28", "1e29", "0.0000000000000000000000000001", "1e-29", "1e-28", "-0.050",
];

function all(t: string): string {
  const parts: string[] = [];
  const a = parseJson<i8>(t);
  parts.push(a.ok ? `${a.value}` : "-");
  const b = parseJson<i16>(t);
  parts.push(b.ok ? `${b.value}` : "-");
  const c = parseJson<i32>(t);
  parts.push(c.ok ? `${c.value}` : "-");
  const d = parseJson<i64>(t);
  parts.push(d.ok ? `${d.value}` : "-");
  const e = parseJson<u8>(t);
  parts.push(e.ok ? `${e.value}` : "-");
  const f = parseJson<u16>(t);
  parts.push(f.ok ? `${f.value}` : "-");
  const g = parseJson<u32>(t);
  parts.push(g.ok ? `${g.value}` : "-");
  const h = parseJson<u64>(t);
  parts.push(h.ok ? `${h.value}` : "-");
  const i = parseJson<f64>(t);
  parts.push(i.ok ? `${i.value}` : "-");
  const j = parseJson<f32>(t);
  parts.push(j.ok ? `${j.value}` : "-");
  const k = parseJson<decimal>(t);
  parts.push(k.ok ? `${k.value}` : "-");
  return parts.join(" ");
}

export function numbers(): string {
  return NUMBERS.map((t) => `${t}: ${all(t)}`).join("\n");
}

export function real(x: f64): string {
  const read = parseJson<f64>(JSON.stringify(x));
  return `${JSON.stringify(x)} ${read.ok ? `${read.value}` : "-"}`;
}

export function whole(x: i64): string {
  const n: Numbers = { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: toF64(x % 1000) / 7, h: toF32(toF64(x % 1000) / 7) };
  const text = JSON.stringify(n);
  const read = parseJson<Numbers>(text);
  if (!read.ok) {
    return "no";
  }
  const back: Numbers = read.value;
  const list: i64[] = [x, -7, 0];
  return text + JSON.stringify(back) + JSON.stringify(list);
}

const TREES: readonly string[] = [
  `{"name":"a","kids":[{"name":"b","kids":[]},{"kids":[],"name":"c"}]}`,
  `{"name":"a","kids":[{"name":"b"}]}`,
  `{"name":"a","name":"b","kids":[]}`,
  `{"name":"a","kids":[],"more":{"x":[1,{"y":null}],"x":2}}`,
  `{"name":"a","kids":[],"more":[1,]}`,
  `{"name":"a","kids":[],}`,
  `{"name":"\\u0041\\ud83d\\ude00\\/\\"","kids":[]}`,
  `{"name":"\\ud83d","kids":[]}`,
  `{"name":"\\ude00\\ud83d","kids":[]}`,
  `{"name":"\\x41","kids":[]}`,
  `{"name":"\\u00g1","kids":[]}`,
  `{"\\u006eame":"a","kids":[]} `,
  `{"name":"a","kids":null}`,
  `{"name":null,"kids":[]}`,
  `{"name":"a","kids":[]} x`,
  `{name:"a","kids":[]}`,
  `{'name':"a","kids":[]}`,
  `[]`,
  `null`,
  ``,
];

export function trees(): string {
  const parts: string[] = [];
  for (const t of TREES) {
    const read = parseJson<Tree>(t);
    if (read.ok) {
      const tree: Tree = read.value;
      parts.push(JSON.stringify(tree));
    } else {
      parts.push("no");
    }
  }
  return parts.join("\n");
}

export function deep(k: i64): string {
  const size = 60 + (k % 8);
  const text = `{"name":"a","kids":[`.repeat(size) + "]}".repeat(size);
  const read = parseJson<Tree>(text);
  let made: Tree = { name: "a", kids: [] };
  for (let i: i64 = 1; i < size; i++) {
    made = { name: "a", kids: [made] };
  }
  const tree: Tree = made;
  try {
    return `${read.ok} ${JSON.stringify(tree).length}`;
  } catch (e) {
    return `${read.ok} too deep`;
  }
}

const ANSWERS: readonly string[] = [
  `{"ok":true,"rows":[]}`,
  `{"rows":[],"ok":true}`,
  `{"why":"x","ok":false}`,
  `{"why":"x","ok":true}`,
  `{"why":"x"}`,
  `{"ok":"true","rows":[]}`,
  `{"ok":false,"ok":false,"why":"x"}`,
  `{"ok":false,"why":"\\n"}`,
];

export function answers(): string {
  const parts: string[] = [];
  for (const t of ANSWERS) {
    const read = parseJson<Answer>(t);
    if (read.ok) {
      const a: Answer = read.value;
      parts.push(JSON.stringify(a));
    } else {
      parts.push("no");
    }
  }
  return parts.join("\n");
}

const PAIRS: readonly string[] = [
  `{"first":1,"second":["a",null]}`,
  `{"first":1.5,"second":["a",null]}`,
  `{"first":1,"second":["a",2]}`,
  `{"first":null,"second":[]}`,
  `{"second":[]}`,
];

export function pairs(): string {
  const parts: string[] = [];
  for (const t of PAIRS) {
    const read = parseJson<Pair<i64 | null, (string | null)[]>>(t);
    if (read.ok) {
      const p: Pair<i64 | null, (string | null)[]> = read.value;
      parts.push(JSON.stringify(p));
    } else {
      parts.push("no");
    }
  }
  return parts.join("\n");
}

const KEYS: readonly string[] = [
  `{"small":1,"big":2}`,
  `{"big":2,"small":1}`,
  `{"big":2}`,
  `{"big":2,"small":1,"huge":3}`,
  `{"big":2,"small":1,"big":3}`,
  `{}`,
];

export function keyed(): string {
  const parts: string[] = [];
  for (const t of KEYS) {
    const whole = parseJson<Record<Size, i64>>(t);
    if (whole.ok) {
      const r: Record<Size, i64> = whole.value;
      parts.push(JSON.stringify(r));
    }
    const part = parseJson<Partial<Record<Size, i64>>>(t);
    if (part.ok) {
      const r: Partial<Record<Size, i64>> = part.value;
      parts.push(JSON.stringify(r));
    }
    const any = parseJson<Record<string, i64>>(t);
    if (any.ok) {
      const r: Record<string, i64> = any.value;
      parts.push(JSON.stringify(r, null, 1));
    }
  }
  return parts.join("\n");
}

type Meeting = { at: Temporal.ZonedDateTime; or: Temporal.Instant };

export function zoned(n: i64): string {
  const at = n % 2 === 0 ? "2026-12-26T09:00:00+09:00[Asia/Seoul]" : "2026-07-01T00:30:00-04:00[America/New_York]";
  const read = parseJson<Meeting>(`{"at":"${at}","or":"2026-12-26T00:00:00Z"}`);
  if (!read.ok) {
    return "no";
  }
  const meeting: Meeting = read.value;
  return `${JSON.stringify(meeting)} ${meeting.at.daysInMonth} ${meeting.at.toPlainDateTime().daysInMonth}`;
}
