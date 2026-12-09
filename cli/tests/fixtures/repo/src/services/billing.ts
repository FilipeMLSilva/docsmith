import { BaseDoc } from "../base";

export interface Payable {
  total(): number;
}

export class Invoice extends BaseDoc implements Payable {
  constructor(private lines: number[]) {
    super();
  }

  total(): number {
    return this.lines.reduce((a, b) => a + b, 0);
  }
}

export function applyDiscount(invoice: Invoice, percent: number): number {
  return invoice.total() * (1 - percent / 100);
}
