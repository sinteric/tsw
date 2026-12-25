export interface InvoiceLine {
  description: string;
  quantity: number;
  unitPrice: number;
  discountPercent?: number;
}

export interface InvoiceTotals {
  subtotal: number;
  tax: number;
  total: number;
  formattedTotal: string;
}

const round2 = (value: number): number =>
  Math.round((value + Number.EPSILON) * 100) / 100;

const formatter = new Intl.NumberFormat("en-US", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

const lineTotal = ({ quantity, unitPrice, discountPercent = 0 }: InvoiceLine): number =>
  quantity * unitPrice * (1 - discountPercent / 100);

export function totalInvoice(lines: readonly InvoiceLine[], taxRatePercent: number): InvoiceTotals {
  const subtotal = round2(lines.reduce((sum, line) => sum + lineTotal(line), 0));
  const tax = round2(subtotal * (taxRatePercent / 100));
  const total = round2(subtotal + tax);
  return { subtotal, tax, total, formattedTotal: formatter.format(total) };
}
