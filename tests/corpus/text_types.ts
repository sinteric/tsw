type YearMonth = `${number}-${number}`;
type RowId = `row-${i64}`;
type Side = `${"top" | "bottom"}-${"left" | "right"}`;
type Route = `/${string}` | "home";
interface Entry {
  month: YearMonth;
  id: RowId;
  next: YearMonth | null;
}

export function monthOf(year: i64, month: i64): YearMonth {
  return `${year}-${month}`;
}
export function padded(year: i64, month: i64): string {
  const m = String(month).padStart(2, "0");
  const ym = `${year}-${m}` as YearMonth;
  return ym;
}
export function id(n: i64): string {
  const row: RowId = `row-${n}`;
  const e: Entry = { month: "2024-01", id: row, next: null };
  e.next = `${e.id.length}-${n}`;
  return `${e.month} ${e.id} ${e.next}`;
}
function corner(s: Side): string {
  switch (s) {
    case "top-left":
      return "1";
    case "top-right":
      return "2";
    case "bottom-left":
      return "3";
    case "bottom-right":
      return "4";
  }
}
export function corners(b: boolean): string {
  const v = b ? "top" : "bottom";
  const s: Side = `${v}-left`;
  return corner(s) + corner("top-right");
}
function open(r: Route): string {
  if (r === "home") return "H";
  return r.slice(1);
}
export function routes(n: i64): string {
  const rs: Route[] = ["home", "/a", `/${n}`];
  return rs.map((r) => open(r)).join(",");
}
export function bad(n: i64): string {
  const t = "a" + String(n);
  return (t as YearMonth) + "!";
}
