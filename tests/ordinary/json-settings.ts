const THEMES = ["light", "dark", "system"] as const;

export type Theme = (typeof THEMES)[number];

export interface Settings {
  theme: Theme;
  fontSize: number;
  pinned: string[];
}

export interface LoadResult {
  settings: Settings;
  replaced: (keyof Settings)[];
}

const MIN_FONT_SIZE = 8;
const MAX_FONT_SIZE = 72;

const defaults = (): Settings => ({ theme: "system", fontSize: 14, pinned: [] });

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const isTheme = (value: unknown): value is Theme =>
  THEMES.some((theme) => theme === value);

const isFontSize = (value: unknown): value is number =>
  typeof value === "number" && value >= MIN_FONT_SIZE && value <= MAX_FONT_SIZE;

const isStringArray = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === "string");

const parseObject = (text: string): Record<string, unknown> => {
  try {
    const value: unknown = JSON.parse(text);
    return isRecord(value) ? value : {};
  } catch {
    return {};
  }
};

export function readSettings(text: string): LoadResult {
  const source = parseObject(text);
  const fallback = defaults();
  const replaced: (keyof Settings)[] = [];

  const pick = <K extends keyof Settings>(
    key: K,
    isValid: (value: unknown) => value is Settings[K],
  ): Settings[K] => {
    const value = source[key];
    if (isValid(value)) return value;
    replaced.push(key);
    return fallback[key];
  };

  const settings: Settings = {
    theme: pick("theme", isTheme),
    fontSize: pick("fontSize", isFontSize),
    pinned: pick("pinned", isStringArray),
  };

  return { settings, replaced };
}

export function writeSettings(settings: Settings): string {
  return JSON.stringify(settings, null, 2);
}
