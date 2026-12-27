const PARTS = ["a b", "가나", "x=1&y=2", "~!*()'-_.", "50% & more", "é/ü?#", "", "🎉 done", "a+b"];

export function encoded(i: i64): string {
  return encodeURIComponent(PARTS[i] ?? `part ${i}`);
}

export function roundTrip(i: i64, j: i64): string {
  const text = `${PARTS[i] ?? i}${PARTS[j] ?? j}`;
  const sent = encodeURIComponent(text);
  return decodeURIComponent(sent) === text ? sent : "changed";
}

export function encodedText(s: string): string {
  return encodeURIComponent(s);
}

export function decodedText(s: string): string {
  try {
    return decodeURIComponent(s);
  } catch (e) {
    return e instanceof URIError ? `${e.name}: ${e.message}` : "another error";
  }
}

const SENT = [
  "%41%42",
  "%ea%b0%80",
  "%EA%B0%80!",
  "a+b%20c",
  "%",
  "%4",
  "%zz",
  "%ff",
  "%c0%80",
  "%ed%a0%80",
  "%f4%90%80%80",
  "%f0%9f%8e%89",
  "%e2%82",
  "%e2%82x",
  "가%20나",
  "%25%2541",
];

export function received(i: i64): string {
  return decodedText(SENT[i % 16] ?? "none");
}

export function query(name: string, n: i64): string {
  const given: [string, string][] = [["name", name], ["n", `${n}`], ["a&b", "c=d"]];
  const text = given.map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(v)}`).join("&");
  const back = text.split("&").map((pair) => pair.split("=").map((p) => decodeURIComponent(p)).join(": "));
  return `${text} ${back.join(", ")}`;
}

export function uncaught(i: i64): string {
  return decodeURIComponent(SENT[i % 16] ?? "none");
}
