export interface Note {
  text: string;
  updatedAt: number;
}

export interface Contact {
  name: string;
  emails: string[];
  phones: string[];
  note?: Note;
}

function uniqueBy(values: readonly string[], key: (value: string) => string): string[] {
  const seen = new Map<string, string>();
  for (const value of values) {
    const id = key(value);
    if (!seen.has(id)) seen.set(id, value);
  }
  return [...seen.values()];
}

const emailKey = (email: string): string => email.trim().toLowerCase();

const phoneKey = (phone: string): string => phone.replace(/[^\d+]/g, "");

function merge(group: readonly Contact[]): Contact {
  const name = group.reduce(
    (longest, contact) => (contact.name.length > longest.length ? contact.name : longest),
    "",
  );
  const note = group
    .flatMap((contact) => contact.note ?? [])
    .sort((a, b) => b.updatedAt - a.updatedAt)[0];
  return {
    name,
    emails: uniqueBy(group.flatMap((contact) => contact.emails), emailKey),
    phones: uniqueBy(group.flatMap((contact) => contact.phones), phoneKey),
    ...(note && { note }),
  };
}

export function mergeContacts(contacts: readonly Contact[]): Contact[] {
  const parents = contacts.map((_, i) => i);

  const find = (i: number): number => {
    const parent = parents[i]!;
    if (parent === i) return i;
    const root = find(parent);
    parents[i] = root;
    return root;
  };

  const owners = new Map<string, number>();
  contacts.forEach((contact, i) => {
    for (const email of contact.emails) {
      const key = emailKey(email);
      const owner = owners.get(key);
      if (owner === undefined) {
        owners.set(key, i);
      } else {
        parents[find(i)] = find(owner);
      }
    }
  });

  const groups = new Map<number, Contact[]>();
  contacts.forEach((contact, i) => {
    const root = find(i);
    const group = groups.get(root);
    if (group) group.push(contact);
    else groups.set(root, [contact]);
  });

  return [...groups.values()].map(merge);
}
