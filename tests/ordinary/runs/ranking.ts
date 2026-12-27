export function ranks(n: i64): string {
  const names = ["Zoë", "adam", "Émile", "Adam", "나리", "eve"];
  const players = (round: i64): Player[] =>
    names.map((name, i) => ({
      id: `p${i}`,
      name,
      points: (i * round * 7) % 4,
      wins: (i + round) % 2,
    }));
  const before = rankPlayers(players(n).slice(1));
  const now = rankPlayers(players(n + 1), before);
  return now.map((p) => `${p.rank} ${p.name} ${formatChange(p.change)}`).join("|");
}
