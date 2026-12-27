export function found(n: i64, text: string): string {
  const mails: Mail[] = [
    { from: "Ann <ann@x.io>", to: ["bob@x.io"], subject: "Plan", body: text, unread: true, starred: false },
    { from: "bob@x.io", to: ["ann@x.io", "cy@x.io"], subject: "Re: plan", body: "ok", unread: false, starred: true },
    { from: "cy@x.io", to: [], subject: "", body: "Lunch plan?", unread: true, starred: true },
  ];
  const queries = ["", "  plan ", "is:unread", "is:starred plan", "FROM:ann", "to:x.io is:unread", `${text} plan`];
  const query = queries[n % 7] ?? text;
  return filterMails(mails, query).map((m) => m.from).join();
}
