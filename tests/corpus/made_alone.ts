class Seen {
  readonly words: string[] = [];
}

class Note {
  constructor(seen: Seen, word: string) {
    if (word.length > 4) throw new RangeError(`long ${word}`);
    seen.words.push(word);
  }
}

export function notes(n: i64): string {
  const seen = new Seen();
  try {
    new Note(seen, "a");
    new Note(seen, "b".repeat(n));
    new Note(seen, "c");
  } catch (e) {
    seen.words.push(`${e}`);
  }
  return seen.words.join();
}
