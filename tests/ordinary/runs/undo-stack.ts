export function edited(n: i64, text: string): string {
  const editor = new Editor(text);
  const seen: string[] = [];
  const edits: Edit[] = [
    { start: 0, end: 0, text: "one " },
    { start: 1, end: 3, text: "" },
    { start: 2, end: n, text: "two" },
  ];
  for (const edit of edits) {
    try {
      editor.apply(edit);
    } catch (e) {
      seen.push(`${e}`);
    }
    seen.push(editor.text);
  }
  while (editor.undo()) seen.push(editor.text);
  editor.redo();
  return `${seen.join("|")} ${editor.text} ${editor.canUndo} ${editor.canRedo}`;
}
