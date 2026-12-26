export function encode(file: u8[]): string {
  return toBase64(file);
}
export function decode(text: string): u8[] {
  return parseBase64(text) ?? [];
}
export function read(file: u8[]): string {
  return parseUtf8(file) ?? "";
}
export function write(text: string): u8[] {
  return toUtf8(text);
}
export function pass(file: u8[]): u8[] {
  return file;
}
