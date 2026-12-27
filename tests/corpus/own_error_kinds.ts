class RangeError extends Error {
  readonly from: i64;
  constructor(from: i64) {
    super("own");
    this.from = from;
  }
}

export function own(n: i64): string {
  try {
    throw new RangeError(n);
  } catch (e) {
    return e instanceof RangeError ? `${e.name} ${e.message} ${e.from}` : "";
  }
}

export function dates(text: string): boolean {
  try {
    return Temporal.PlainDate.from(text).day > 0;
  } catch (e) {
    return e instanceof RangeError;
  }
}
