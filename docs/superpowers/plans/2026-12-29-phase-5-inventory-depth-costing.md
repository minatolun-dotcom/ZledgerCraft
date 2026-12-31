# Phase 5 (1.4.0): Inventory Depth and Costing — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done.

## Goal

Real stock handling: line discounts, freight/other charges, batches with expiry,
godowns, stock journal, reorder levels and a negative stock warning. Books
without these features keep the 1.3.0 totals and values.

## Small choices (to keep 1.4.0 small)

- **Discount:** one discount per line, either percent (0 < p <= 100, up to 2
  decimals) or amount in paise. Discount must be less than the line gross
  amount. `voucher_items.gross_amount` = round(qty * rate), `discount_amount`
  as entered, `amount` = gross - discount (taxable). GST is on `amount`.
- **Charges:** optional lines of `{ ledger_id, amount }` on sales, purchase,
  credit note and debit note. Charge ledger must belong to the company and must
  not be the party, the sales/purchase ledger, a GST tax ledger or a cash/bank
  ledger. Charges are posted without GST. Sales/credit note credit the charge
  ledger; purchase/debit note debit it. `voucher_charges` stores them.
- **Batches:** `stock_items.track_batches` flag (off for old items). Purchase
  lines need `batch_no` (1..40 chars); `expiry_date` is optional (YYYY-MM-DD).
  Sales lines may give a batch; if empty, stock is consumed first-expiry-first-out
  (empty expiry last, then batch no, then receipt order). A sale line that spans
  batches is split into one line per batch. Shortage for a batch item is an
  error. Credit notes restore the original line batch at its original cost.
  Debit notes remove from the original purchase batch first.
- **Godowns:** every company has a primary godown `Main` (seeded and added by
  migration for old companies). `voucher_items.godown_id` defaults to Main.
  Purchase lines add to their godown; sales lines take from their godown.
  Stock Journal (`stock_journal`) moves one item quantity from a godown to
  another godown, same item and same batch. It has no ledger entries, no GST
  and no party. Source must have enough stock in that godown/batch up to the
  voucher date. Item identity reclassification is not in 1.4.0.
- **Reorder:** `stock_items.reorder_level` (qty, default 0). Stock Reorder
  report lists items with reorder level > 0 and closing qty <= reorder level,
  with shortage.
- **Batch valuation:** batch-tracked items use batch layers with expiry-first
  consumption and exact paise layer costs; non-batch items keep the 1.3.0 FIFO
  logic (layers now carry exact cost so a discounted purchase values at its net
  cost).
- **Stock Summary:** item totals include stock journal effects (a transfer
  leaves item totals unchanged). Batch Summary gives per (item, batch, expiry)
  opening, in, out, closing qty and closing value.
- **Negative stock warning:** voucher form checks stock on save of a sales
  voucher and asks for confirmation with `window.confirm` if a line takes stock
  below zero.

## Not in 1.4.0

Manufacturing, job work, compound units, rate revision history, stock journal
item reclassification, GST on freight/charges, reorder quantity.

---

## Task 1: Schema and migration

- [x] `stock_items` add `track_batches INTEGER NOT NULL DEFAULT 0`, `reorder_level REAL NOT NULL DEFAULT 0`.
- [x] New table `godowns (id, company_id, name, is_primary, created_at, UNIQUE(company_id, name))`.
- [x] New table `voucher_charges (id, voucher_id, ledger_id, amount, position)` with index on voucher_id.
- [x] `voucher_items` add `gross_amount INTEGER NOT NULL DEFAULT 0`, `discount_amount INTEGER NOT NULL DEFAULT 0`, `batch_no TEXT NOT NULL DEFAULT ''`, `expiry_date TEXT NOT NULL DEFAULT ''`, `godown_id INTEGER NULL REFERENCES godowns(id)`, `to_godown_id INTEGER NULL REFERENCES godowns(id)`.
- [x] Migrations list adds the new columns. Init: for companies without a godown insert `Main` primary; set `voucher_items.gross_amount = amount` where 0; set `godown_id` to Main where NULL.
- [x] `migrate_voucher_types` rebuilds when the table SQL lacks `"stock_journal"`; the copy keeps the new item columns (items table unchanged by the rebuild).
- [x] `seed_company` inserts `Main` godown.
- [x] `VOUCHER_TYPES` adds `stock_journal`; `voucher_type_title` returns `Stock Journal`; `is_return_type` stays sales/purchase return only.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

## Task 2: Models and masters (stock item, godowns)

