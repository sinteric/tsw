export function polled(n: i64): string {
  const poll = new Poll(["red", "green", "blue"]);
  const people = ["ann", "bob", "cy", "dee", "eve", "fay", "ann"];
  const options = ["red", "green", "blue"];
  for (const [i, person] of people.entries()) {
    if (i < n) poll.vote(person, options[(n * i + i) % 3] ?? "red");
  }
  poll.close();
  const { results, totalVotes, winners } = poll.results();
  const lines = results.map((r) => `${r.option} ${r.votes} ${r.percentage}`);
  return `${lines.join(", ")} of ${totalVotes}: ${winners.join()} ${poll.isClosed}`;
}

export function refusedVotes(n: i64): string {
  try {
    const poll = new Poll(n > 0 ? ["a", "b"] : ["a", "a"]);
    if (n > 5) poll.close();
    poll.vote("ann", n > 2 ? "b" : "c");
    return "ok";
  } catch (e) {
    return `${e}`;
  }
}
