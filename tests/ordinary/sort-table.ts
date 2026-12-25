export type Cell = string | number | Date | null | undefined;

export type Row = Record<string, Cell>;

export interface SortKey<R extends Row> {
  column: keyof R;
  direction: "asc" | "desc";
}

export interface Page<R> {
  rows: R[];
  page: number;
  totalPages: number;
}

const isEmpty = (value: Cell): value is null | undefined | "" =>
  value === null ||
  value === undefined ||
  value === "" ||
  (typeof value === "number" && Number.isNaN(value)) ||
  (value instanceof Date && Number.isNaN(value.getTime()));

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

const compareValues = (a: Cell, b: Cell): number => {
  if (typeof a === "number" && typeof b === "number") return a - b;
  if (a instanceof Date && b instanceof Date) return a.getTime() - b.getTime();
  return collator.compare(String(a), String(b));
};

const comparator =
  <R extends Row>(keys: readonly SortKey<R>[]) =>
  (left: R, right: R): number => {
    for (const { column, direction } of keys) {
      const a = left[column] as Cell;
      const b = right[column] as Cell;
      const aEmpty = isEmpty(a);
      const bEmpty = isEmpty(b);

      if (aEmpty || bEmpty) {
        if (aEmpty && bEmpty) continue;
        return aEmpty ? 1 : -1;
      }

      const result = compareValues(a, b);
      if (result !== 0) return direction === "asc" ? result : -result;
    }
    return 0;
  };

export function sortAndPage<R extends Row>(
  rows: readonly R[],
  keys: readonly SortKey<R>[],
  page: number,
  pageSize: number,
): Page<R> {
  if (!Number.isInteger(pageSize) || pageSize < 1) {
    throw new RangeError("pageSize must be a positive integer");
  }

  const totalPages = Math.ceil(rows.length / pageSize);
  const current = Math.min(Math.max(1, Math.trunc(page) || 1), Math.max(1, totalPages));
  const start = (current - 1) * pageSize;

  return {
    rows: rows.toSorted(comparator(keys)).slice(start, start + pageSize),
    page: current,
    totalPages,
  };
}
