export interface FillResult {
  text: string;
  missing: string[];
}

const PLACEHOLDER = /\{\{\s*([\w.-]+)\s*\}\}/g;

const lookup = (values: unknown, path: string): unknown =>
  path.split(".").reduce<unknown>(
    (current, key) =>
      typeof current === "object" && current !== null && Object.hasOwn(current, key)
        ? (current as Record<string, unknown>)[key]
        : undefined,
    values,
  );

export function fillTemplate(
  template: string,
  values: Readonly<Record<string, unknown>>,
): FillResult {
  const missing = new Set<string>();

  const text = template.replace(PLACEHOLDER, (_match, name: string) => {
    const value = lookup(values, name);
    if (value === undefined || value === null) {
      missing.add(name);
      return "";
    }
    return String(value);
  });

  return { text, missing: [...missing] };
}
