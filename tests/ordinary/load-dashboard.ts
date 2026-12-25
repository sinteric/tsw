export interface Order {
  amount: number;
  placedAt: string;
}

export interface Customer {
  id: string;
  createdAt: string;
}

export interface Target {
  month: string;
  revenue: number;
}

declare function loadOrders(): Promise<Order[]>;
declare function loadCustomers(): Promise<Customer[]>;
declare function loadTargets(): Promise<Target[]>;

export interface Dashboard {
  revenue: number | null;
  newCustomers: number | null;
  targetProgress: number | null;
}

function valueOf<T>(result: PromiseSettledResult<T>): T | null {
  return result.status === "fulfilled" ? result.value : null;
}

export async function loadDashboard(now: Date = new Date()): Promise<Dashboard> {
  const [ordersResult, customersResult, targetsResult] = await Promise.allSettled([
    loadOrders(),
    loadCustomers(),
    loadTargets(),
  ]);
  const orders = valueOf(ordersResult);
  const customers = valueOf(customersResult);
  const targets = valueOf(targetsResult);

  const month = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
  const inMonth = (date: string) => date.startsWith(month);

  const revenue =
    orders?.filter((o) => inMonth(o.placedAt)).reduce((sum, o) => sum + o.amount, 0) ?? null;
  const newCustomers = customers?.filter((c) => inMonth(c.createdAt)).length ?? null;
  const target = targets?.find((t) => t.month === month)?.revenue;

  return {
    revenue,
    newCustomers,
    targetProgress: revenue !== null && target ? revenue / target : null,
  };
}
