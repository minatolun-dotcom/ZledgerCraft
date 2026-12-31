# ZledgerCraft 2.16.0 Release Notes

Date: 31 December 2026

## What is new

- **Stock Journal can change one item into another.** A Stock Journal line has
  a new **To Item** field. Leave it empty to move the same item between
  godowns as before. Pick another item to reclassify: the source item leaves
  at its FIFO cost, and the destination item enters at that same cost. Both
  sides can sit in the same godown.
- **Batch-wise destination.** When the destination item is batch-wise, the
  line shows **To Batch** and **To Expiry**. A batch number is required. The
  new batch gets its own value layer in Stock Summary and Batch Summary.
- **Same checks as before.** The journal still posts no ledger entry. The
  source item must have enough stock in the From godown and batch. A non
  batch-wise destination refuses batch details. The expired-batch warning
  now also covers an already expired destination batch.
- **Day Book detail** shows `From → To godown · To item` and the destination
  batch on a reclassified line.
- **Usage rules cover the destination item.** An item that was only received
  through reclassification counts as used, so the batch-wise, unit and opening
  stock rules protect it too.
- **Old databases migrate in place.** Three new columns on `voucher_items`
  (`to_item_id`, `to_batch_no`, `to_expiry_date`) default to empty, so old
  Stock Journals keep the same-item move behaviour.

## Checks

- `cargo test --offline`: 71 passed, 0 failed, 1 ignored (manual large-book
  benchmark). New test `stock_journal_reclassifies_item_at_fifo_cost`.
- `npm run build`: passed.

## Not in 2.16.0

- No split value on a reclassification line: the whole line moves at FIFO
  cost. No partial quantity or value difference posting.
- No automatic batch expiry copy from the source item to the destination
  item.
- The Windows installer is not code-signed yet.
