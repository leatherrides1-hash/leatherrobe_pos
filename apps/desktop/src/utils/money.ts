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

/**
 * Parses a decimal PKR string (e.g. "1250.50" or "1250") into integer paisa without float math.
 * Returns null if invalid or negative.
 */
export function parsePkrToPaisa(raw: string): number | null {
  const trimmed = raw.trim().replace(/,/g, '');
  if (!trimmed) return null;
  const match = /^(\d+)(?:\.(\d{1,2}))?$/.exec(trimmed);
  if (!match) return null;
  const rupees = Number.parseInt(match[1], 10);
  const fracStr = (match[2] ?? '').padEnd(2, '0');
  const paisa = Number.parseInt(fracStr, 10);
  const total = rupees * 100 + paisa;
  if (!Number.isSafeInteger(total)) return null;
  return total;
}

export function paisaToInput(paisa: number): string {
  const safe = Math.max(0, Math.trunc(paisa));
  const rupees = Math.floor(safe / 100);
  const rem = safe % 100;
  return rem === 0 ? String(rupees) : `${rupees}.${String(rem).padStart(2, '0')}`;
}
