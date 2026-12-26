export function Uint8Array_fromBase64_alphabet_5(): void {
  parseBase64('x-_y');
}

export function Uint8Array_fromBase64_last_chunk_handling_17(): void {
  parseBase64('ZXhhZg=');
}

export function Uint8Array_fromBase64_last_chunk_handling_21(): void {
  parseBase64('ZXhhZg===');
}

export function Uint8Array_fromBase64_last_chunk_invalid_1(): void {
  parseBase64('A');
}

export function Uint8Array_fromBase64_last_chunk_invalid_5(): void {
  parseBase64('ABCDA');
}

export function Uint8Array_fromBase64_last_chunk_invalid_9(): void {
  parseBase64('AA=');
}

export function Uint8Array_fromBase64_option_coercion_4() {
  let toStringCalls = 0;
  return toStringCalls;
}
