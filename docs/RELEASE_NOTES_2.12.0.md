# ZledgerCraft 2.12.0 Release Notes

Date: 30 December 2026

Phase 22: unit change safety on stock items.

## What is new

- **Unit change is protected:** once a stock item has opening stock above
  zero or any voucher line, you cannot change its unit. The save stops with:
  `Cannot change unit for 'NAME': the item already has opening stock or
  vouchers.` Old quantities stay in their original unit.
- **Unused items** (opening stock 0, no vouchers) can still change unit, so
  a mistake can be fixed.
- **CSV import update** follows the same rule: an update row that changes
  the unit of an item in use is a row error and nothing is imported. An
  unused item can change unit through CSV import as before.
- **Other edits** work as before: name, stock group, HSN, GST rate, reorder
  level, opening quantity and rate. The Batch-wise stock rule from 2.11.0
  still applies.
- **No database change and no UI change.** The stock item form already shows
  server errors.

## Checks

- `cargo test`: 65 passed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.12.0_amd64.AppImage`.

## Not in 2.12.0

Blocking changes to other stock item fields, changing opening stock on an
item with vouchers, converting stock quantities between units, migrating old
stock to batches, or splitting an item by batch.
