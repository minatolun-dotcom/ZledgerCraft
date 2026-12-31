# ZledgerCraft 2.10.0 Release Notes

Date: 30 December 2026

Phase 20: expired batch warnings on Stock Journals and Manufacturing
Journals.

## What is new

- **Stock Journal warning:** saving a Stock Journal with a batch-wise line
  whose expiry date is before the journal date shows the in-app **Please
  Confirm** dialog. It lists item, batch, expiry and quantity. Cancel stops
  the save; OK saves.
- **Manufacturing Journal warning:** saving a Manufacturing Journal that
  consumes an expired batch asks for confirmation. A named batch is checked
  against the batch state; a blank batch takes stock in FEFO order. A
  produce line with expiry before the journal date also asks for
  confirmation. Editing a journal leaves out its own lines.
- **Same style, same keys:** the warning uses the app's own dialog titled
  **Please Confirm**, with Cancel (Esc) and OK (Enter).
- **Warning only:** server rules still allow expired stock. No database
  change and no change to voucher rules.

## Checks

- `cargo test`: 63 passed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.10.0_amd64.AppImage`.

## Not in 2.10.0

Blocking expired stock, blocking expired batches in the batch picker,
expiry-based valuation changes, automatic write-off.
