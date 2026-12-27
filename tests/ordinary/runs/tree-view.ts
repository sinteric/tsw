function file(name: string, size: number): TreeNode {
  return { kind: "file", name, size };
}

function folder(name: string, children: TreeNode[]): Folder {
  return { kind: "folder", name, children };
}

function home(n: i64): Folder {
  const photos = folder("photos", [file("sea.png", 2.5), file("sky.png", 4)]);
  const docs = folder("docs", [file("plan.md", (n % 9) / 2), photos, folder("empty", [])]);
  return folder("home", [docs, file("notes.txt", 1)]);
}

export function rows(n: i64): string {
  const all = ["docs", "docs/photos", "docs/empty", "notes.txt"];
  const open = new Set(all.filter((_, i) => (n >> i) % 2 === 0));
  return visibleRows(home(n), open)
    .map((r) => `${" ".repeat(r.depth)}${r.name}:${r.kind}:${r.path}`)
    .join("\n");
}

export function found(n: i64): string {
  const paths = ["docs/plan.md", "docs/photos/sky.png", "docs", "docs/none", "notes.txt/more"];
  const file = findFile(home(n), paths[((n % 5) + 5) % 5]!);
  return file === null ? "none" : `${file.name} ${file.size}`;
}

export function size(n: i64): number {
  return sizeOf(home(n));
}
