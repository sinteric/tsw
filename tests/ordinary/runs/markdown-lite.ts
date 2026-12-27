export function blocks(n: i64): string {
  const source = [
    "# Title here  ",
    "",
    "Some **bold** text",
    "over `two` lines",
    "- one",
    "* two",
    "",
    "1. first",
    "2) second",
    "#### not a heading",
    "```ts",
    "const a = 1;",
    "",
    "```",
    "### Last",
    "```",
    "open",
  ];
  const show = (b: Block): string => {
    switch (b.type) {
      case "heading":
        return `h${b.level} ${b.text}`;
      case "bulletList":
      case "numberedList":
        return `${b.type} ${b.items.join("+")}`;
      case "codeBlock":
        return `code ${b.language} ${b.code}`;
      case "paragraph":
        return b.spans.map((s) => `${s.type}:${s.text}`).join(",");
    }
  };
  const from = n < 0 ? 0 : n % 17;
  return parseMarkdown(source.slice(from).join(n % 2 === 0 ? "\n" : "\r\n")).map(show).join("|");
}
