# Phase 20 (2.10.0): Expired Batch Warnings on Stock Journals and Manufacturing Journals — Task Plan

Date: 29 December 2026

## Goal

Finish the expired batch warning gaps left by 2.9.0. A Stock Journal can move
an already expired batch between godowns, and a Manufacturing Journal can
consume an expired batch or make an already expired batch. Both now show the
same in-app **Please Confirm** dialog before save.

## Small choices

- **Stock Journal:** a batch-wise line whose expiry date is before the
  journal date lists item, batch, expiry and quantity. This is the same rule
  as Purchase and Receipt Note. A Stock Journal line must carry the known
  expiry of its batch, so the line expiry is enough.
- **Manufacturing Journal:** consume lines are checked like a Sale. A named
  batch is checked against the batch state; a blank batch takes stock in
  FEFO order. Produce lines are checked like a Purchase: an expiry date on
  the line before the journal date is listed. Editing a journal excludes its
  own lines.
- **Warning only:** server rules still allow expired stock. Cancel stops the
  save; OK saves normally.
- **Same wording and same helper:** the dialog text is built like the older
  expired batch warnings, and uses `confirmDialog` from `src/confirm.tsx`.

## Tasks

- [x] `core.rs`: `stock_journal_expired_batches` and
  `manufacturing_expired_batches`.
- [x] `commands.rs` and `lib.rs`: register `stock_journal_expired_batches`
  and `manufacturing_expired_batches` (read permission).
- [x] `api.ts`: `stockJournalExpiredBatches` and `manufacturingExpiredBatches`.
- [x] `Vouchers.tsx` Stock Journal form: confirm dialog before save.
- [x] `Phase6.tsx` Manufacturing Journal form: confirm dialog before save.
- [x] Test `expired_batch_warnings_for_stock_and_manufacturing_journals`.
- [x] Version 2.10.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.10.0.md`, README, roadmap status and Phase 20.
- [x] `scripts/independent_check.sh` updated to 2.10.0.
- [x] `npm run build`, `scripts/independent_check.sh`, AppImage build.
- [x] Real AppImage window smoke test: a Stock Journal moving an expired
  batch showed the in-app **Please Confirm** dialog with item, batch, expiry
  and quantity; Esc stopped the save (no voucher in the database) and
  Enter/OK saved it (`Stock Journal #1 saved.`). A Manufacturing Journal
  consuming an expired batch showed the same dialog; Esc stopped the save
  and Enter/OK saved it (`Manufacturing Journal #1 saved.`). A fresh owner
  `asha` and the sample company were used in a test database; batch-wise
  items Syrup and Kit and a second godown Store were added for the test.

## Not in this phase

Blocking expired stock, blocking expired batches in the batch picker,
expiry-based valuation changes, automatic write-off.
