export interface OptionResult {
  option: string;
  votes: number;
  percentage: number;
}

export interface PollResults {
  results: OptionResult[];
  totalVotes: number;
  winners: string[];
}

export class Poll {
  readonly #options: readonly string[];
  readonly #votes = new Map<string, string>();
  #closed = false;

  constructor(options: readonly string[]) {
    if (options.length < 2 || new Set(options).size !== options.length) {
      throw new Error("A poll needs at least two distinct options");
    }
    this.#options = [...options];
  }

  get isClosed(): boolean {
    return this.#closed;
  }

  vote(person: string, option: string): void {
    if (this.#closed) throw new Error("The poll is closed");
    if (!this.#options.includes(option)) throw new Error(`Unknown option: ${option}`);
    this.#votes.set(person, option);
  }

  close(): void {
    this.#closed = true;
  }

  results(): PollResults {
    const counts = new Map(this.#options.map((option) => [option, 0]));
    for (const option of this.#votes.values()) {
      counts.set(option, (counts.get(option) ?? 0) + 1);
    }

    const totalVotes = this.#votes.size;
    const shares = [...counts].map(([option, votes]) => {
      const scaled = votes * 100;
      return {
        option,
        votes,
        percentage: totalVotes ? Math.floor(scaled / totalVotes) : 0,
        remainder: totalVotes ? scaled % totalVotes : 0,
      };
    });

    if (totalVotes) {
      const leftover = 100 - shares.reduce((sum, share) => sum + share.percentage, 0);
      shares
        .toSorted((a, b) => b.remainder - a.remainder)
        .slice(0, leftover)
        .forEach((share) => share.percentage++);
    }

    const best = Math.max(...shares.map((share) => share.votes));

    return {
      results: shares.map(({ option, votes, percentage }) => ({ option, votes, percentage })),
      totalVotes,
      winners: totalVotes
        ? shares.filter((share) => share.votes === best).map((share) => share.option)
        : [],
    };
  }
}
