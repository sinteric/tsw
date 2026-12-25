export interface Interval {
  start: number;
  end: number;
}

export function findFreeSlots(
  busy: readonly Interval[],
  workingHours: Interval,
  minLength: number,
): Interval[] {
  const slots: Interval[] = [];
  let cursor = workingHours.start;

  const addSlot = (end: number): void => {
    if (end > cursor && end - cursor >= minLength) {
      slots.push({ start: cursor, end });
    }
  };

  for (const { start, end } of [...busy].sort((a, b) => a.start - b.start)) {
    if (start >= workingHours.end) break;
    addSlot(start);
    cursor = Math.max(cursor, end);
  }
  addSlot(workingHours.end);
  return slots;
}
