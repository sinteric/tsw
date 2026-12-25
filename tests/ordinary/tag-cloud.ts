export interface Note {
  tags: readonly string[];
}

export interface CloudTag {
  tag: string;
  count: number;
  weight: number;
}

export function tagCloud(notes: readonly Note[], limit = 10): CloudTag[] {
  const spellingsByKey = new Map<string, Map<string, number>>();

  for (const tag of notes.flatMap((note) => note.tags)) {
    const spelling = tag.trim();
    if (!spelling) continue;
    const key = spelling.toLowerCase();
    const spellings = spellingsByKey.get(key) ?? new Map<string, number>();
    spellings.set(spelling, (spellings.get(spelling) ?? 0) + 1);
    spellingsByKey.set(key, spellings);
  }

  const top = [...spellingsByKey.values()]
    .map((spellings) => {
      const entries = [...spellings];
      const [tag] = entries.reduce((best, entry) => (entry[1] > best[1] ? entry : best));
      const count = entries.reduce((sum, [, n]) => sum + n, 0);
      return { tag, count };
    })
    .sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag))
    .slice(0, limit);

  const max = top[0]?.count ?? 0;
  const min = top[top.length - 1]?.count ?? 0;

  return top.map(({ tag, count }) => ({
    tag,
    count,
    weight: max === min ? 3 : 1 + Math.round((4 * (count - min)) / (max - min)),
  }));
}
