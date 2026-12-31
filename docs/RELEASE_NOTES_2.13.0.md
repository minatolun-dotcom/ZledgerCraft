# ZledgerCraft 2.13.0 Release Notes

Date: 30 December 2026

Phase 23: opening stock safety on stock items.

## What is new

- **Opening stock is protected:** once a stock item has any voucher line,
  you cannot change its opening quantity or opening rate. The save stops
  with: `Cannot change opening quantity for 'NAME': the item is used in
  vouchers.` or `Cannot change opening rate for 'NAME': the item is used in
  vouchers.` Old FIFO cost layers and old reports keep their values.
- **Unused items** (no voucher lines) can still change opening quantity and
  opening rate, even when they have opening stock. A typing mistake can be
  fixed.
- **CSV import update** follows the same rule: an update row that changes
  the opening quantity or opening rate of an item used in vouchers is a row
  error and nothing is imported. An unused item can change them through CSV
  import as before.
- **Other edits** work as before: name, stock group, unit, HSN, GST rate and
  reorder level. The Batch-wise stock rule from 2.11.0 and the unit rule
  from 2.12.0 still apply.
- **No database change and no UI change.** The stock item form already shows
  server errors.

## Checks

- `cargo test`: 66 passed, 0 failed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.13.0_amd64.AppImage` (108,919,288 bytes),
  sha256 `718e249151152fe207cb7aded6e6ddb2745d251ba7decb3ded50ccb8fd2d9c3c`.

## Not in 2.13.0

Blocking changes to other stock item fields, changing opening stock on a
party ledger with vouchers, converting stock quantities between units,
migrating old stock to batches, or splitting an item by batch.
