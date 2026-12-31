# Phase 6 (1.5.0): Orders, Manufacturing and Cost Centres — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done.

## Goal

Cover the sales and purchase cycle before and after the invoice, add simple
manufacturing from a Bill of Materials, and optional cost centres. Old books
with no orders, manufacturing or cost centres keep the same totals and stock
values.

## Small choices (to keep 1.5.0 small)

- **Orders:** Sales Order (`sales_order`) and Purchase Order (`purchase_order`)
  have a party ledger and item lines (qty, rate). No ledger entries, no GST,
  no stock movement, no due date. Order value is the sum of line amounts.
  Orders can be edited or deleted while no delivery/receipt or invoice uses
  them.
- **Order status:** per order line: ordered qty, delivered qty (sum of
  delivery_note lines that reference the order line), accepted qty (delivered
  qty, or direct invoice qty when an invoice is made from an order line without
  a delivery note). Status is `open` when accepted = 0, `partly` when
  0 < accepted < ordered, `closed` when accepted >= ordered (tolerance 1e-6).
  A closed order cannot be used again.
- **Delivery Note (`delivery_note`):** stock out, no ledger entry, no GST. It
  must reference a Sales Order. Lines reference the order lines and must be an
  order item; quantity cannot exceed ordered minus already delivered minus
  already invoiced directly. It takes stock out at FIFO / batch cost like a
  sale. Party is the order party. It can be edited or deleted only while no
  invoice references it. One delivery note may cover one order.
- **Receipt Note (`receipt_note`):** mirror of delivery note for Purchase
  Orders: stock in at the receipt line rate, no ledger entry, no GST. Quantity
  cannot exceed ordered minus already received minus already invoiced directly.
  Editable/deletable only while no purchase invoice references it.
- **Invoice from note:** when creating a Sales (Purchase) invoice from a
  Delivery (Receipt) Note, the invoice sets `ref_voucher_id` to the note and
  each line sets `ref_item_id` to the note line. Invoice qty must equal the
  note line qty (no partial invoice from one line in 1.5.0). Stock movement
  for linked lines is skipped because the note already moved stock. The
  invoice keeps normal GST, discount, charges and ledger posting. The note
  cannot be edited or deleted once an invoice references it. Direct order
  invoice (without a note) is not in 1.5.0; an order line can be delivered
  and then invoiced.
- **Manufacturing Journal (`manufacturing_journal`):** no ledger entries, no
  party, no GST. Lines use a new `item_role` column: exactly one `produce`
  line (finished item, qty > 0) and one or more `consume` lines (components,
  qty > 0). Cost of the produced qty = sum of consumed layer costs; produced
  layer cost = total cost / produced qty. Batch items follow the same batch
  rules as a sale for consume lines (explicit batch or FEFO) and require a
  batch/expiry on the produce line. Godown picker on each line. Stock Summary
  ignores same-company manufacturing in totals only through the layers
  (consume out, produce in).
- **Bill of Materials:** one BOM per finished item in `bom_lines` (parent item,
  component item, qty). Parent cannot be a component of itself; component qty
  > 0; unique component per parent. Manufacturing Journal form has a "Load
  BOM" button that fills consume lines for the selected finished item and
  scales component qty by produced qty / BOM output (BOM is per one unit of
  parent). BOM lines are optional for a manufacturing journal (manual
  components allowed).
- **Cost centres:** `companies.cost_centres_enabled` (default 0).
  `cost_categories` and `cost_centres` masters, company-scoped, unique names.
  A cost centre may have one optional category. `voucher_entries.cost_centre_id`
  is optional. When the company flag is off, the form hides the picker and
  the backend rejects a non-null cost centre. When on, each entry in Payment,
  Receipt, Contra, Journal, Sales, Purchase and returns can carry a cost
  centre. Cost centres do not change any total. Reports: Cost Centre Summary
  (per centre: total debit, total credit, net) and Cost Centre Allocation
  (entry rows with date, voucher, ledger, cost centre, category, debit,
  credit). Orders, notes, Stock Journal and Manufacturing Journal have no
  ledger entries, so no cost centre.
- **Post-dated vouchers:** a voucher with a date after today is allowed. The
  voucher form shows a clear warning when the date is in the future. No block.
- **Optional vouchers:** not in 1.5.0 (would touch every report). Note in
  known limits.

