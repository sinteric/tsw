const MAIL = /^[\w.+-]+@[\w-]+(\.[\w-]+)+$/;
const DATE = /(\d{4})-(\d{2})-(\d{2})/g;
const ADDRESSES = ["ann@example.com", "bob.lee+news@mail.example.org", "not an address", "a@b", "@example.com", "carol@site.io"];

function log(n: i64): string {
  return "2026-12-26 10:00 task done, 21 rows; ".repeat(n);
}

export function check(n: i64): i64 {
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += MAIL.test(ADDRESSES[i % 6] ?? "") ? 1 : 0;
  }
  return t;
}

export function absent(n: i64): i64 {
  return log(n).search(/fail(ed|ure)/);
}

export function dates(n: i64): i64 {
  let t = 0;
  for (const m of log(n).matchAll(DATE)) {
    t += m[1].length + m[3].length;
  }
  return t;
}

export function swap(n: i64): i64 {
  return log(n).replace(DATE, (found, year, month, day) => `${day}.${month}.${year}!`).length;
}

export function parts(n: i64): i64 {
  return log(n).split(/[,;]\s*/).length;
}

export function nested(n: i64): i64 {
  return /^(a+)+$/.test("a".repeat(n) + "!") ? 1 : 0;
}

function read(text: string, flags: string): RegExp {
  const r = parseRegExp(text, flags);
  if (!r.ok) throw new Error(r.error);
  return r.pattern;
}

export function checkText(n: i64): i64 {
  const mail = read("^[\\w.+-]+@[\\w-]+(\\.[\\w-]+)+$", "");
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += mail.test(ADDRESSES[i % 6] ?? "") ? 1 : 0;
  }
  return t;
}

export function swapText(n: i64): i64 {
  const date = read("(\\d{4})-(\\d{2})-(\\d{2})", "g");
  return log(n).replace(date, (found) => `${found}!`).length;
}

export function absentText(n: i64): i64 {
  return log(n).search(read("fail(ed|ure)", ""));
}

export function readText(n: i64): i64 {
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += read("^(\\d{4})-(\\d{2})|word|[a-z]+$", "").source.length;
  }
  return t;
}
