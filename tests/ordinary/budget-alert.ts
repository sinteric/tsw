export interface CategoryBudget {
  category: string;
  budget: number;
  spent: number;
}

export type Level = "fine" | "near" | "over";

export interface BudgetStatus {
  category: string;
  level: Level;
  remaining: number;
  projected: number;
}

const NEAR_THRESHOLD = 0.8;

const toCents = (amount: number): number => Math.round(amount * 100);

const levelFor = (spent: number, budget: number): Level => {
  if (spent > budget) return "over";
  if (budget > 0 && spent >= budget * NEAR_THRESHOLD) return "near";
  return "fine";
};

export function checkBudgets(
  categories: readonly CategoryBudget[],
  day: number,
  daysInMonth: number,
): BudgetStatus[] {
  if (!Number.isInteger(day) || !Number.isInteger(daysInMonth) || day < 1 || day > daysInMonth) {
    throw new RangeError(`Invalid day ${day} of ${daysInMonth}`);
  }

  return categories.map(({ category, budget, spent }) => {
    const budgetCents = toCents(budget);
    const spentCents = toCents(spent);
    return {
      category,
      level: levelFor(spentCents, budgetCents),
      remaining: (budgetCents - spentCents) / 100,
      projected: Math.round((spentCents * daysInMonth) / day) / 100,
    };
  });
}