## Not in 1.5.0

Job work in/out, excise or VAT, production planning, optional vouchers,
direct order-to-invoice without a delivery/receipt note, partial invoice from a
delivery/receipt note line, BOM output other than one parent unit, cost centre
budgets or allocation splits within one entry, e-invoice/GST filing.

---

## Task 1: Schema and migration

- [x] `companies` add `cost_centres_enabled INTEGER NOT NULL DEFAULT 0`.
- [x] `vouchers` CHECK adds `sales_order`, `purchase_order`, `delivery_note`, `receipt_note`, `manufacturing_journal`.
- [x] `voucher_items` add `item_role TEXT NOT NULL DEFAULT ''`.
- [x] `voucher_entries` add `cost_centre_id INTEGER NULL REFERENCES cost_centres(id)`.
- [x] New tables `cost_categories (id, company_id, name, created_at, UNIQUE(company_id, name))`, `cost_centres (id, company_id, name, category_id NULL REFERENCES cost_categories(id), created_at, UNIQUE(company_id, name))`, `bom_lines (id, company_id, parent_item_id, component_item_id, qty, UNIQUE(company_id, parent_item_id, component_item_id))` with indexes on `voucher_entries(cost_centre_id)`, `bom_lines(parent_item_id)`.
- [x] `MIGRATIONS` list adds the new columns; `migrate_voucher_types` rebuilds when `"manufacturing_journal"` is missing from the table SQL.
- [x] `VOUCHER_TYPES` adds the 5 new types; `voucher_type_title` returns `Sales Order`, `Purchase Order`, `Delivery Note`, `Receipt Note`, `Manufacturing Journal`; `is_return_type` unchanged.
- [x] `list_voucher_prefixes` includes the new types automatically.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

## Task 2: Models, masters and commands

- [x] `CostCategory`, `CostCategoryInput`, `CostCentre`, `CostCentreInput`, `BomLine`, `BomLineInput`, `BomView`.
- [x] `VoucherInput` fields: `cost_centres` not needed; `EntryInput` adds `cost_centre_id: Option<i64>`; `ItemInput` adds `item_role: Option<String>`, `from_order_item_id` not needed (use `ref_item_id`).
- [x] `VoucherItemView` adds `item_role`, `ref_voucher_id`/`ref_voucher_no`/`ref_voucher_type` from line, and ordered/delivered helper fields not needed in voucher view.
- [x] `VoucherEntryView` adds `cost_centre_id`, `cost_centre_name`, `cost_centre_category`.
- [x] `Company` adds `cost_centres_enabled: bool`; command `set_cost_centres_enabled(company_id, enabled)` audits.
- [x] Company commands: `list_cost_categories`, `create_cost_category`, `delete_cost_category` (blocked when used by a centre), `list_cost_centres`, `create_cost_centre`, `delete_cost_centre` (blocked when used by entries), `set_cost_centres_enabled`.
- [x] BOM commands: `get_bom(company_id, parent_item_id)`, `save_bom(company_id, parent_item_id, lines)` (replace all lines in one transaction, validate parent/component belong to company, component != parent, qty > 0, no duplicates; audit `update`, `bom`).
- [x] Order commands: `list_order_options(company_id, kind)` returns open/partly orders with pending items (order item id, item, ordered qty, delivered/received qty, invoiced qty, pending qty, rate) for delivery/receipt forms; `order_book(company_id, from, to, kind)` report.
- [x] `get_voucher` returns `item_role`, cost centre fields, and source links; `day_book` includes new types.
- [x] Register all new commands in `commands.rs` and `lib.rs`.
- [x] Check: `cargo test`.

## Task 3: Voucher validation and posting rules

- [x] Voucher types constant order: existing 9 + `sales_order`, `purchase_order`, `delivery_note`, `receipt_note`, `manufacturing_journal`.
- [x] **Orders** (`create_voucher`/`update_voucher`):
  - Party ledger required and must be a party ledger (Debtors for sales_order, Creditors for purchase_order).
  - At least one item line with qty > 0 and rate >= 0; no GST, no charges, no due date, no batch/godown fields (reject or ignore: reject batch fields on order lines with `Orders cannot carry batch details.`).
  - No ledger entries; taxable/tax/total 0; line amount = round(qty x rate).
  - Update: reject if any delivery/receipt note or invoice references any order line (`Order '<no>' has linked vouchers.`).
  - Delete: same check; no stock or ledger impact.
