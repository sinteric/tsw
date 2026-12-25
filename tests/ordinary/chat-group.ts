export interface Message {
  id: string;
  author: string;
  text: string;
  sentAt: Date;
}

export type DisplayItem =
  | { type: "day"; date: string }
  | { type: "unread"; count: number }
  | { type: "group"; author: string; messages: Message[] };

const GROUP_WINDOW_MS = 5 * 60 * 1000;

function dayKey(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function belongsToGroup(message: Message, previous: Message): boolean {
  return (
    message.author === previous.author &&
    message.sentAt.getTime() - previous.sentAt.getTime() <= GROUP_WINDOW_MS
  );
}

export function groupMessages(messages: readonly Message[], lastReadAt?: Date): DisplayItem[] {
  const sorted = [...messages].sort((a, b) => a.sentAt.getTime() - b.sentAt.getTime());
  const firstUnread = lastReadAt
    ? sorted.findIndex((message) => message.sentAt > lastReadAt)
    : sorted.length > 0
      ? 0
      : -1;

  const items: DisplayItem[] = [];
  let currentDay: string | undefined;

  sorted.forEach((message, index) => {
    const day = dayKey(message.sentAt);
    if (day !== currentDay) {
      items.push({ type: "day", date: day });
      currentDay = day;
    }

    if (index === firstUnread) {
      items.push({ type: "unread", count: sorted.length - index });
    }

    const last = items.at(-1);
    if (last?.type === "group" && belongsToGroup(message, last.messages[last.messages.length - 1])) {
      last.messages.push(message);
    } else {
      items.push({ type: "group", author: message.author, messages: [message] });
    }
  });

  return items;
}
