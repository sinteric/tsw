export function attempts(n: i64): string {
  const limiter = new RateLimiter(2, 100);
  const lines: string[] = [];
  for (const [i, person] of ["ann", "ann", "bob", "ann", "ann", "bob"].entries()) {
    const { allowed, nextAllowedAt } = limiter.attempt(person, toF64(i * n * 7));
    lines.push(`${person} ${allowed} ${nextAllowedAt}`);
  }
  return lines.join("; ");
}

export function refusedLimit(n: i64): string {
  try {
    new RateLimiter(toF64(n), toF64(n - 2));
    return "ok";
  } catch (e) {
    return `${e}`;
  }
}
