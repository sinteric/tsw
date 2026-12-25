export interface Color {
  r: number;
  g: number;
  b: number;
}

const BLACK: Color = { r: 0, g: 0, b: 0 };
const WHITE: Color = { r: 255, g: 255, b: 255 };

export function parseColor(text: string): Color {
  const match = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim());
  if (!match) {
    throw new Error(`Invalid color: ${text}`);
  }
  const digits = match[1];
  const hex = digits.length === 3 ? [...digits].map((digit) => digit + digit).join("") : digits;
  const value = parseInt(hex, 16);
  return { r: (value >> 16) & 0xff, g: (value >> 8) & 0xff, b: value & 0xff };
}

export function formatColor({ r, g, b }: Color): string {
  return `#${[r, g, b].map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function blend(from: Color, to: Color, amount: number): Color {
  const ratio = clamp(amount, 0, 1);
  const channel = (a: number, b: number) => Math.round(a + (b - a) * ratio);
  return {
    r: channel(from.r, to.r),
    g: channel(from.g, to.g),
    b: channel(from.b, to.b),
  };
}

export function lighten(color: string, percent: number): string {
  return formatColor(blend(parseColor(color), WHITE, percent / 100));
}

export function darken(color: string, percent: number): string {
  return formatColor(blend(parseColor(color), BLACK, percent / 100));
}

export function mix(first: string, second: string, secondPercent = 50): string {
  return formatColor(blend(parseColor(first), parseColor(second), secondPercent / 100));
}

function luminance({ r, g, b }: Color): number {
  const [red, green, blue] = [r, g, b].map((channel) => {
    const value = channel / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(first: Color, second: Color): number {
  const a = luminance(first);
  const b = luminance(second);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

export function contrastRatio(first: string, second: string): number {
  return contrast(parseColor(first), parseColor(second));
}

export function textColor(background: string): "#000000" | "#ffffff" {
  const color = parseColor(background);
  return contrast(color, BLACK) >= contrast(color, WHITE) ? "#000000" : "#ffffff";
}
