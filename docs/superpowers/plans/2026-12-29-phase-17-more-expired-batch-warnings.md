# Phase 17 (2.8.0): Expired Batch Warnings on Purchases and Delivery Notes — Task Plan

Date: 29 December 2026

## Goal

Finish the expired batch warning gaps left by 2.7.0:

1. A Purchase that receives a batch whose expiry date is before the purchase
   date warns before save (the purchase can still save).
2. A Delivery Note that takes expired batch stock warns before save, using the
   same FEFO preview as Sales (the note can still save).

This is a warning only. Server rules do not block expired stock.

## Small choices (to keep 2.8.0 small)

- **Purchase warning is per entered line.** Batch-wise lines with a valid
  expiry date before the purchase date are listed with item name, batch
  number, expiry date and quantity. Lines with no expiry date, an expiry on
  the purchase date, a later expiry, a bad expiry, non-batch items and
  non-positive quantities are skipped. Date errors on the voucher date return
  `Enter a valid date (YYYY-MM-DD).`.
- **Delivery Note reuses the outbound preview.** The backend preview is now
  also exposed as `voucher_expired_batches` (the old `sale_expired_batches`
  command stays for compatibility). It uses the same `batch_state` and FEFO
  order as Sale, handles named batches ignoring case, and excludes the
  voucher being edited.
- **Warnings only:** Cancel stops the save. OK saves normally. Preview errors
  are ignored so the normal server validation still runs.
- **Not in 2.8.0:** blocking expired stock, blocking in the batch picker,
  expiry-based valuation changes, automatic write-off, warnings on Stock
  Journal, Manufacturing, Orders, Receipt Notes, Returns or Payments.

## Tasks

- [x] `core.rs`: doc update; `voucher_expired_batches` wrapper; new
  `purchase_expired_batches(conn, company_id, date, items)`.
- [x] `commands.rs`: `voucher_expired_batches` and `purchase_expired_batches`
  commands (read permission).
- [x] `lib.rs`: register both commands.
- [x] `api.ts`: `voucherExpiredBatches` and `purchaseExpiredBatches`.
- [x] `Vouchers.tsx`: Sale uses `voucherExpiredBatches`; Purchase save calls
  `purchaseExpiredBatches` and confirms with
  `This purchase receives expired batch stock: ... Save anyway?`.
- [x] `Phase6.tsx`: Delivery Note save calls `voucherExpiredBatches` and
  confirms with `This delivery note takes expired batch stock: ... Save
  anyway?`.
- [x] Tests: new `more_expired_batch_warnings_for_purchases_and_vouchers`.
- [x] Version 2.8.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.8.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.8.0.
- [x] Real AppImage window smoke test: Purchase warning shown; Cancel stops
  save; OK saves. Delivery Note warning shown (Sales Order #1 for batch-wise
  item `Syrup`, batch `exp1`); Cancel stops save; OK saves. A batch-wise
  stock item was seeded in the test database to run the check.
