# Phase 12 (2.3.0): Overdue Interest — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close the known limit "interest calculation" from the 1.2.0 notes. A party
ledger can carry an interest rate per year. Receivables and Payables show
simple interest on each overdue bill, so the user can see what to charge
without a separate spreadsheet.

## Small choices (to keep 2.3.0 small)

- **Ledger field:** new `interest_rate` column on `ledgers`, stored as whole
  basis points (1 = 0.01% per year). Range 0 to 10000 (0% to 100%). The
  ledger form shows `Interest % p.a.` with up to 2 decimals. Empty or 0 means
  no interest.
- **Migration:** `ALTER TABLE ledgers ADD COLUMN interest_rate INTEGER NOT
  NULL DEFAULT 0` in `MIGRATIONS`. Old databases open with rate 0.
- **Interest rule:** simple interest, 365-day year, on the open bill amount
  as on the report date. Overdue days = report date minus due date, and 0
  when not yet due. Interest = round(outstanding × rate × overdue days /
  (10000 × 365)) to the nearest paise. If the rate is 0 or the bill is not
  overdue, interest is 0. Returns and receipts already reduce the outstanding
  amount, so they reduce the interest in the same way.
- **Receivables / Payables rows:** two new columns, `Rate %` and `Interest`.
  Each report gets a new `total_interest` value shown in the total row.
- **Summary view:** new `Interest` column per party and total interest in the
  total row. Printed summary shows the same.
- **CSV export:** Receivables and Payables exports add `Interest Rate %` and
  `Interest` columns at the end.
- **Backend guards:** rate below 0 or above 10000 is refused with
  `Interest rate must be between 0 and 100.`. Ledger create and update stay
  audited as before.

**Not in 2.3.0:** creating an interest invoice or voucher, compounding,
penal rates, grace days, interest on opening balances or advances, interest
column in the ledger CSV import, TDS on interest.

---

## Task 1: Backend and tests

- [x] `db.rs`: add `ledgers.interest_rate` migration.
- [x] `models.rs`: `Ledger.interest_rate`, `LedgerInput.interest_rate`
  (optional), `OutstandingRow.interest_rate`, `OutstandingRow.interest`,
  `OutstandingReport.total_interest`, `OutstandingSummaryRow.interest`,
  `OutstandingSummary.total_interest`.
- [x] `core.rs`: read and write the column in `LEDGER_SELECT`, `map_ledger`,
  `LedgerValues`, `prepare_ledger`, `insert_ledger`, `update_ledger`; validate
  range; set `interest_rate: None` in demo ledger and ledger CSV import.
- [x] `reports.rs`: read the party ledger rate in `outstanding`, compute row
  interest and totals, carry interest into `outstanding_summary`.
- [x] Tests: new `overdue_interest_on_receivables_and_payables` (rate round
  trip, range errors, due date = 0 interest, late bills receivable and
  payable, partial receipt lowers interest, zero rate gives no interest,
  summary totals) and an old-database migration check for the new column.
- [x] Check: `cargo test`.

## Task 2: Frontend

- [x] `api.ts`: add the new ledger and outstanding fields and ledger input
  fields.
- [x] `Masters.tsx` Ledger form: `Interest % p.a.` box with plain hint,
  parsed to basis points (0 to 100, max 2 decimals).
- [x] `Reports.tsx` Receivables / Payables: Rate % and Interest columns,
  total interest row, summary Interest column and total, CSV columns, short
  note on the rule. Bazaar Bold classes only (`table-wrap`, `grid`, `total`,
  `summary-chips`, `plain`).
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company, set rate on a party ledger, open
  Receivables and Payables, view Rate % and Interest columns, total row and
  summary.
- [x] Version 2.3.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.3.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.3.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
