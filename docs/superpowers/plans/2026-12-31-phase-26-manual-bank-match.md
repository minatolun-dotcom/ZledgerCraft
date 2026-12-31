# Phase 26 (2.17.0): Bank Statement Manual Match Picker — Task Plan

Date: 31 December 2026

## Goal

Close the 2.2.0 known limit: "no manual match picker". After a statement CSV
preview, the user can pick the uncleared bank entry that matches a statement
row by hand.

## Small choices

- **Data.** `BankStatementPreview` gains `candidates`: every uncleared entry
  of the bank ledger (entry id, voucher type/no, date, signed amount). A new
  `BankStatementManualMatch { row_number, entry_id }` input goes to
  `apply_bank_statement` (optional list, empty by default).
- **Rules.** A manual pick must be a row without an error that is not already
  applied. The entry must be an uncleared entry of the same company and bank
  ledger. Amount and direction must equal the row (deposit = debit, withdrawal
  = credit). One row once, one entry once. Any failure stops the whole apply.
- **Order.** Manual picks are applied first; automatic matches that would
  reuse a picked entry are dropped. The audit row counts manual and automatic
  matches together.
- **Screen.** The statement preview table gets a **Match** column with a
  select box. It lists "Auto: …" or "No match" plus the candidates with the
  same amount and direction. The Status column shows `Manual: …`.
- **No data change.** No new tables or columns.

## Tasks

- [x] `models.rs`: `BankStatementCandidate`, `BankStatementManualMatch`,
  `candidates` on the preview.
- [x] `core.rs`: preview fills `candidates`; `apply_bank_statement` takes the
  manual list, checks it, merges with auto matches.
- [x] `commands.rs`: pass `manual_matches` through.
- [x] Test `bank_statement_manual_match_picks_entry`.
- [x] `api.ts` and `Reports.tsx`: Match column, manual picks state, apply call.
- [x] Version 2.17.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.17.0.md`, README known limits, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.17.0.
- [x] `cargo test --offline` (75 passed, 0 failed, 1 ignored), `npm run build`
  passed.
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Smoke test (2.19.0 AppImage, 31 December 2026)

- Bank Reconciliation for SBI Bank with `statement_apr.csv` (28/04/2026,
  withdrawal 10000): the preview showed the Match column with
  `Auto: Contra #1 on 2026-04-29` and Status `Match: Contra #1 on 2026-04-29`.
- Picking `Payment #2` in the Match list changed Status to
  `Manual: Payment #2 on 26-Apr-2026`. After `Match & Mark Cleared` the
  message said `Marked 1 entry cleared. 0 statement rows had no match.` The
  database had entry 13 (Payment #2) reconciled with cleared date
  2026-04-28 and entry 15 (Contra #1) still uncleared.

## Not in this phase

- OFX, QIF or `.xlsx` statement import.
- Fuzzy narration match.
- Matching one statement row to more than one book entry.
