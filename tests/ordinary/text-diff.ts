export type DiffKind = "kept" | "added" | "removed";

export interface DiffLine {
  kind: DiffKind;
  text: string;
}

function splitLines(text: string): string[] {
  return text === "" ? [] : text.split(/\r?\n/);
}

function buildLengths(before: readonly string[], after: readonly string[]): number[][] {
  const lengths = Array.from({ length: before.length + 1 }, () =>
    new Array<number>(after.length + 1).fill(0),
  );

  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      lengths[i][j] =
        before[i] === after[j]
          ? lengths[i + 1][j + 1] + 1
          : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
    }
  }

  return lengths;
}

export function diffLines(beforeText: string, afterText: string): DiffLine[] {
  const before = splitLines(beforeText);
  const after = splitLines(afterText);
  const lengths = buildLengths(before, after);
  const result: DiffLine[] = [];

  let i = 0;
  let j = 0;
  while (i < before.length && j < after.length) {
    if (before[i] === after[j]) {
      result.push({ kind: "kept", text: before[i] });
      i++;
      j++;
    } else if (lengths[i + 1][j] >= lengths[i][j + 1]) {
      result.push({ kind: "removed", text: before[i] });
      i++;
    } else {
      result.push({ kind: "added", text: after[j] });
      j++;
    }
  }

  return [
    ...result,
    ...before.slice(i).map((text): DiffLine => ({ kind: "removed", text })),
    ...after.slice(j).map((text): DiffLine => ({ kind: "added", text })),
  ];
}
