const ACCRUAL_PER_MONTH = 1.25;

export type YearMonth = `${number}-${number}`;

export interface LeaveRequest {
  month: YearMonth;
  days: number;
}

export interface MonthBalance {
  month: YearMonth;
  accrued: number;
  taken: number;
  balance: number;
}

export interface Refusal {
  request: LeaveRequest;
  reason: string;
}

export interface LeaveReport {
  months: MonthBalance[];
  refused: Refusal[];
}

const toIndex = (value: YearMonth): number => {
  const match = /^(\d{4})-(\d{2})$/.exec(value);
  const year = Number(match?.[1]);
  const month = Number(match?.[2]);
  if (!match || month < 1 || month > 12) {
    throw new RangeError(`Invalid month: ${value}`);
  }
  return year * 12 + month - 1;
};

const fromIndex = (index: number): YearMonth => {
  const year = Math.floor(index / 12);
  const month = String((index % 12) + 1).padStart(2, "0");
  return `${year}-${month}` as YearMonth;
};

const isHalfDayStep = (days: number): boolean =>
  days > 0 && Number.isInteger(days * 2);

export function leaveBalances(
  start: YearMonth,
  end: YearMonth,
  requests: readonly LeaveRequest[],
): LeaveReport {
  const first = toIndex(start);
  const last = toIndex(end);
  const months: MonthBalance[] = [];
  const refused: Refusal[] = [];
  const byMonth = new Map<number, LeaveRequest[]>();

  for (const request of requests) {
    const index = toIndex(request.month);
    if (!isHalfDayStep(request.days)) {
      refused.push({ request, reason: "Leave must be in whole or half days" });
    } else if (index < first || index > last) {
      refused.push({ request, reason: "Month is outside the period" });
    } else {
      byMonth.set(index, [...(byMonth.get(index) ?? []), request]);
    }
  }

  let balance = 0;
  for (let index = first; index <= last; index++) {
    balance += ACCRUAL_PER_MONTH;
    let taken = 0;
    for (const request of byMonth.get(index) ?? []) {
      if (request.days > balance) {
        refused.push({ request, reason: `Only ${balance} days available` });
        continue;
      }
      balance -= request.days;
      taken += request.days;
    }
    months.push({ month: fromIndex(index), accrued: ACCRUAL_PER_MONTH, taken, balance });
  }

  return { months, refused };
}
