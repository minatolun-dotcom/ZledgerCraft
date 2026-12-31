# Phase 11 (2.2.0): Bank Statement Import and Auto-Match — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close the known limit in Bank Reconciliation: mark bank entries cleared from
a bank statement CSV file. The app reads the file, matches rows to uncleared
bank ledger entries by amount, direction and date, and marks matched entries
cleared in one safe step.

## Small choices (to keep 2.2.0 small)

- **File:** a `.csv` file in the app data `imports/` folder (same safe-name
  rules as the master CSV import). Columns: `Date, Description, Reference,
  Withdrawal, Deposit`. First row is the header. Max 2 MB.
- **Dates:** `YYYY-MM-DD`, `DD/MM/YYYY` or `DD-MM-YYYY`.
- **Amounts:** rupees with up to 2 decimals; one side (Withdrawal or Deposit)
  must be more than zero and the other blank. Negative amounts are refused.
- **Matching rule:** Deposit matches a debit to the bank ledger; Withdrawal
  matches a credit. Same amount, entry not yet cleared, voucher date within
  7 days of the statement date. Closest date wins; ties go to the lower entry
  id. One statement row matches at most one entry and each entry is used once.
- **Apply:** all-or-nothing. If any row has an error, nothing is changed.
  Matched entries get Cleared = true and Cleared Date = statement date.
  One audit row records file name, rows, matched and unmatched counts.
  Applied rows are stored per company, bank ledger, file name and row number
  in `bank_statement_applied`. Preview marks them Already applied and never
  matches them again.
- **Preview:** writes nothing; shows Match voucher or No match per row.
- **Bank Reconciliation screen:** new `I Import Statement` button opens a
  panel with the imports folder, file buttons, preview table and
  `Match & Mark Cleared` button. Escape closes the panel first.
- Operators can apply (voucher permission); viewers can preview only (read).
  Backend guards enforce this.

**Not in 2.2.0:** OFX/QIF/Excel import, fuzzy narration matching, editing
statement rows, manual match picker, upload file dialog, undo batch.

---

## Task 1: Backend

- [x] `models.rs`: `BankStatementRow`, `BankStatementPreview`,
  `BankStatementResult`.
- [x] `core.rs`: shared `read_csv_table`; `preview_bank_statement` (parse,
  row errors, matching); `apply_bank_statement` (guard errors, transaction,
  cleared mark, audit).
- [x] `commands.rs` + `lib.rs`: `preview_bank_statement` (read),
  `apply_bank_statement` (vouchers).
- [x] Test `bank_statement_csv_import_previews_matches_and_refuses_errors`:
  matches both directions, date formats, 7-day window, unmatched rows, bad
  rows block apply, cleared flags and dates updated, audit row, second run
  has nothing to match, non-bank ledger refused.
- [x] Check: `cargo test`.

## Task 2: Frontend

- [x] `api.ts`: statement types and two methods.
- [x] `Reports.tsx` Bank Reconciliation: Import Statement panel, preview
  table, error styling, Match & Mark Cleared, reload after apply, Escape
  closes panel first. Bazaar Bold classes only (`panel`, `row`, `btn`,
  `summary-chips`, `table-wrap`, `grid`, `state-msg`, `formerror`).
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company, Bank Reconciliation, CSV in
  imports folder, preview, apply, cleared rows in report. (Seeded fixtures
  where input was not available; see notes in release notes.)
- [x] Version 2.2.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.2.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.2.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
