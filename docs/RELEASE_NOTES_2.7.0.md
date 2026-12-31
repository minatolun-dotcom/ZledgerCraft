# ZledgerCraft 2.7.0 Release Notes

Date: 29 December 2026

Phase 16: expired batch warning on sales.

## What is new

- **Expired batch warning:** when a Sale would take a batch whose expiry date
  is before the voucher date, saving asks for confirmation first. The dialog
  lists each expired batch: item name, batch number, expiry date and quantity.
  For example: `This sale sells expired batch stock: Syrup batch EXP1
  (expired 10-Apr-2026, qty 3). Save anyway?`
- **Same rule as Batch Summary:** a batch is expired only when its expiry
  date is before the sale date. Expiry on the sale date itself is not expired.
- **FEFO aware:** a line with no batch number checks the batches the sale would
  really take (earliest expiry first). If a line spans two batches, only the
  expired part is listed. A named batch is checked ignoring case.
- **Editing a sale:** the check looks at stock without counting that sale's
  own lines.
- **Warning only:** Cancel stops the save. OK saves the sale as before.
  Purchases, returns, stock journal, manufacturing, orders and notes do not
  show this warning.

## Checks

- `cargo test`: 60 passed (new expired batch preview test).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.7.0_amd64.AppImage`.

## Not in 2.7.0

Blocking expired stock, blocking expired batches in the batch picker,
expiry-based valuation changes, automatic write-off of expired stock.
