# Phase 21 (2.11.0): Batch-wise Switch Safety — Task Plan

Date: 30 December 2026

## Goal

Stop an edit from changing **Batch-wise stock** on an item that is already in
use. Turning the switch on or off after stock or vouchers exist makes old
lines and batches hard to match. The server now refuses that change with a
clear message.

## Small choices

- **Rule:** if **Batch-wise stock** changes on an existing stock item and the
  item has opening quantity above zero or is used in any voucher line, the
  save fails with: "Cannot change Batch-wise stock for 'NAME': the item
  already has opening stock or vouchers."
- **Unused items:** an item with opening stock 0 and no voucher lines can
  still switch Batch-wise off or on, so a mistake can be fixed.
- **Other edits:** changing the name, group, unit, HSN, GST rate or reorder
  level works as before, as long as the Batch-wise switch stays the same.
- **CSV import:** the update-existing-masters path already keeps the stored
  Batch-wise value, so no change there.
- **UI:** the form already shows server errors; no new screen or backend
  data change.

## Tasks

- [x] `core.rs`: guard in `update_stock_item`.
- [x] Test `batch_wise_switch_is_blocked_after_stock_or_vouchers`.
- [x] Version 2.11.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.11.0.md`, README, roadmap status and Phase 21.
- [x] `scripts/independent_check.sh` updated to 2.11.0.
- [x] `npm run build`, `scripts/independent_check.sh`, AppImage build.
- [x] Real AppImage window smoke test: editing `Keyboard` (opening qty 5),
  ticking **Batch-wise stock** and saving showed `Cannot change Batch-wise
  stock for 'Keyboard': the item already has opening stock or vouchers.`
  in the form, and the database still had `track_batches = 0`. Creating a
  new item `Spare` with opening qty 0, ticking Batch-wise and saving worked
  (`track_batches = 1`). A fresh owner `asha` and the sample company were
  used in a test database.

## Not in this phase

Blocking changes to other stock item fields, blocking unit changes,
migrating old stock to batches, or splitting an item by batch.
