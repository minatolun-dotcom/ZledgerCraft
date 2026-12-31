# Phase 14 (2.5.0): Post Overdue Interest to Books — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close the biggest limit left by 2.3.0 and 2.4.0: overdue interest is shown in
Receivables and Payables only. The app cannot put that interest in the books.
Receivables and Payables now have a **Post Interest** action. It creates one
balanced Journal voucher per party for the interest shown on the report date.

## Small choices (to keep 2.5.0 small)

- **Key and button:** `J` (or **Post Interest (J)**) on Receivables and
  Payables. A preview modal lists each party with interest and the total. The
  user confirms, then the vouchers are written.
- **Posting rule:** one Journal voucher per party with interest > 0, dated the
  report date (`as_on`), narration `Interest up to YYYY-MM-DD`.
  - Receivable: Dr party ledger, Cr `Interest Income`.
  - Payable: Dr `Interest Expense`, Cr party ledger.
- **Interest ledgers:** find a ledger with that name (case-insensitive) or
  create it under `Indirect Incomes` (Interest Income) or `Indirect Expenses`
  (Interest Expense), opening balance 0. A created ledger writes an audit row.
- **Repeat runs:** a party that already has an interest Journal voucher on the
  same date with the same narration is skipped, so running it twice does not
  double the entry. The result says how many were posted and how many were
  skipped.
- **Guards:** the report date must be a valid date, on or after the books-from
  date, and after the lock date. Checks run before any voucher is written.
  Every voucher goes through the normal create path, so it is balanced,
  numbered and audited like any Journal.
- **Report stays the same:** the report still shows accrued simple interest
  from open bills. Posting does not change the bill outstanding, because the
  interest is not linked to a bill.

**Not in 2.5.0:** an interest invoice or a tax invoice, compounding, penal
rates, auto-posting on a schedule, reversing interest already posted, and
allocating posted interest to bills.

---

## Task 1: Backend and tests

- [x] `models.rs`: `InterestPostingRow` and `InterestPostingResult`.
- [x] `core.rs`: `post_interest(conn, company_id, kind, as_on)` and helper
  `ensure_interest_ledger`. Groups report rows by party, checks date, books-from
  and lock date, skips parties already posted for that date, creates the
  interest Journal through `create_voucher`.
- [x] `commands.rs`: `post_interest` command with voucher permission.
- [x] `lib.rs`: register `commands::post_interest`.
- [x] Tests: new `post_overdue_interest_creates_journal_vouchers` (reuse of an
  existing Interest Income ledger, receivable Dr party / Cr Interest Income,
  repeat run skips, payable Dr Interest Expense / Cr party, auto-created
  Expense ledger, ledger balances, audit rows) and
  `post_interest_no_interest_and_lock_date` (zero interest writes nothing,
  lock date error writes nothing, date after lock posts, books-from and bad
  date errors).
- [x] Check: `cargo test` (58 passed).

## Task 2: Frontend

- [x] `api.ts`: `InterestPostingRow`, `InterestPostingResult` and
  `postInterest` call.
- [x] `Reports.tsx` Receivables / Payables: **Post Interest (J)** button and
  key, preview modal with party, interest and total, confirm button with
  busy state, result message and error message. Esc closes the modal first.
  Follows Bazaar Bold modal styles (`modal-back`, `modal`, `table-wrap`).
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company, edit a party ledger with interest,
  open Receivables, press `J`, confirm Post Interest, check the result message,
  Day Book and the journal voucher in the database.
- [x] Version 2.5.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.5.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.5.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