- [x] `ItemInput` adds `discount_percent: Option<f64>`, `discount_amount: Option<i64>`, `batch_no: Option<String>`, `expiry_date: Option<String>`, `godown_id: Option<i64>`, `to_godown_id: Option<i64>`; derive `Default`.
- [x] `VoucherInput` adds `charges: Option<Vec<ChargeInput>>`; `ChargeInput { ledger_id, amount }`. Derive `Default`.
- [x] `VoucherItemView` adds `gross_amount`, `discount_amount`, `batch_no`, `expiry_date`, `godown_id`, `godown_name`, `to_godown_id`, `to_godown_name`.
- [x] `VoucherDetail` adds `charges: Vec<VoucherChargeView>` (`ledger_id`, `ledger_name`, `amount`).
- [x] `StockItem` adds `track_batches: bool`, `reorder_level: f64`; `StockItemInput` adds `track_batches: Option<bool>`, `reorder_level: Option<f64>`.
- [x] New models: `Godown`, `GodownInput`, `BatchSummaryRow`, `BatchSummary`, `StockReorderRow`, `StockReorder`.
- [x] `list_godowns`, `create_godown` (trim name, unique per company, max 50 chars), `delete_godown` (not primary, not used in voucher_items). Audit each.
- [x] Stock item prepare/insert/update handle the two new fields: reorder level finite, 0..=1e9 (`"Reorder level must be zero or more."`); track_batches flag.
- [x] Commands and `lib.rs` register `list_godowns`, `create_godown`, `delete_godown`, `batch_summary`, `stock_reorder`.
- [x] Check: `cargo test`.

## Task 3: Voucher validation — discounts, charges, batches, godowns, stock journal

