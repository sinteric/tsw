const line = (c: Contact): string =>
  `${c.name} <${c.emails.join()}> ${c.phones.join()} ${c.note?.text ?? "-"}`;

export function joined(n: i64): string {
  const all: Contact[] = [
    { name: "Ann", emails: ["ann@a.com"], phones: ["010-1234"] },
    {
      name: "Bo",
      emails: ["bo@b.com", "BO@b.com "],
      phones: [],
      note: { text: "old", updatedAt: 5 },
    },
    { name: "Ann Lee", emails: [" ANN@a.com", "al@a.com"], phones: ["0101234", "+82 2"] },
    { name: "Al", emails: ["al@a.com"], phones: [], note: { text: "new", updatedAt: n } },
    { name: "Cy", emails: [], phones: ["1"] },
    { name: "Alone", emails: ["AL@a.com"], phones: ["+822"], note: { text: "mid", updatedAt: 3 } },
  ];
  const kept = all.slice(n % 3);
  return `${mergeContacts(kept).map(line).join("; ")} | ${kept.map(line).join("; ")}`;
}
