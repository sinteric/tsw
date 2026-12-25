export type Score = 1 | 2 | 3 | 4 | 5;

export interface Answer {
  department: string;
  score: Score;
}

export interface Stats {
  total: number;
  counts: Record<Score, number>;
  mean: number | null;
  median: number | null;
  standardDeviation: number | null;
}

export interface SurveyStats {
  overall: Stats;
  byDepartment: Record<string, Stats>;
}

function average(values: readonly number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function middle(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const half = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0 ? (sorted[half - 1] + sorted[half]) / 2 : sorted[half];
}

function computeStats(scores: readonly Score[]): Stats {
  const counts: Record<Score, number> = { 1: 0, 2: 0, 3: 0, 4: 0, 5: 0 };
  for (const score of scores) {
    counts[score]++;
  }

  if (scores.length === 0) {
    return { total: 0, counts, mean: null, median: null, standardDeviation: null };
  }

  const mean = average(scores);
  return {
    total: scores.length,
    counts,
    mean,
    median: middle(scores),
    standardDeviation: Math.sqrt(average(scores.map((score) => (score - mean) ** 2))),
  };
}

export function summarizeSurvey(answers: readonly Answer[]): SurveyStats {
  const scoresByDepartment = new Map<string, Score[]>();
  for (const { department, score } of answers) {
    const scores = scoresByDepartment.get(department);
    if (scores) {
      scores.push(score);
    } else {
      scoresByDepartment.set(department, [score]);
    }
  }

  return {
    overall: computeStats(answers.map((answer) => answer.score)),
    byDepartment: Object.fromEntries(
      [...scoresByDepartment].map(([department, scores]) => [department, computeStats(scores)]),
    ),
  };
}
