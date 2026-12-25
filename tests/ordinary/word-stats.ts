const WORDS_PER_MINUTE = 200;

export interface TextStats {
  characters: number;
  words: number;
  sentences: number;
  paragraphs: number;
  readingMinutes: number;
  longestWords: string[];
}

const WORD_PATTERN = /[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu;

const countNonEmpty = (parts: string[]): number =>
  parts.filter((part) => /[\p{L}\p{N}]/u.test(part)).length;

export function textStats(text: string): TextStats {
  const words: string[] = text.match(WORD_PATTERN) ?? [];
  const unique = new Map(words.map((word) => [word.toLowerCase(), word]));

  return {
    characters: [...text].length,
    words: words.length,
    sentences: countNonEmpty(text.split(/[.!?…]+(?=\s|$)|\n\s*\n/u)),
    paragraphs: countNonEmpty(text.split(/\n\s*\n/)),
    readingMinutes: Math.ceil(words.length / WORDS_PER_MINUTE),
    longestWords: [...unique.values()]
      .sort((a, b) => [...b].length - [...a].length)
      .slice(0, 5),
  };
}
