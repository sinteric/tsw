export function demo(n: i64): string {
  const texts = [
    "",
    "name,city\nMin,Seoul\n\nJo,\"New York, NY\"\r\n",
    "\uFEFFa,b,a\n1,2,3\n\"x \"\"y\"\"\",\"two\nlines\",z\nshort\n",
    "only,a header",
  ];
  const { records, errors } = parseCsv(texts[n % 4] ?? "");
  const rows = records.map((r) => Object.entries(r).map(([k, v]) => `${k}=${v}`).join("&"));
  return `${rows.join("|")} ${errors.map((e) => `${e.line}:${e.expected}:${e.actual}`).join()}`;
}
