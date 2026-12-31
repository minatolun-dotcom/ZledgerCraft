# Phase 18 (2.9.0): Expired Batch Warnings on Returns and Receipt Notes — Task Plan

Date: 29 December 2026

## Goal

Close the expired batch warning gaps left by 2.8.0:

1. A Receipt Note that receives a batch whose expiry date is before the note
   date warns before save (the note can still save).
2. A Credit Note or Debit Note that returns a batch whose expiry date is
   before the return date warns before save (the return can still save).

This is a warning only. Server rules do not block expired stock.

## Small choices (to keep 2.9.0 small)

- **Receipt Note uses the inbound rule.** The backend preview from 2.8.0 is
  exposed under the general name `inbound_expired_batches` (the old
  `purchase_expired_batches` command stays for compatibility). Each line
  with a valid expiry date before the voucher date is listed. No expiry
  date, an expiry on the voucher date, a later expiry, a bad expiry,
  non-batch items and non-positive quantities are skipped.
- **Returns read the batch from the original invoice line.** A Credit Note
  and a Debit Note take the batch number and expiry date of the original
  invoice line (via `ref_item_id`). When that item is batch-wise and the
  expiry date is before the return date, the line is listed with the return
  quantity. Lines with no original line, unknown lines, non-batch items,
  zero quantity and bad dates follow the same rules as above.
- **Warnings only:** Cancel stops the save. OK saves normally. Preview errors
  are ignored so the normal server validation still runs.
- **Not in 2.9.0:** blocking expired stock, blocking in the batch picker,
  expiry-based valuation changes, automatic write-off, warnings on Stock
  Journal, Manufacturing Journal, Orders or Payments.

## Tasks

- [x] `core.rs`: `inbound_expired_batches` wrapper for the inbound preview;
  new `return_expired_batches(conn, company_id, vtype, date, items)`.
- [x] `commands.rs`: `inbound_expired_batches` and `return_expired_batches`
  commands (read permission).
- [x] `lib.rs`: register both commands.
- [x] `api.ts`: `inboundExpiredBatches` and `returnExpiredBatches`.
- [x] `Vouchers.tsx`: Credit Note / Debit Note save calls
  `returnExpiredBatches` and confirms with `This credit note returns expired
  batch stock: ... Save anyway?` or `This debit note returns expired batch
  stock: ... Save anyway?`.
- [x] `Phase6.tsx`: Receipt Note save calls `inboundExpiredBatches` and
  confirms with `This receipt note receives expired batch stock: ... Save
  anyway?`.
- [x] Tests: new `expired_batch_warnings_for_returns_and_receipt_notes`.
- [x] Version 2.9.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.9.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.9.0.
- [x] Real AppImage window smoke test: Credit Note warning shown (Sales #2, Syrup batch exp2); Cancel stops save; OK saves. Debit Note warning shown (Purchase #3, batch exp2); Cancel stops save; OK saves. Receipt Note warning shown (Purchase Order #1, Syrup batch exp3); Cancel stops save; OK saves. A batch-wise stock item `Syrup` and expired purchases were used in the test database.
