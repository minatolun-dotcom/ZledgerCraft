export function formatPaise(paise: number, currency = "₹"): string {
  const neg = paise < 0;
  const abs = Math.abs(Math.trunc(paise));
  const rupees = Math.floor(abs / 100);
  const p = abs % 100;
  const s = rupees.toLocaleString("en-IN") + "." + String(p).padStart(2, "0");
  return (neg ? "-" : "") + currency + s;
}

export function drCr(paise: number, currency = "₹"): string {
  if (paise === 0) return currency + "0.00";
  return formatPaise(Math.abs(paise), currency) + (paise > 0 ? " Dr" : " Cr");
}

// Highest amount in paise that a JavaScript number and a database i64 hold safely.
export const MAX_AMOUNT_PAISE = 9_000_000_000_000_000;

/** True when the text is a number that is too large to store safely. */
export function amountTooLarge(text: string): boolean {
  const t = text.replace(/,/g, "").trim();
  if (t === "") return false;
  const v = Number(t);
  return isFinite(v) && Math.abs(v * 100) > MAX_AMOUNT_PAISE;
}

/** Rupees text -> integer paise. Empty -> 0. Invalid or too large -> NaN. */
export function parseAmount(text: string): number {
  const t = text.replace(/,/g, "").trim();
  if (t === "") return 0;
  if (!/^-?\d*(\.\d{0,2})?$/.test(t)) return NaN;
  const v = Number(t);
  if (!isFinite(v)) return NaN;
  const paise = Math.round(v * 100);
  if (!Number.isSafeInteger(paise) || Math.abs(paise) > MAX_AMOUNT_PAISE) return NaN;
  return paise;
}

/** Quantity text -> number. Empty -> 0. Invalid -> NaN. */
export function parseQty(text: string): number {
  const t = text.replace(/,/g, "").trim();
  if (t === "") return 0;
  if (!/^-?\d*(\.\d{0,4})?$/.test(t)) return NaN;
  const v = Number(t);
  return isFinite(v) ? v : NaN;
}

/** Interest rate in basis points (1 = 0.01% a year) to short text. */
export function formatRateBp(bp: number): string {
  const whole = Math.floor(bp / 100);
  const frac = bp % 100;
  return frac === 0 ? String(whole) : `${whole}.${String(frac).padStart(2, "0")}`;
}

/** Percent text (up to 2 decimals) to basis points. Empty -> 0. Invalid -> NaN. */
export function parseRateBp(text: string): number {
  const t = text.trim();
  if (t === "") return 0;
  if (!/^\d{1,3}(\.\d{1,2})?$/.test(t)) return NaN;
  const [whole, frac = ""] = t.split(".");
  return Number(whole) * 100 + Number((frac + "00").slice(0, 2));
}

export function formatQty(qty: number, decimals = 0): string {
  return qty.toLocaleString("en-IN", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: Math.max(decimals, 2),
  });
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export function formatDate(iso: string): string {
  if (!iso || iso.length < 10) return iso;
  const y = iso.slice(0, 4);
  const m = Number(iso.slice(5, 7));
  const d = iso.slice(8, 10);
  if (!m || m < 1 || m > 12) return iso;
  return `${d}-${MONTHS[m - 1]}-${y}`;
}

export function todayISO(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function fyStartISO(): string {
  const d = new Date();
  const y = d.getMonth() >= 3 ? d.getFullYear() : d.getFullYear() - 1;
  return `${y}-04-01`;
}

export function defaultDate(company: { books_from: string }): string {
  const t = todayISO();
  return t >= company.books_from ? t : company.books_from;
}

export function errMsg(e: unknown): string {
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e;
  try {
    return JSON.stringify(e);
  } catch {
    return "Unexpected error";
  }
}
