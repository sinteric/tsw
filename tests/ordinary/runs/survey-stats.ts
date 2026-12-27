export function surveyed(n: i64, many: i64): string {
  const departments = ["ops", "design", "12"];
  const answers: Answer[] = [];
  for (let i = 0; i < many % 40; i++) {
    const k = Math.abs((n + i * 7) % 5);
    const score = k === 0 ? 1 : k === 1 ? 2 : k === 2 ? 3 : k === 3 ? 4 : 5;
    answers.push({ department: departments[i % 3] ?? "ops", score });
  }
  const { overall, byDepartment } = summarizeSurvey(answers);
  const shown = ({ total, counts, mean, median, standardDeviation }: Stats): string =>
    `${total} [${Object.values(counts).join()}] ${mean ?? "-"} ${median ?? "-"} ${standardDeviation ?? "-"}`;
  const each = Object.entries(byDepartment).map(([name, stats]) => `${name}: ${shown(stats)}`);
  return [shown(overall), ...each].join("; ");
}
