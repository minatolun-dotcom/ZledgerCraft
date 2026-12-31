# Phase 13 (2.4.0): Overdue Interest Grace Days and Import — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close two small limits left by 2.3.0: there is no grace period before
interest starts, and the ledger CSV import cannot set the interest rate.
A party ledger can now carry grace days, and ledger CSV files can carry the
interest rate and grace days.

## Small choices (to keep 2.4.0 small)

- **Ledger field:** new `interest_grace_days` column on `ledgers`, whole days
  0 to 365, default 0. The ledger form shows `Grace Days` after
  `Interest % p.a.`.
- **Migration:** `ALTER TABLE ledgers ADD COLUMN interest_grace_days INTEGER
  NOT NULL DEFAULT 0` in `MIGRATIONS`. Old databases open with 0.
- **Interest rule:** interest days = `max(0, overdue days - grace days)`.
  Interest = round(outstanding × rate × interest days / (10000 × 365)) to the
  nearest paise. Overdue Days in the report stays the full days past the due
  date. Grace days 0 keeps 2.3.0 output.
- **Ledger CSV import:** header adds `Interest Rate %` and `Grace Days` at
  the end. Rate is percent 0 to 100 with up to 2 decimals (stored as basis
  points, empty = 0). Grace days is a whole number 0 to 365 (empty = 0). The
  old 12-column header is still accepted and gives rate 0 and grace days 0.
- **Backend guards:** grace days below 0 or above 365 is refused with
  `Grace days must be between 0 and 365.`. Row errors in CSV import block the
  whole import as before.

**Not in 2.4.0:** interest invoices or vouchers, compounding, penal rates,
interest on opening balances or advances, grace days in reports as a column.

---

## Task 1: Backend and tests

- [x] `db.rs`: add `ledgers.interest_grace_days` migration.
- [x] `models.rs`: `Ledger.interest_grace_days`, `LedgerInput.interest_grace_days`
  (optional).
- [x] `core.rs`: read and write the column in `LEDGER_SELECT`, `map_ledger`,
  `LedgerValues`, `prepare_ledger`, `insert_ledger`, `update_ledger`; validate
  range; set `interest_grace_days: None` in demo ledger; extend
  `LEDGER_IMPORT_HEADER` with `Interest Rate %`, `Grace Days`; accept the old
  header (`LEDGER_IMPORT_LEGACY_HEADER`) and pad old rows; parse the two new
  fields in `resolve_ledger_row`.
- [x] `reports.rs`: read `interest_grace_days` in `outstanding`, subtract it
  from overdue days for the interest days.
- [x] Tests: new `overdue_interest_grace_days_delay_interest` (range errors,
  round trip, inside grace days 0 interest, after grace days 164 paise,
  summary), new `csv_import_ledger_interest_and_grace_columns` (new header,
  values, bad rows, all-or-nothing), old 12-column import test still works,
  old-database migration check for the new column.
- [x] Check: `cargo test` (56 passed).

## Task 2: Frontend

- [x] `api.ts`: add `Ledger.interest_grace_days` and ledger input field.
- [x] `Masters.tsx` Ledger form: `Grace Days` box after `Interest % p.a.`,
  whole number 0 to 365, hint; import modal hint shows the two new columns
  and says the old 12-column header is accepted.
- [x] `Reports.tsx` Receivables / Payables note: interest is after grace days.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company, edit a party ledger with grace
  days, save, check the report note and interest.
- [x] Version 2.4.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.4.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.4.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
