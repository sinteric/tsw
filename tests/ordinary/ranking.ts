export interface Player {
  id: string;
  name: string;
  points: number;
  wins: number;
}

export interface RankedPlayer extends Player {
  rank: number;
  change: number | null;
}

const byStanding = (a: Player, b: Player): number =>
  b.points - a.points || b.wins - a.wins || a.name.localeCompare(b.name);

export function rankPlayers(
  players: readonly Player[],
  previous: readonly RankedPlayer[] = [],
): RankedPlayer[] {
  const previousRanks = new Map(previous.map((p) => [p.id, p.rank]));
  const ranked: RankedPlayer[] = [];

  for (const [index, player] of players.toSorted(byStanding).entries()) {
    const above = ranked[index - 1];
    const rank =
      above && above.points === player.points && above.wins === player.wins
        ? above.rank
        : index + 1;
    const before = previousRanks.get(player.id);
    ranked.push({
      ...player,
      rank,
      change: before === undefined ? null : before - rank,
    });
  }

  return ranked;
}

export function formatChange(change: number | null): string {
  if (change === null) return "new";
  if (change === 0) return "–";
  return change > 0 ? `▲${change}` : `▼${-change}`;
}
