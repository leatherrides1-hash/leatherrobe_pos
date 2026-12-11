/**
 * Formats integer paisa (100 paisa = 1 PKR) without floating-point arithmetic.
 */
export function formatPkr(paisa: number): string {
  const safe = Math.trunc(paisa);
  const negative = safe < 0;
  const abs = Math.abs(safe);
  const rupees = Math.floor(abs / 100);
  const rem = abs % 100;
  const rupeesFormatted = rupees.toLocaleString('en-US');
  const remStr = String(rem).padStart(2, '0');
  return negative ? `-Rs. ${rupeesFormatted}.${remStr}` : `Rs. ${rupeesFormatted}.${remStr}`;
}

export function formatBpsPercent(bps: number): string {
  const whole = Math.floor(bps / 100);
  const frac = bps % 100;
  return frac === 0 ? `${whole}%` : `${whole}.${String(frac).padStart(2, '0')}%`;
}
