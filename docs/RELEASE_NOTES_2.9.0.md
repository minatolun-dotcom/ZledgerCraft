# ZledgerCraft 2.9.0 Release Notes

Date: 29 December 2026

Phase 18: expired batch warnings on returns and receipt notes.

## What is new

- **Receipt Note warning:** when a Receipt Note has a batch-wise line whose
  expiry date is before the note date, saving asks for confirmation first:
  `This receipt note receives expired batch stock: Syrup batch EXP1 (expired
  10-Apr-2026, qty 5). Save anyway?` Cancel stops the save. OK saves.
- **Credit Note and Debit Note warning:** a return line takes the batch and
  expiry date of the original invoice line. When that batch is batch-wise and
  its expiry date is before the return date, saving asks for confirmation
  first: `This credit note returns expired batch stock: ... Save anyway?` or
  `This debit note returns expired batch stock: ... Save anyway?`. Cancel
  stops the save. OK saves.
- **Same rule as 2.8.0:** an expiry on the voucher date or later asks
  nothing. Lines with no expiry date, non-batch items and zero quantities
  are skipped.
- **Warning only:** expired stock is never blocked. Stock Journal and
  Manufacturing Journal do not show these warnings.

## Checks

- `cargo test`: 62 passed (new returns and receipt note test).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.9.0_amd64.AppImage`.

## Not in 2.9.0

Blocking expired stock, blocking expired batches in the batch picker,
expiry-based valuation changes, automatic write-off of expired stock, and
warnings on Stock Journal, Manufacturing Journal, Orders or Payments.
