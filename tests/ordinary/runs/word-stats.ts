export function demo(n: i64): string {
  const texts = [
    "",
    "One line. Two lines!",
    "It's a state-of-the-art test… isn't it?\n\nA second paragraph with 가나다 and 42 numbers.",
    "\n \n...\n\n",
  ];
  return texts
    .map((text) => {
      const s = textStats(text.repeat(n % 3 === 0 ? 1 : 2));
      return `${s.characters} ${s.words} ${s.sentences} ${s.paragraphs} ${s.readingMinutes} ${s.longestWords.join("+")}`;
    })
    .join("|");
}
