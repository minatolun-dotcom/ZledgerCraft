# ZledgerCraft 1.4.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Line discounts** on Sales, Purchase, Credit Note and Debit Note: type a
  percent like `10%` or an amount like `50` per line. GST is charged on the
  discounted value.
- **Other charges** (freight, packing, etc.) on Sales, Purchase and returns:
  add a ledger and amount per charge. No GST on charges; each charge posts to
  its own ledger.
- **Batch and expiry tracking**: mark a stock item **Batch-wise stock**.
  Purchases ask for a batch number and optional expiry. Sales can name a batch
  or leave it empty to take the earliest expiry first (FEFO).
- **Godowns and Stock Journal** (`F10`): create godowns under Masters (`W`),
  pick a godown on each item line, and move stock between godowns with a Stock
  Journal. Stock Journal has no ledger entry.
- **Reorder levels**: set a reorder level on a stock item. Reports > **Stock
  Reorder** (`Q`) lists items at or below their level with shortage.
- **Batch Summary** report: Reports > **Batch Summary** (`E`) shows opening,
  in, out, closing quantity and value for each batch, and marks expired stock.
- **Negative stock warning**: saving a Sales voucher that takes stock below
  zero asks for confirmation with the item names and quantities.
- Books without batches, discounts or godowns give the same stock values and
  COGS as 1.3.0.

## Discounts and charges

- Each item line on Sales, Purchase, Credit Note and Debit Note has a
  **Discount** box. `10%` is a percent (greater than 0, up to 100; up to 2
  decimals). A plain number like `50` is an amount in rupees.
  - Gross = round(qty x rate). Taxable = gross - discount. GST is on taxable.
  - A discount must be less than the line gross amount. You cannot give both a
    percent and an amount for one line.
- **Other Charges** table under the item lines (Sales, Purchase, returns):
  - Add a charge line with a ledger and an amount greater than zero.
  - The charge ledger cannot be the party ledger, the Sales/Purchase ledger,
    a GST tax ledger, cash/bank or Debtors/Creditors. The same ledger cannot
    appear twice.
  - No GST is added to charges. Sales and Credit Notes credit the charge
    ledger; Purchase and Debit Notes debit it. The party total includes
    charges.
  - Charges are allowed only on Sales, Purchase, Credit Note and Debit Note.
- Returns copy the original line discount and pro-rate it by the returned
  quantity: round(original discount x return qty / sold qty). The return
  amount is gross - pro-rated discount, and GST is on that amount.
- Item line discount is stored on the line; Day Book detail and invoice view
  show the discount and charge lines.

## Batches and expiry

- Stock item form has a **Batch-wise stock** checkbox (off by default).
- Purchase lines for batch-wise items need a batch number (max 40 characters);
  expiry date is optional. The same batch with a different expiry is rejected:
  `Batch '<batch>' of '<item>' already has expiry <date>.`
- Sales lines for batch-wise items can give a batch number. Leave it empty to
  let the app take batches first-expiry-first-out (empty expiry last, then
  batch number, then receipt order). A sale line that spans batches is split
  into one line per batch.
- A shortage is an error: `Not enough stock in batch '<batch>' for '<item>'.`
  or `Not enough stock for '<item>'.`
- Credit Notes restore stock to the original batch at the original cost.
  Debit Notes take stock from the original purchase batch first.
- Batch Summary shows opening, in, out, closing quantity, closing rate and
  value per item, batch and expiry. Expired batches (expiry before the report
  date with stock left) are marked. CSV export with `X`.

## Godowns and Stock Journal

- Every company has a primary godown named `Main`. Old databases get `Main`
  added on open and existing item lines move to it.
- Masters > **Godowns** (`W`): add a godown (unique name, up to 50
  characters) or delete one. The primary godown cannot be deleted. A godown
  used by any item line cannot be deleted.
- Sales, Purchase and returns have a godown picker on each line when the
  company has more than one godown. The default is `Main`.
- Transactions > **Stock Journal** (`F10`): moves one item quantity from a godown
  to another. No party, no GST, no ledger entry.
  - Each line needs item, quantity greater than zero, From godown and To
    godown (different).
  - For batch-wise items, give an existing batch number; expiry must match
    the batch.
  - The From godown must have enough stock for that item (and batch) up to
    the voucher date.
  - Stock Summary totals are unchanged by a godown transfer; Batch Summary
    also ignores same-item transfers.

## Reorder levels and reports

- Stock item form has **Reorder Level** (zero or more; default 0). The list
  shows the level and batch flag.
- Reports > **Stock Reorder** (`Q`): choose an As on date. Lists items with
  reorder level greater than zero and closing quantity at or below the level.
  Shows closing quantity, reorder level, shortage and closing value; negative
  stock rows are marked. CSV export with `X`.
- Stock valuation:
  - Non-batch items keep FIFO in receipt order, now with exact paise cost
    layers. A discounted purchase values stock at its net cost.
  - Batch-wise items keep separate layers per batch and expiry.
  - Sales and purchase returns still reverse at original cost.

## Negative stock warning

- Saving a Sales voucher checks stock at the voucher date. If any line would
  take closing stock below zero, a confirmation box lists the items and
  quantities. Cancel stops the save; OK saves anyway. Editing a Sales voucher
  adds its old quantities back before the check.

## Data safety

- New columns and tables are added on open for old databases: `godowns`,
  `voucher_charges`, and new fields on `stock_items` and `voucher_items`.
  Existing drafts get `Main` godown and gross = amount where needed. No old
  data is removed or rewritten.
- Every create, update and delete writes to the audit log.

## Known limits

- Linux AppImage is the only built and tested package. Windows steps are
  documented but not tested.
- Sending expired batch stock is allowed; Batch Summary only marks it.
- Charges are not split per item line and carry no GST.
- Stock Journal moves quantity between godowns only; it does not reclassify
  one item into another.
- Out of scope for 1.4.0: manufacturing, job work, compound units, rate
  revision history, purchase/sales orders, cost centres, payroll, GST portal
  filing, e-invoice / e-way bill, multi-currency, TDL scripting, multi-user.
