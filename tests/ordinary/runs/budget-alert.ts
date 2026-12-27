export function budgets(day: i64, spent: i64): string {
  const rows = [
    { category: "food", budget: 400, spent: spent / 4 },
    { category: "rent", budget: 0, spent: 12.35 },
    { category: "fun", budget: 100.5, spent: 80.4 },
  ];
  try {
    const all = checkBudgets(rows, day, 30);
    return all.map((s) => `${s.category} ${s.level} ${s.remaining} ${s.projected}`).join("; ");
  } catch (e) {
    return e instanceof RangeError ? `${e}` : "other";
  }
}
