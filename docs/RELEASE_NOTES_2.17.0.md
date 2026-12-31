# ZledgerCraft 2.17.0 Release Notes

Date: 31 December 2026

## What is new

- **Manual match in bank statement import.** After a bank statement CSV
  preview, each valid row has a **Match** column. It shows the automatic
  match, or "No match". Pick another uncleared entry of the same bank ledger
  from the list to override it. The list only shows entries with the same
  amount and direction as the statement row.
- **Manual picks win over the automatic match.** Automatic matches that would
  reuse a manually picked entry are dropped, so one entry is never marked
  twice.
- **Safe checks.** A manual pick must be an uncleared bank entry of the same
  company and ledger, with the same amount and direction as the row. A row
  already applied, a row with an error, a repeat row or a repeat entry fails
  the whole apply and nothing is marked.
- **Status column** shows `Manual: Receipt #2 on 18-Apr-2026` for a picked
  row. The preview now also lists the candidate entries (`candidates`) so the
  screen can show the list.

## Checks

- `cargo test --offline`: passed (75 passed, 0 failed, 1 ignored; includes
  new test `bank_statement_manual_match_picks_entry`).
- `npm run build`: passed.

## Not in 2.17.0

- No OFX, QIF or Excel statement import.
- No fuzzy narration match.
- The Windows installer is not code-signed yet.
