// GST helpers shared by forms and reports.

export const INDIAN_STATES = [
  "Andhra Pradesh",
  "Arunachal Pradesh",
  "Assam",
  "Bihar",
  "Chhattisgarh",
  "Goa",
  "Gujarat",
  "Haryana",
  "Himachal Pradesh",
  "Jharkhand",
  "Karnataka",
  "Kerala",
  "Madhya Pradesh",
  "Maharashtra",
  "Manipur",
  "Meghalaya",
  "Mizoram",
  "Nagaland",
  "Odisha",
  "Punjab",
  "Rajasthan",
  "Sikkim",
  "Tamil Nadu",
  "Telangana",
  "Tripura",
  "Uttar Pradesh",
  "Uttarakhand",
  "West Bengal",
  "Andaman and Nicobar Islands",
  "Chandigarh",
  "Dadra and Nagar Haveli and Daman and Diu",
  "Delhi",
  "Jammu and Kashmir",
  "Ladakh",
  "Lakshadweep",
  "Puducherry",
];

export const GST_RATES = [0, 0.25, 3, 5, 12, 18, 28];

/** Inter-state when both company and party states are filled and differ. */
export function isInterstate(companyState: string, partyState: string): boolean {
  const a = (companyState ?? "").trim();
  const b = (partyState ?? "").trim();
  return a !== "" && b !== "" && a.toLowerCase() !== b.toLowerCase();
}

export interface GstSplit {
  cgst: number;
  sgst: number;
  igst: number;
  total: number;
}

/** Split tax in paise for a taxable amount in paise, matching the Rust core. */
export function gstSplit(taxable: number, rate: number, interstate: boolean): GstSplit {
  if (!taxable || !rate || rate <= 0) {
    return { cgst: 0, sgst: 0, igst: 0, total: 0 };
  }
  if (interstate) {
    const igst = Math.round((taxable * rate) / 100);
    return { cgst: 0, sgst: 0, igst, total: igst };
  }
  const half = Math.round((taxable * rate) / 200);
  return { cgst: half, sgst: half, igst: 0, total: half * 2 };
}

export function gstTypeLabel(t: string | null | undefined): string {
  if (!t) return "—";
  return t.toUpperCase();
}
