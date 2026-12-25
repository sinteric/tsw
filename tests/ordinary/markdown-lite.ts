export type Span =
  | { type: "text"; text: string }
  | { type: "bold"; text: string }
  | { type: "code"; text: string };

export type Block =
  | { type: "heading"; level: 1 | 2 | 3; text: string }
  | { type: "bulletList"; items: string[] }
  | { type: "numberedList"; items: string[] }
  | { type: "codeBlock"; language: string; code: string }
  | { type: "paragraph"; spans: Span[] };

const FENCE = /^```\s*(\S*)\s*$/;
const HEADING = /^(#{1,3})\s+(.*)$/;
const BULLET = /^\s*[-*+]\s+(.*)$/;
const NUMBERED = /^\s*\d+[.)]\s+(.*)$/;
const INLINE = /`([^`]+)`|\*\*(.+?)\*\*/g;

function parseSpans(text: string): Span[] {
  const spans: Span[] = [];
  let last = 0;
  for (const match of text.matchAll(INLINE)) {
    const [whole, code, bold = ""] = match;
    if (match.index > last) spans.push({ type: "text", text: text.slice(last, match.index) });
    spans.push(code !== undefined ? { type: "code", text: code } : { type: "bold", text: bold });
    last = match.index + whole.length;
  }
  if (last < text.length) spans.push({ type: "text", text: text.slice(last) });
  return spans;
}

const startsBlock = (line: string): boolean =>
  [FENCE, HEADING, BULLET, NUMBERED].some((pattern) => pattern.test(line));

export function parseMarkdown(source: string): Block[] {
  const lines = source.split(/\r?\n/);
  const blocks: Block[] = [];
  let i = 0;

  const takeItems = (pattern: RegExp): string[] => {
    const items: string[] = [];
    let match: RegExpExecArray | null;
    while (i < lines.length && (match = pattern.exec(lines[i]!))) {
      items.push(match[1]!);
      i++;
    }
    return items;
  };

  while (i < lines.length) {
    const line = lines[i]!;
    const fence = FENCE.exec(line);
    const heading = HEADING.exec(line);

    if (line.trim() === "") {
      i++;
    } else if (fence) {
      const code: string[] = [];
      for (i++; i < lines.length && lines[i]!.trim() !== "```"; i++) {
        code.push(lines[i]!);
      }
      i++;
      blocks.push({ type: "codeBlock", language: fence[1]!, code: code.join("\n") });
    } else if (heading) {
      const level = heading[1]!.length as 1 | 2 | 3;
      blocks.push({ type: "heading", level, text: heading[2]!.trim() });
      i++;
    } else if (BULLET.test(line)) {
      blocks.push({ type: "bulletList", items: takeItems(BULLET) });
    } else if (NUMBERED.test(line)) {
      blocks.push({ type: "numberedList", items: takeItems(NUMBERED) });
    } else {
      const paragraph = [line.trim()];
      for (i++; i < lines.length && lines[i]!.trim() !== "" && !startsBlock(lines[i]!); i++) {
        paragraph.push(lines[i]!.trim());
      }
      blocks.push({ type: "paragraph", spans: parseSpans(paragraph.join(" ")) });
    }
  }
  return blocks;
}
