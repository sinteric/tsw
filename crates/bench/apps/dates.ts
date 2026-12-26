function start(): Temporal.PlainDate {
  return Temporal.PlainDate.from("2026-01-31");
}

export function addDays(n: i64): i64 {
  let day = start();
  let sum = 0;
  for (let i = 0; i < n; i++) {
    day = day.add({ days: 1 });
    sum += day.day;
  }
  return sum;
}

export function addMonths(n: i64): i64 {
  const first = start();
  let sum = 0;
  for (let i = 0; i < n; i++) sum += first.add({ months: i % 1000 }).day;
  return sum;
}

export function readText(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) sum += Temporal.PlainDate.from(i % 2 === 0 ? "2026-03-01" : "2024-02-29").day;
  return sum;
}

export function writeText(n: i64): i64 {
  const first = start();
  let sum = 0;
  for (let i = 0; i < n; i++) sum += first.toString().length;
  return sum;
}

export function monthsApart(n: i64): i64 {
  const first = start();
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const other = new Temporal.PlainDate(2000 + (i % 50), 3, 15);
    sum += first.until(other, { largestUnit: "month" }).months;
  }
  return sum;
}

export function zonedDays(n: i64): i64 {
  let at = start().toZonedDateTime("Asia/Seoul");
  let sum = 0;
  for (let i = 0; i < n; i++) {
    at = at.add({ days: 1 });
    sum += at.hour + at.day;
  }
  return sum;
}
