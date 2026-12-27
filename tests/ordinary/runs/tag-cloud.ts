export function cloud(n: i64): string {
  const notes: Note[] = [
    { tags: ["Work", "work ", "Émile", "zebra"] },
    { tags: ["work", "émile", "", "Zoë", "apple"] },
    { tags: ["Apple", "나무", "work", "zebra"] },
    { tags: ["가방", "Apple"] },
  ];
  const kept = notes.slice(0, n);
  const show = (tags: readonly CloudTag[]) =>
    tags.map((t) => `${t.tag} ${t.count} ${t.weight}`).join("|");
  return `${show(tagCloud(kept))}/${show(tagCloud(kept, 3))}`;
}
