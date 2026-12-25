export interface Decision {
  allowed: boolean;
  nextAllowedAt: number;
}

export class RateLimiter {
  readonly #limit: number;
  readonly #windowMs: number;
  readonly #history = new Map<string, number[]>();

  constructor(limit: number, windowMs: number) {
    if (!Number.isInteger(limit) || limit < 1) {
      throw new RangeError("limit must be a positive integer");
    }
    if (!(windowMs > 0)) {
      throw new RangeError("windowMs must be positive");
    }
    this.#limit = limit;
    this.#windowMs = windowMs;
  }

  attempt(person: string, time: number): Decision {
    const recent = (this.#history.get(person) ?? []).filter(
      (at) => at > time - this.#windowMs,
    );
    const allowed = recent.length < this.#limit;
    if (allowed) recent.push(time);
    this.#history.set(person, recent);

    const oldest = recent[0];
    const nextAllowedAt =
      recent.length < this.#limit || oldest === undefined
        ? time
        : oldest + this.#windowMs;

    return { allowed, nextAllowedAt };
  }
}
