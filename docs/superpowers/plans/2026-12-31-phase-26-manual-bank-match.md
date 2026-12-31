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
- [ ] `cargo test --offline`, `npm run build` (build passed; cargo result
  recorded in release notes after the release check).
- [ ] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Not in this phase

- OFX, QIF or `.xlsx` statement import.
- Fuzzy narration match.
- Matching one statement row to more than one book entry.