- [x] **Delivery Note / Receipt Note**:
  - Must have `ref_voucher_id` pointing to a sales_order / purchase_order of the same company. Party comes from the order, not user input.
  - Lines must reference order lines of that order via `ref_item_id`; item must match; no duplicate order line; qty > 0.
  - Qty cap: `ref_item.qty - delivered_qty(ref_item) - direct_invoiced_qty(ref_item)`. Error: `Delivery quantity exceeds pending order quantity for '<item>'.` (purchase: `Receipt quantity ...`).
  - Delivery note takes stock out like a sales line: batch rules (tracked item explicit batch or FEFO; shortage error), godown default Main, cost comes from FIFO/batch layers. Receipt note adds a stock layer at line rate (qty, cost = qty * rate), no batch required unless item tracked (then batch_no required, expiry optional, same batch-different-expiry check).
  - No ledger entries, no GST, no charges, no due date; taxable/tax 0; total 0. Line amount = round(qty * rate) for receipt; delivery line amount = round(qty * rate) from order for display.
  - Update allowed only when no `sales`/`purchase` invoice has `ref_voucher_id` = this note. Revert old stock movements before applying new (validation up to date excluding this voucher).
  - Delete allowed only when no invoice references the note.
- [x] **Invoice from note**:
  - Sales/Purchase `VoucherInput` may carry `ref_voucher_id` = delivery_note/receipt_note id and lines with `ref_item_id` = note line id. When `ref_voucher_id` is a delivery/receipt note (not a return), the invoice is in "from note" mode:
    - Party ledger must match note party; item ledger required as usual; note must not already be invoiced (`This note is already invoiced.`).
    - Every line must reference a distinct note line; item and qty must match note line qty (`Invoice quantity must equal delivery note quantity for '<item>'.`). Rate defaults to note rate, discount/charges/GST/due date rules normal.
    - Stock movement for these lines is skipped (note already moved stock). Ledger posting normal (Dr party, Cr sales, Cr GST; charges). Batch/godown fields are copied from the note, not required in input.
    - Returns/edits: invoice edit allowed normally (returns linked to invoice block edits as before); deleting invoice frees the note again (note can be edited/deleted) but stock is not restored because the note still holds the stock movement. Editing/deleting note blocked while invoice exists.
  - Direct sales/purchase without ref behave as in 1.4.0.
- [x] **Manufacturing Journal**:
  - No entries, no party, no item ledger, no GST, no charges, no ref, no due date.
  - Lines carry `item_role`: exactly one `produce` line, at least one `consume` line, other lines rejected (`Manufacturing Journal lines need a role: produce or consume.`).
  - Produce: qty > 0, rate must be 0 in input (cost comes from components; ignore input rate and store 0). Batch items require batch_no (expiry optional/matching batch) and are added to that batch; non-batch rejected batch fields. Godown default Main.
  - Consume: qty > 0, batch rules like a sale (tracked explicit/FEFO, shortage error); godown default Main.
  - Built lines: amount 0 for produce (cost computed in valuation), consume lines amount 0? Store rate 0/amount 0; valuation computes cost from consumed layers. Simpler: store line amount and rate 0; manufacturing cost derived from layers.
  - Validation order: validate all consume availability up to date excluding this voucher before saving; then valuation computes cost.
- [x] **Cost centre on entries**: `EntryInput.cost_centre_id`; when company flag off and non-null: `Enable cost centres first.`; when on, centre must belong to company (`Select a valid cost centre.`). Insert `cost_centre_id` into `voucher_entries`; update/delete cascade normal. Allowed on all vouchers that have entries; rejected on no-entry voucher types (`These vouchers cannot carry a cost centre.` if entries are passed).
- [x] **Post-dated warning**: backend allows future dates; frontend shows warning only.
- [x] **Insert lines**: `voucher_items` 19 columns; `get_voucher` reads them and joins ref voucher/item.
- [x] Check: `cargo test`.

## Task 4: Valuation, order book and cost centre reports

