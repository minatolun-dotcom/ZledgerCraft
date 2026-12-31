# ZledgerCraft 2.8.0 Release Notes

Date: 29 December 2026

Phase 17: expired batch warnings on purchases and delivery notes.

## What is new

- **Purchase entry warning:** when a Purchase has a batch-wise line whose
  expiry date is before the purchase date, saving asks for confirmation first:
  `This purchase receives expired batch stock: Syrup batch EXP1 (expired
  10-Apr-2026, qty 5). Save anyway?` Cancel stops the save. OK saves.
- **Delivery Note warning:** when a Delivery Note would take expired batch
  stock, saving asks for confirmation first, with the same item, batch, expiry
  and quantity details as the Sale warning. Cancel stops the save. OK saves.
- **Same FEFO rule:** Delivery Notes use the outbound preview from 2.7.0
  (earliest expiry first, named batches ignore case, editing leaves out the
  note's own lines). Purchases check each entered line; an expiry on the
  purchase date or later asks nothing.
- **Warning only:** expired stock is never blocked. Other voucher types do not
  show these warnings.

## Checks

- `cargo test`: 61 passed (new purchase and generic outbound preview test).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.8.0_amd64.AppImage`.

## Not in 2.8.0

Blocking expired stock, blocking expired batches in the batch picker,
expiry-based valuation changes, automatic write-off of expired stock, and
warnings on Stock Journal, Manufacturing, Orders, Receipt Notes, Returns or
Payments.
