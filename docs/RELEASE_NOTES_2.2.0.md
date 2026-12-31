# ZledgerCraft 2.2.0 Release Notes

Date: 29 December 2026

Phase 11: bank statement CSV import and auto-match.

## What is new

- **Import Statement** in **Reports -> Bank Reconciliation**:
  - Reads a `.csv` file from the app data `imports/` folder (same folder
    and safe-name rules as the master CSV import).
  - Columns: `Date, Description, Reference, Withdrawal, Deposit`. First row
    is the header. Dates can be `YYYY-MM-DD`, `DD/MM/YYYY` or `DD-MM-YYYY`.
  - **Preview** writes nothing. It shows each row with Match (voucher) or
    No match, and a summary of rows, matched, unmatched, errors, withdrawals
    and deposits.
  - **Matching rule:** deposit matches a debit to the bank ledger;
    withdrawal matches a credit. Same amount, entry not cleared yet, voucher
    date within 7 days of the statement date. Closest date wins.
  - **Match & Mark Cleared** runs all-or-nothing: if any row has an error,
    nothing changes. Matched entries get Cleared and Cleared Date = the
    statement date. One audit row records the file and counts.
  - Applied statement rows are recorded per file and bank ledger. Running the
    same file again marks those rows as Already applied; already cleared
    entries are skipped. A row that only matches after more entries are added
    can be applied on a later run.
  - Viewer can preview; operator and owner can apply.
- **Permissions:** preview uses read permission; apply uses voucher
  permission.

## Checks

- `cargo test`: 53 passed (new bank statement import test).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.2.0_amd64.AppImage`.

## Not in 2.2.0

OFX/QIF/Excel import, fuzzy narration matching, editing statement rows,
manual match picker, upload file dialog, batch undo.
