# Phase 23 (2.13.0): Opening Stock Safety — Task Plan

Date: 30 December 2026

## Goal

Stop an edit from changing the opening quantity or opening rate on a stock
item that already has voucher lines. Opening stock is the first cost layer in
FIFO value, so changing it after vouchers exist changes old valuations and
old reports.

## Small choices

- **Rule:** if a stock item is used in any voucher line and the opening
  quantity changes, the save fails with: "Cannot change opening quantity for
  'NAME': the item is used in vouchers." If the opening rate changes, the
  save fails with: "Cannot change opening rate for 'NAME': the item is used
  in vouchers." Quantity is checked first.
- **Unused items:** an item with no voucher lines can still change opening
  quantity and opening rate. This includes an item that has opening stock
  but no vouchers, so a typing mistake can be fixed.
- **Other edits:** changing name, stock group, unit, HSN, GST rate or
  reorder level works as before when opening quantity and opening rate stay
  the same. The Batch-wise stock rule from 2.11.0 and the unit rule from
  2.12.0 still apply.
- **CSV import update:** an update row that changes the opening quantity or
  opening rate of an item used in vouchers is a row error with the same
  message. All-or-nothing means nothing is imported. An unused item can
  change them through CSV update as before.
- **Shared check:** `stock_item_has_vouchers` in `core.rs` holds the "used in
  voucher lines" test. `stock_item_in_use` now calls it.
- **UI:** the stock item form already shows server errors; no new screen or
  backend data change.

## Tasks

- [x] `core.rs`: `stock_item_has_vouchers` helper; opening quantity and
  opening rate guards in `update_stock_item`.
- [x] `core.rs`: `resolve_stock_item_row` blocks an opening quantity or
  opening rate change on a used item with a row error.
- [x] Test `opening_stock_change_is_blocked_after_vouchers`.
- [x] Version 2.13.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.13.0.md`, README, roadmap status and Phase 23.
- [x] `scripts/independent_check.sh` updated to 2.13.0.
- [x] `cargo test` (66 passed), `npm run build`, `scripts/independent_check.sh`
  (exit 0), AppImage build.
- [x] Real AppImage window smoke test: a fresh owner `asha` and the sample
  company were used in a test database. Edited `Keyboard` (in the sample
  purchase and sale vouchers): Opening Quantity 5 -> 7 and Save showed
  `Cannot change opening quantity for 'Keyboard': the item is used in
  vouchers.`; with quantity back at 5, Opening Rate 900 -> 950 and Save
  showed `Cannot change opening rate for 'Keyboard': the item is used in
  vouchers.` The database still had quantity 5 and rate 90000 paise. Created
  `spare part` (opening quantity 2, opening rate 100), then edited it to
  opening quantity 3 and opening rate 10120 (typed wrong digits in the test)
  and saved: it worked, the list showed `Stock item 'spare part' saved.`, and
  the database had quantity 3. The app closed cleanly and wrote an auto
  backup. CSV import update rule checked by unit test only; not viewed in the
  window.
- [x] Docs: update plan checkboxes and smoke result.

## Not in this phase

Blocking changes to other stock item fields, changing opening stock on a
party ledger with vouchers, converting stock quantities between units,
migrating old stock to batches, or splitting an item by batch.
