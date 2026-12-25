export type Folder = "inbox" | "archive" | "sent";

export interface Mail {
  readonly id: string;
  readonly from: string;
  readonly subject: string;
  readonly body: string;
  readonly folder: Folder;
  readonly starred: boolean;
  readonly read: boolean;
}

export interface InboxState {
  readonly mails: readonly Mail[];
  readonly selectedId: string | null;
  readonly folder: Folder;
  readonly search: string;
}

export type Action =
  | { type: "select"; id: string }
  | { type: "archive"; id: string }
  | { type: "star"; id: string }
  | { type: "search"; text: string }
  | { type: "openFolder"; folder: Folder };

export function visibleMails({ mails, folder, search }: InboxState): Mail[] {
  const query = search.trim().toLowerCase();
  return mails.filter(
    (mail) =>
      mail.folder === folder &&
      [mail.from, mail.subject, mail.body].some((field) => field.toLowerCase().includes(query)),
  );
}

function updateMail(
  mails: readonly Mail[],
  id: string,
  update: (mail: Mail) => Partial<Mail>,
): Mail[] {
  return mails.map((mail) => (mail.id === id ? { ...mail, ...update(mail) } : mail));
}

export function reduce(state: InboxState, action: Action): InboxState {
  switch (action.type) {
    case "select":
      return {
        ...state,
        selectedId: action.id,
        mails: updateMail(state.mails, action.id, () => ({ read: true })),
      };
    case "archive": {
      const visible = visibleMails(state);
      const index = visible.findIndex((mail) => mail.id === action.id);
      const mails = updateMail(state.mails, action.id, () => ({ folder: "archive" }));
      if (state.selectedId !== action.id || state.folder === "archive") {
        return { ...state, mails };
      }
      const next = index < 0 ? undefined : (visible[index + 1] ?? visible[index - 1]);
      return { ...state, mails, selectedId: next?.id ?? null };
    }
    case "star":
      return {
        ...state,
        mails: updateMail(state.mails, action.id, (mail) => ({ starred: !mail.starred })),
      };
    case "search":
      return { ...state, search: action.text };
    case "openFolder":
      return { ...state, folder: action.folder, selectedId: null, search: "" };
  }
}
