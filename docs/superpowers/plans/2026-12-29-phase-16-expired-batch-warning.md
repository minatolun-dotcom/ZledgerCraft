# Phase 16 (2.7.0): Expired Batch Warning on Sales — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close a small limit left since 1.4.0: a Sale can take expired batch stock
with no warning. Now saving a Sale that would consume an expired batch asks
for confirmation first, in the same way the app warns about negative stock.
The sale is still allowed if the user confirms.

## Small choices (to keep 2.7.0 small)

- **Warning follows real use:** a new backend preview
  `sale_expired_batches(company_id, date, items, voucher_id)` uses the same
  batch state and FEFO order as a real Sale. It returns each expired batch the
  sale would take: item, batch number, expiry date, quantity.
  - A line with a batch number checks that batch. The batch name matches
    ignoring case, as on save.
  - A line with no batch number follows FEFO: earliest expiry first. Only the
    expired part of a line split across batches is listed.
  - A line on `date` is expired only when `expiry_date < date` (expiry on the
    sale date itself is not expired, same as Batch Summary).
  - Editing a Sale excludes that voucher's own lines from stock on hand.
  - Non-batch items, missing items and non-positive quantities are skipped.
  - Bad date returns `Enter a valid date (YYYY-MM-DD).`.
- **Warning only:** the backend does not block the sale. The Sale form calls
  the preview before save. If the list is not empty, it shows
  `This sale sells expired batch stock: <item> batch <no> (expired <date>,
  qty <qty>); .... Save anyway?`. Cancel stops the save; OK saves normally.
- **Read permission:** the preview command needs read permission only.
- **No change to other vouchers:** purchases, returns, stock journal,
  manufacturing, orders and notes do not call the preview. Delivery notes and
  invoices from notes are unchanged.

**Not in 2.7.0:** blocking expired stock, blocking expired stock at the batch
picker, expiry-based valuation changes, automatic write-off of expired stock.

---

## Task 1: Backend and tests

- [x] `models.rs`: `ExpiredBatchRow` (item_id, item_name, batch_no,
  expiry_date, qty).
- [x] `core.rs`: `sale_expired_batches(conn, company_id, date, items,
  exclude_voucher_id)` using `batch_state` and FEFO order.
- [x] `commands.rs`: `sale_expired_batches` command (read permission).
- [x] `lib.rs`: register `commands::sale_expired_batches`.
- [x] Tests: new `sale_expired_batch_warning_lists_batches_and_does_not_block`
  (not expired before expiry date, FEFO picks expired batch, line split across
  batches lists only expired part, named fresh batch gives no warning, named
  expired batch any case warns, non-batch item skipped, bad date error, edit
  excludes own voucher, expired sale still saves).
- [x] Check: `cargo test` (60 passed).

## Task 2: Frontend

- [x] `api.ts`: `ExpiredBatchRow` and `saleExpiredBatches` call.
- [x] `Vouchers.tsx` Sale form save: after the negative stock check, call
  `saleExpiredBatches`; confirm dialog with item, batch, expiry and quantity
  when any batch is expired.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company with a batch-wise item, expired
  batch stock, Sale form save shows the expired batch confirm dialog.
- [x] Version 2.7.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.7.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.7.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
