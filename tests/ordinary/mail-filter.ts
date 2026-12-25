export interface Mail {
  from: string;
  to: string[];
  subject: string;
  body: string;
  unread: boolean;
  starred: boolean;
}

type Predicate = (mail: Mail) => boolean;

const includes = (haystack: string, needle: string): boolean =>
  haystack.toLowerCase().includes(needle);

function toPredicate(term: string): Predicate {
  if (term === "is:unread") return (mail) => mail.unread;
  if (term === "is:starred") return (mail) => mail.starred;
  if (term.startsWith("from:")) {
    const value = term.slice("from:".length);
    return (mail) => includes(mail.from, value);
  }
  if (term.startsWith("to:")) {
    const value = term.slice("to:".length);
    return (mail) => mail.to.some((recipient) => includes(recipient, value));
  }
  return (mail) => includes(mail.subject, term) || includes(mail.body, term);
}

export function filterMails(mails: readonly Mail[], query: string): Mail[] {
  const predicates = query.toLowerCase().split(/\s+/).filter(Boolean).map(toPredicate);
  return mails.filter((mail) => predicates.every((matches) => matches(mail)));
}