- [x] Valuation movement rules:
  - Existing movement types unchanged (sales, purchase, sales_return, purchase_return; stock_journal and orders ignored).
  - `delivery_note`: stock out at FIFO/batch cost like a sales line, using line qty/rate0? Cost comes from layers; no COGS ledger (no ledger entry).
  - `receipt_note`: stock in at cost = line amount (qty * rate).
  - `sales` / `purchase` lines with `ref_item_id` pointing to a delivery_note / receipt_note line: skip stock movement (already handled by note).
  - `manufacturing_journal`: consume lines take stock out and sum layer costs; produce line adds stock in at total consume cost (cost per unit = total / qty). Batch layers handled per batch for produce and consume; non-batch produce goes to FIFO queue in date order. A journal with missing consume stock is an error at save time.
  - Stock Summary and Batch Summary include notes and manufacturing movements; value and negative flag as before.
- [x] `order_book(company_id, from, to, kind)`:
  - kind `sales` (sales_order) or `purchase` (purchase_order).
  - One row per order line: voucher id/no/prefix, date, party, item, ordered qty, delivered/received qty, invoiced qty (via note invoice), pending qty = ordered - accepted, rate, amount, line status (open/partly/closed), plus orders with no lines excluded.
  - Totals: pending value and order value.
- [x] `list_order_options(company_id, kind)`: orders with at least one pending line, with party and pending lines (order item id, item id/name/unit/decimals, ordered qty, delivered/received qty, pending qty, rate). Used by delivery/receipt form.
- [x] Cost centre reports:
  - `cost_centre_summary(company_id, from, to)`: per centre (and category) total debit, total credit, net = debit - credit; only entries in vouchers dated in range; zero-activity centres omitted or shown? Show centres with activity, sorted name; totals.
  - `cost_centre_allocation(company_id, from, to, centre_id optional)`: entry rows: date, voucher type/no/prefix, voucher id, ledger name/group, cost centre, category, debit, credit, narration.
- [x] `day_book` includes new voucher types; voucher detail links show `Against ...`.
- [x] `company_overview` voucher count includes new types; no change to old totals.
- [x] Check: `cargo test`.

## Task 5: Frontend

- [x] `api.ts`: types and methods for cost categories/centres, BOM, order options, order book, cost centre reports, `set_cost_centres_enabled`, voucher types, `item_role`, entry `cost_centre_id`, new view fields; `voucherTitle`.
- [x] `Masters.tsx`:
  - Menu: `B` Bills of Material, `C` Cost Centres. New screens.
  - BOM screen: pick finished item; table of component item + qty + remove; Add Component; Save; shows existing lines on select; Esc back; CSV not needed.
  - Cost Centres screen: Enable/Disable cost centres toggle; categories list (add/delete) and centres list (name, category select, add/delete). Uses company flag; delete errors shown.
