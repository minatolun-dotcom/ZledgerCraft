# Phase 25 (2.16.0): Stock Journal Item Reclassification — Task Plan

Date: 31 December 2026

## Goal

Let a Stock Journal turn one stock item into another, not only move the same
item between godowns. This closes the 1.4.0 known limit: "Stock Journal only
moves quantity between godowns for the same item."

## Small choices

- **One line, two sides.** A line keeps `item_id` as the source. New optional
  `to_item_id` is the destination item. Empty or the same item = old godown
  move. A different item = reclassification. Both sides may share a godown.
- **Cost.** The destination layer takes the source FIFO cost, found with the
  existing `preview_consume_cost` at save time, like a Manufacturing Journal
  produce line. `rate` and `amount` hold the transfer cost.
- **Destination batch.** If the destination item is batch-wise, `to_batch_no`
  is required and `to_expiry_date` is optional (valid date if given). If it is
  not batch-wise, batch details are refused with `Item 'X' is not batch-wise.`.
- **Stock totals.** Source: quantity out at the consumed layer cost.
  Destination: quantity in at the transfer cost. Total closing value does not
  change except for rounding.
- **Availability:** `godown_qty`, `batch_state`, `stock_journal_expired_batches`
  and `stock_item_has_vouchers` count the destination side. So sales and
  manufacturing can take the new stock, and the in-use rules protect it.
- **UI:** To Item (combobox), To Batch, To Expiry columns on the Stock
  Journal form. Day Book detail shows the destination item and batch.

## Tasks

- [x] `db.rs`: `voucher_items` columns `to_item_id`, `to_batch_no`,
  `to_expiry_date` in `SCHEMA` and in-place migration.
- [x] `models.rs`: `ItemInput` fields, `BuiltItem` fields, `VoucherItemView`
  fields including `to_item_name`.
- [x] `core.rs`: `validate_stock_journal` reclassification branch and cost.
- [x] `core.rs`: `godown_qty`, `batch_state`, `stock_item_has_vouchers`,
  `stock_journal_expired_batches`, item insert and voucher fetch queries.
- [x] `reports.rs`: `value_item_full` handles source and destination sides of
  a reclassified line, with batch layers.
- [x] Test `stock_journal_reclassifies_item_at_fifo_cost`.
- [x] `api.ts` and `Vouchers.tsx`: To Item, To Batch, To Expiry; save checks;
  edit loads the destination fields.
- [x] `DayBook.tsx`: show destination item and batch.
- [x] Version 2.16.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.16.0.md`, README known limits, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.16.0.
- [x] `cargo test --offline` (71 passed), `npm run build` passed.
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Smoke test (2.19.0 AppImage, 31 December 2026)

- Stock Journal Voucher showed the To Item, To Batch and To Expiry columns
  and the new help text.
- In the window: Stock Item `Wireless Mouse`, Qty 1, From Godown `Main`,
  To Item `Keyboard`, To Godown `Main`, Save Voucher. The banner said
  `Stock Journal #1 saved.` The database voucher 8 was `stock_journal` #1 on
  2026-12-31 with `item_id` 1, `to_item_id` 2, both godowns 1, rate and
  amount 45000 paise (FIFO cost).

## Not in this phase

- Splitting value between two items with a different amount.
- Copying batch numbers or expiry from the source item automatically.
- Changing a Stock Journal into a ledger voucher.
- No change to the Stock Summary layout.