- [x] `char_safe` helpers: `batch_no` trimmed, max 40 chars (`"Batch number is too long (max 40 characters)."`), no control chars; `expiry_date` either empty or `valid_date` (`"Enter a valid expiry date (YYYY-MM-DD)."`).
- [x] Sale/purchase lines: validate discount (both percent and amount non-zero: `"Enter either a discount percent or a discount amount, not both."`; percent 0..=100 finite; amount >= 0; discount < gross: `"Discount must be less than the line amount."`). Compute gross, discount, taxable; GST on taxable. Validate item track_batches flag.
- [x] Charges: only on sales, purchase, sales_return, purchase_return; each amount > 0; ledger belongs to company; reject party/item/GST/cash/bank ledgers; distinct ledgers (`"Charge ledger 'X' appears more than once."`). No charges on other voucher types.
- [x] Sale lines for non-batch items: no batch_no/expiry accepted (`"Item 'X' is not batch-wise."` if given). For batch items: given `batch_no` consumes that batch; empty batch auto-FEFO expands the line into per-batch built lines. Availability check over all stock movements up to and including the voucher date, excluding the voucher being edited. Shortage: `"Not enough stock in batch '<batch>' for '<item>'."` or `"Not enough stock for '<item>'."`.
- [x] Purchase lines for batch items: require batch_no (`"Enter a batch number for '<item>'."`); reject if the item already has that batch with a different expiry (`"Batch '<batch>' of '<item>' already has expiry <date>."`).
- [x] Godown: `godown_id` must exist and belong to the company (`"Select a valid godown."`), default primary godown. Sale line from a godown with insufficient godown qty? (Not checked; only stock journal checks godown availability.)
- [x] Returns: copy original line discount/batch/expiry/godown; compute return gross from orig rate * qty, pro-rate original discount (round(orig_discount * qty / orig_qty)), taxable = gross - discount; GST on taxable. Reject batch fields on return input (ignored). `taxable_total` uses discounted value.
- [x] Stock journal: no entries, no party/item ledger, no ref, no charges. At least one item line. Each line: qty > 0, valid item of company, `godown_id` and `to_godown_id` required and different; item tracked requires batch_no (valid for that item's existing batches) and expiry matches the batch; check source godown has enough qty of that item (batch if tracked) up to date. Built items have amount 0, rate 0, no GST; voucher taxable/tax = 0; total 0. No due date.
- [x] Entry posting with charges: sales/credit note: party Dr total+charges, item ledger Cr taxable, tax Cr, charge ledgers Cr. Purchase/debit note: item ledger Dr taxable, tax Dr, charge ledgers Dr, party Cr total+charges. Returns reverse as now and add charges on the same side as the item ledger.
- [x] `Bill` totals: party entry includes charges automatically.
- [x] Insert `voucher_charges` rows; `update_voucher` and `delete_voucher` clear them.
- [x] `get_voucher` reads charges and new item fields/godown names.
- [x] `return_source` returns original lines already split per batch; each has discount applied in `rate`? Keep `rate` gross and compute return amount as gross - pro-rated discount (frontend uses same formula; server is source of truth).
- [x] Tests (see Task 6) for these rules.
- [x] Check: `cargo test`.

## Task 4: Valuation and new reports

- [x] Refactor valuation layers to keep exact cost (`qty` + `cost: f64`) so discounted purchase net amounts value exactly; non-batch items remain FIFO by receipt and returns reverse original chunks; existing values unchanged.
- [x] Batch-tracked items: layers keyed by batch (batch_no, expiry_date). Opening qty goes to batch `Opening` (empty expiry). Purchase adds to its batch. Sales consume from the line batch FIFO. Sales return restores to its line batch at original cost chunks. Purchase return removes from the original purchase batch/layer first. Stock journal same-item lines do not change item totals. FEFO was already applied at entry time, so sales lines carry their batch.
- [x] `stock_summary` uses the new valuation (totals and negative flag unchanged; godown moves ignored).
- [x] `batch_summary`: tracked items only; rows `item_id, item_name, unit_name, unit_decimals, batch_no, expiry_date, opening_qty, in_qty, out_qty, closing_qty, closing_rate, closing_value, expired (expiry < as_on && closing_qty > 0)`; sorted item, expiry (empty last), batch; totals closing_value.
- [x] `stock_reorder`: items with reorder_level > 0 and closing_qty <= reorder_level; rows `item_id, name, group_name, unit_name, unit_decimals, closing_qty, reorder_level, shortage, closing_value, negative`; totals shortage (qty not totaled across units).
- [x] Check: `cargo test`.

## Task 5: Frontend

- [x] `api.ts`: new types/fields; `Godown`, `BatchSummary`, `StockReorder`, charges, item extras; methods `listGodowns`, `createGodown`, `deleteGodown`, `batchSummary`, `stockReorder`; `voucherTitle`/type unions add `stock_journal`.
- [x] `Vouchers.tsx`:
  - `stock_journal` menu entry (`F10`): entry form with item, qty, batch (if tracked), from godown, to godown; no GST/party; save calls `createVoucher` with items; Day Book opens detail.
  - Sales/purchase item lines: discount field (text: `10%` = percent, `50` = amount), net amount shown, GST on net; batch no + expiry inputs shown for batch items (sales batch optional = FEFO; purchase required); expiry uses date input; godown select per line (when multiple godowns); stock item list loads godowns.
  - Charges block for sales/purchase/returns: add charge line (ledger combobox + amount), remove; included in grand total and save payload.
  - Save payload includes discount_percent or discount_amount, batch_no, expiry_date, godown_id, charges.
  - Negative stock warning on sales save: load `stockSummary` at voucher date; add back old qty for edited voucher lines; if any line qty makes projected closing qty < 0, `window.confirm` with item and quantity; cancel aborts.
  - Return form: show batch for tracked lines; itemTotal uses discounted net (rate * qty - pro-rated discount) matching server.
- [x] `Masters.tsx`: stock item form adds "Batch-wise" checkbox and "Reorder Level"; list shows Reorder/Batch info; menu adds `W` Godowns list (create/delete like Units).
- [x] `Reports.tsx`: menu adds `E` Batch Summary and `Q` Stock Reorder (check free keys); views with As On/Range date and optional CSV; Batch Summary shows expiry and expired flag; Stock Reorder shows shortage.
- [x] `InvoiceView.tsx`: show discount column/summary when any line has discount and list charges; grand total includes charges. `DayBook.tsx` detail shows batch, godown, discount and charges.
- [x] Check: `npm run build`.

## Task 6: Tests

- [x] Update all `ItemInput`, `VoucherInput`, `StockItemInput` literals with `..Default::default()`.
- [x] `line_discounts_and_charges_post_gst_on_net`: discount % + amount, charge line; check taxable, GST, party total, ledger entries, saved detail; invalid discount and invalid charge ledger errors; purchase with charge.
- [x] `batches_fefo_costing_and_batch_summary`: two purchases with different expiry/rate, sale without batch consumes earlier expiry; COGS matches; batch summary rows; credit note restores original batch; purchase return pulls original batch; missing batch errors.
- [x] `stock_journal_moves_between_godowns`: godown create, purchase into godown, stock journal transfer, insufficient error, totals unchanged, godown delete rules.
- [x] `reorder_levels_report_and_inventory_defaults`: reorder report lists shortage, negative flag; old DB gets Main godown, batch-off, reorder 0, gross = amount; old stock summary/COGS values match.
- [x] Demo company still balances.
- [x] Check: `cargo test`.

## Task 7: Docs, version and release build

- [x] Version `1.4.0` in `package.json`, `package-lock.json` (root + app), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`.
- [x] `docs/RELEASE_NOTES_1.4.0.md`; README (new features, keys, CSV unchanged, known limits); design doc `## 1.4 Phase 5 (added)`; roadmap 1.4.0 Done, 1.5.0 Next; plan checkboxes.
- [x] `scripts/independent_check.sh` expects `ZledgerCraft_1.4.0_amd64.AppImage` and `docs/RELEASE_NOTES_1.4.0.md`.
- [x] `cargo test`, `npm run build`, `npm run tauri build -- --bundles appimage`; copy AppImage to `ZledgerCraft/ZledgerCraft_1.4.0_amd64.AppImage`; print sha256.
- [x] Run `./scripts/independent_check.sh`; must exit 0.
- [x] UI smoke on the extracted AppImage: load demo, add reorder level and batch flag on a stock item, enter a sale with discount + charge, confirm batch item sale and stock reorder report, create a godown and stock journal, confirm Day Book/detail, then remove test app data and `/tmp` files. Record what was and was not viewed.