- [x] `Vouchers.tsx`:
  - Menu entries and keys: `O` Sales Order, `U` Purchase Order, `L` Delivery Note, `R` Receipt Note, `M` Manufacturing Journal (verify keys not already used; keep F4–F10, Alt+F8/F9, D).
  - Order form (sales/purchase): party combobox (all ledgers; backend checks group), item rows qty/rate, narration, date, total; no GST, charges, godown, batch, due date. Save/alter. Future date warning banner.
  - Delivery Note / Receipt Note form: pick open order (Combobox or select from `listOrderOptions`), loads party and pending lines with pending qty; enter qty per line up to pending; item batch/godown fields for delivery (tracked items, like sale) and receipt (tracked items require batch/expiry); save calls createVoucher with `voucher_type`, `ref_voucher_id`, lines with `ref_item_id`. Future date warning.
  - Invoice from note: Day Book detail on delivery/receipt note has **Make Invoice** button (key `I`? hint) that opens Sales/Purchase form prefilled: party, lines with `ref_item_id`, rate, qty fixed; user can add discount/charges; save passes `ref_voucher_id` note id and line `ref_item_id`; the backend skips stock movement. Also Sales/Purchase form must show a "From Delivery Note #n" banner when editing such invoice and disable qty edits.
  - Manufacturing Journal form: finished item picker + qty, Load BOM button (fills consume lines), consume rows with item/qty/batch/expiry/godown, add row, narration, date; save via items with `item_role` and `createVoucher`; no ledger/party.
  - Cost centre picker on entry lines in the existing ledger voucher form (Payment, Receipt, Contra, Journal, and Sales/Purchase/returns via their entry lines? Sales/purchase entries are generated by backend; to allow cost centre per entry, add optional `entry_cost_centres`? Simplify: for invoice/return vouchers, add one cost centre dropdown "Cost Centre (all ledger lines)" applied to item ledger entry? Hmm plan needs exact design. Better: backend applies a single `cost_centre_id` from `VoucherInput` to all entries? But entries are posted automatically; user cannot choose per entry. Roadmap says optional cost centre per voucher entry. For payment/receipt/contra/journal manual entry lines have cost centre select. For sales/purchase/returns, entries generated; could expose cost centre select per line? Add `VoucherInput.cost_centre_id` applied to all ledger entries of that voucher (the party/item/tax entries) — simpler. Add optional select "Cost Centre" on voucher header for all voucher types with entries; backend sets cost_centre_id on every generated entry (or on manual entry lines each line selector). For manual ledger vouchers, per-line select; for invoice/return vouchers, header select applied to all entries. When disabled hide. Document in plan.
  - Future date warning: red/yellow message under date when date > today in all entry forms; save allowed.
  - Return forms and stock journal unchanged except future date warning.
- [x] `Reports.tsx`:
  - Menu: Order Book (`O`? Reports current keys check free), Cost Centre Summary, Cost Centre Allocation with date range; order book kind toggle Sales/Purchase with `S`/`P`? CSV export for all three (Order Book columns, cost centre reports).
  - Views show order status, pending qty, totals.
- [x] `DayBook.tsx`: detail for orders/notes/manufacturing: show linked order/note (`Against Delivery Note #n`), item table with roles for manufacturing, status; Make Invoice button for delivery/receipt notes when not invoiced; edit/delete restrictions messages from backend.
- [x] `InvoiceView.tsx`: works for sales/purchase from note (already uses voucher fields). No changes needed except title maybe.
- [x] Check: `npm run build`.

## Task 6: Tests

- [x] Update old literal structs with `..Default::default()` as needed.
- [x] `orders_and_notes_limit_quantities_and_skip_ledgers`: create sales order (no entries, stock unchanged); delivery note partial (stock out, no entries); cap error when exceeding pending; status partly then closed; delete/edit protections; receipt/purchase analog; order book statuses and pending values.
- [x] `invoice_from_delivery_skips_second_stock_move`: delivery note consumes stock at FIFO cost; sales invoice from delivery posts balanced ledger with GST and does not change stock value/COGS again; note locked; delete invoice frees note; editing note blocked while invoice exists; purchase analog with receipt note at receipt rate.
- [x] `manufacturing_journal_consumes_bom_and_values_finished`: two components with stock; BOM saved; manufacturing produces finished qty; components decrease FIFO; finished stock value = consumed layer cost; batch item manufacturing consume/produce works; validation errors for role count, missing component stock, self BOM.
- [x] `cost_centres_optional_and_reports`: disabled company rejects cost centre; enable; create category/centre; payment/journal entries with cost centre; summary debit/credit/net ties to entries; allocation rows; delete centre/category rules; old entries unaffected.
- [x] `phase6_migration_and_old_books`: old 1.4 DB opens; new tables/columns; cost centres off; old stock summary/P&L/trial balance numbers unchanged; demo company still balances (existing test).
- [x] Check: `cargo test`.

## Task 7: Docs, version and release

- [x] Version `1.5.0` in `package.json`, `package-lock.json` (root + app), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`.
- [x] `docs/RELEASE_NOTES_1.5.0.md`; README (features, keys, known limits); design doc `## 1.5 Phase 6 (added)`; roadmap 1.5.0 Done, 1.6.0 Next; plan checkboxes.
- [x] `scripts/independent_check.sh` expects `ZledgerCraft_1.5.0_amd64.AppImage` and `docs/RELEASE_NOTES_1.5.0.md`.
- [x] `cargo test`, `npm run build`, `npm run tauri build -- --bundles appimage`; copy AppImage to `ZledgerCraft/ZledgerCraft_1.5.0_amd64.AppImage`; print sha256.
- [x] Run `./scripts/independent_check.sh`; must exit 0.
- [x] UI smoke on extracted AppImage: load demo, create BOM + manufacturing journal, create sales order + delivery note + invoice from delivery, enable cost centres + add centre and voucher entry, view Order Book and Cost Centre reports, Day Book details; then clean test app data and `/tmp`. Record what was and was not viewed.
