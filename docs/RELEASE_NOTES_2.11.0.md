# ZledgerCraft 2.11.0 Release Notes

Date: 30 December 2026

Phase 21: batch-wise switch safety.

## What is new

- **Batch-wise switch is protected:** once a stock item has opening stock
  above zero or any voucher line, you cannot turn **Batch-wise stock** on or
  off. The save stops with: `Cannot change Batch-wise stock for 'NAME': the
  item already has opening stock or vouchers.`
- **Unused items** (opening stock 0, no vouchers) can still switch
  Batch-wise on or off, so a mistake can be fixed.
- **Other edits** work as before: name, group, unit, HSN, GST rate, reorder
  level. The CSV import update path already keeps the stored Batch-wise
  value.
- **No database change and no UI change.**

## Checks

- `cargo test`: 64 passed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.11.0_amd64.AppImage`.

## Not in 2.11.0

Blocking changes to other stock item fields, blocking unit changes,
migrating old stock to batches, or splitting an item by batch.
