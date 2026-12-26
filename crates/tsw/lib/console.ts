function tsw$console$shown<T>(x: T | null): string {
  return x == null ? "null" : String(x);
}
