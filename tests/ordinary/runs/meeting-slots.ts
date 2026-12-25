
export function demo(a: i64, b: i64): string {
  const at = (n: i64): number => toF64(9 * 60 + (n % 400));
  const busy: Interval[] = [
    { start: at(b), end: at(b) + 30 },
    { start: at(a), end: at(a) + 45 },
    { start: at(a) + 40, end: at(a) + 60 },
  ];
  const free = findFreeSlots(busy, { start: 540, end: 1080 }, 20);
  return free.map(({ start, end }) => `${start}-${end}`).join(" ");
}
