export function used(n: i64, text: string): string {
  const mail = (id: string, folder: Folder): Mail => ({
    id,
    from: `${id}@x.io`,
    subject: `About ${id}`,
    body: text,
    folder,
    starred: false,
    read: false,
  });
  let state: InboxState = {
    mails: [mail("a", "inbox"), mail("b", "inbox"), mail("c", "archive"), mail("d", "inbox")],
    selectedId: null,
    folder: "inbox",
    search: "",
  };
  const ids = ["a", "b", "d", "z"];
  const id = ids[n % 4] ?? "a";
  const actions: Action[] = [
    { type: "select", id },
    { type: "star", id },
    { type: "archive", id },
    { type: "search", text: " ABOUT " },
    { type: "archive", id: "b" },
    { type: "openFolder", folder: "archive" },
  ];
  const lines: string[] = [];
  for (const action of actions) {
    state = reduce(state, action);
    lines.push(`${state.selectedId ?? "-"} ${visibleMails(state).map((m) => m.id).join("")}`);
  }
  const marks = state.mails.map((m) => `${m.id}${m.read ? "r" : ""}${m.starred ? "s" : ""}`);
  return `${lines.join("; ")} ${marks.join()}`;
}
