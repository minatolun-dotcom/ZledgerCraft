# Phase 22 (2.12.0): Unit Change Safety — Task Plan

Date: 30 December 2026

## Goal

Stop an edit from changing the unit on a stock item that is already in use.
Old voucher lines and opening stock store quantities without a unit, so a
unit change after use makes those numbers mean something else.

## Small choices

- **Rule:** if the unit changes on an existing stock item and the item has
  opening quantity above zero or is used in any voucher line, the save fails
  with: "Cannot change unit for 'NAME': the item already has opening stock or
  vouchers."
- **Unused items:** an item with opening stock 0 and no voucher lines can
  still change unit.
- **Other edits:** changing name, stock group, HSN, GST rate, reorder level,
  opening quantity or opening rate works as before, as long as the unit
  stays the same. The Batch-wise stock rule from 2.11.0 still applies.
- **CSV import update:** an update row that changes the unit of an item in
  use is a row error with the same message. All-or-nothing means nothing is
  imported. An unused item can change unit through CSV update as before.
- **Shared check:** `stock_item_in_use` in `core.rs` holds the "opening
  stock or voucher lines" test used by both the Batch-wise and unit rules.
- **UI:** the stock item form already shows server errors; no new screen or
  backend data change.

## Tasks

- [x] `core.rs`: `stock_item_in_use` helper; unit guard in `update_stock_item`.
- [x] `core.rs`: `resolve_stock_item_row` blocks a unit change on a used item
  with a row error.
- [x] Test `unit_change_is_blocked_after_stock_or_vouchers`.
- [x] Version 2.12.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.12.0.md`, README, roadmap status and Phase 22.
- [x] `scripts/independent_check.sh` updated to 2.12.0.
- [x] `cargo test`, `npm run build`, `scripts/independent_check.sh`, AppImage
  build.
- [x] Real AppImage window smoke test: added unit `box` in Masters > Units.
  Edited `Keyboard` (opening qty 5) from `Nos` to `box` and saved: the form
  showed `Cannot change unit for 'Keyboard': the item already has opening
  stock or vouchers.` and the database still had `Nos`. Created `spare`
  (opening qty 0, unit `box`), then edited it to `Nos` and saved: it worked
  and the database had `Nos`. A fresh owner `asha` and the sample company
  were used in a test database. CSV import update rule checked by unit test
  only; not viewed in the window.

## Not in this phase

Blocking changes to other stock item fields, changing opening stock on an
item with vouchers, converting stock quantities between units, migrating old
stock to batches, or splitting an item by batch.
