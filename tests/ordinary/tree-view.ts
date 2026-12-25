export interface File {
  kind: "file";
  name: string;
  size: number;
}

export interface Folder {
  kind: "folder";
  name: string;
  children: TreeNode[];
}

export type TreeNode = File | Folder;

export interface Row {
  path: string;
  name: string;
  kind: TreeNode["kind"];
  depth: number;
}

export function visibleRows(root: Folder, open: ReadonlySet<string>): Row[] {
  const walk = (folder: Folder, prefix: string, depth: number): Row[] =>
    folder.children.flatMap((node) => {
      const path = prefix ? `${prefix}/${node.name}` : node.name;
      const row: Row = { path, name: node.name, kind: node.kind, depth };
      return node.kind === "folder" && open.has(path)
        ? [row, ...walk(node, path, depth + 1)]
        : [row];
    });
  return walk(root, "", 0);
}

export function findFile(root: Folder, path: string): File | undefined {
  let node: TreeNode | undefined = root;
  for (const part of path.split("/").filter(Boolean)) {
    if (node?.kind !== "folder") return undefined;
    node = node.children.find((child) => child.name === part);
  }
  return node?.kind === "file" ? node : undefined;
}

export function sizeOf(node: TreeNode): number {
  return node.kind === "file"
    ? node.size
    : node.children.reduce((total, child) => total + sizeOf(child), 0);
}
