# ZledgerCraft 1.5.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Sales Orders** (`O`) and **Purchase Orders** (`U`): item lines with quantity
  and rate. They do not post ledger entries, GST or stock.
- **Delivery Notes** (`L`) and **Receipt Notes** (`R`): pick an open order,
  load its pending lines and enter quantities up to the pending quantity.
  Delivery takes stock out at FIFO or batch cost. Receipt adds stock at the
  order rate. Both have no ledger entry and no GST.
- **Make Invoice**: open a Delivery or Receipt Note in Day Book and press `I`
  (or click **Make Invoice**). Quantities are fixed to the note. The invoice
  posts party, sales/purchase, GST, charges and discount normally, but does
  not move stock a second time. Delete the invoice to unlock the note.
- **Order Book** report (`M`): ordered, delivered/received, invoiced and
  pending quantity per order line, status (open, partly, closed), order value
  and pending value. Toggle Sales Orders / Purchase Orders; export CSV.
- **Bill of Material**: Masters > **Bills of Material** (`B`). Pick a finished
  item and add component items with quantity per unit.
- **Manufacturing Journal** (`M`): one Produce line and at least one Consume
  line. **Load BOM** fills consume lines from the finished item's BOM.
  Consumed stock leaves FIFO/batch; finished stock enters at the consumed
  cost. Batch-wise items work for both consume and produce lines. No ledger
  entry.
- **Cost Centres**: Masters > **Cost Centres** (`C`). Cost centres are off by
  default. Enable them for the company, add categories and cost centres, then
  pick a cost centre on a voucher form. Cost centres do not change any total.
- **Cost Centre Reports**: Reports > **Cost Centre Summary** (`J`) and
  **Cost Centre Allocation** (`Z`), with date range, centre filter and CSV
  export.
- **Future date warning**: voucher forms show a warning when the date is after
  today. Saving is allowed.
- Old books with no orders or cost centres look and total the same.

## Rules and limits

- Delivery quantity cannot exceed the pending order quantity. Receipt follows
  the same rule.
- A note can be invoiced once. While an invoice references it, the note cannot
  be edited or deleted. Deleting the invoice frees the note; stock stays
  moved by the note.
- Orders and notes cannot carry GST, charges, due dates or ledger entries.
- Manufacturing Journal needs exactly one Produce line and at least one
  Consume line. Consuming more stock than available is an error.
- Cost centres cannot be used while disabled for the company.
- Not in 1.5.0: job work in/out, excise or VAT, production planning, optional
  vouchers, direct order-to-invoice without a note, partial invoice from a
  note line, BOM output other than one parent unit, cost centre budgets or
  split allocation within one entry, e-invoice/GST filing.

## Upgrade

Open the app normally. Existing databases gain the new columns and tables in
place. Cost centres start disabled. No data is lost.
