# ZledgerCraft 2.5.0 Release Notes

Date: 29 December 2026

Phase 14: post overdue interest to the books.

## What is new

- **Post Interest on Receivables and Payables:** press `J` or click
  **Post Interest (J)**. A preview lists each party with interest on the
  report date and the total. Confirm to write the vouchers.
- **One Journal voucher per party** with interest, dated the report date and
  narrated `Interest up to YYYY-MM-DD`:
  - Receivables: Dr party ledger, Cr `Interest Income`.
  - Payables: Dr `Interest Expense`, Cr party ledger.
- **Interest ledgers:** the app uses an existing ledger named `Interest
  Income` / `Interest Expense` (any case) or creates it under Indirect Incomes
  / Indirect Expenses with opening balance 0. A new ledger writes an audit row.
- **Safe repeat runs:** a party that already has an interest Journal voucher
  for the same date is skipped. The message shows how many vouchers were
  posted and how many parties were skipped.
- **Guards:** the report date must be valid, on or after the books-from date and
  after the lock date. If a guard fails, no voucher is written. Each Journal
  goes through the normal create path: balanced, numbered and audited.

## Checks

- `cargo test`: 58 passed (two new posting tests).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.5.0_amd64.AppImage`.

## Not in 2.5.0

Interest invoice or tax invoice, compounding, penal rates, scheduled
auto-posting, reversing posted interest, allocating posted interest to bills.
The Receivables/Payables report still shows accrued interest from open bills
and does not change after posting.
