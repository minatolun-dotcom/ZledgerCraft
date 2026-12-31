# ZledgerCraft 1.1.0 Release Notes

Release date: 28 December 2026

## Highlights

- **Bill-wise settlements**: Receipt and Payment vouchers can settle open Sales
  and Purchase bills from a **Settle Bills** table in the voucher form.
- **Outstanding and ageing reports**: new **Receivables** (`R`) and
  **Payables** (`Y`) reports with days and ageing buckets.
- **Invoice print view**: press `P` in Day Book detail for Sales, Purchase,
  Credit Note and Debit Note vouchers. Ledgers now have an optional address.
- **Lock Books**: set a lock date per company (`L` on Gateway) to block
  create, edit and delete of vouchers dated on or before that date.
- **CSV export**: press `X` on reports to export CSV files to the app data
  `exports/` folder.

## Bill-wise settlements

- Receipt settles Sales bills; Payment settles Purchase bills.
- Checks: allocation amount must be more than zero, the bill must be in the
  same company and of the right type, each bill can appear once per voucher,
  the total per ledger cannot exceed the posted party amount, and no bill can
  receive more than its open balance.
- The open balance is the bill party amount minus linked returns minus
  allocations.
- Editing or deleting a receipt/payment frees the allocated amount. Invoices
  with allocations cannot be edited or deleted. A credit/debit note that would
  cut a bill below its allocated total is rejected with a clear message.

## Outstanding and ageing

- Receivables: sales bills with `date <= as_on`, with receipts and sales
  returns up to `as_on` counted.
- Payables: purchase bills with `date <= as_on`, with payments and purchase
  returns up to `as_on` counted.
- Buckets: `0-30`, `31-60`, `61-90`, `>90` days from the bill date. Paid bills
  are left out.

## Invoice print view

- In Day Book detail, press `P` or click **Print (P)** for a Sales, Purchase,
  Credit Note or Debit Note voucher.
- Shows company name, address, state, GSTIN; document title (Tax Invoice,
  Purchase Voucher, Credit Note, Debit Note); number and date; party name,
  address, GSTIN, state; place of supply; item lines with HSN, qty, rate,
  taxable and GST split; totals; amount in words (Indian numbering); narration;
  signature line. Returns show `Against Sales #n` or `Purchase #n`.
- Print / PDF uses the webview print dialog with A4 print styles.
- Ledger master form has an optional **Address** field.

## Lock Books

- Gateway key `L` opens **Lock Books**. Save a date to lock books up to that
  date; save an empty date to clear the lock.
- Vouchers dated on or before the lock date cannot be created, edited or
  deleted. The message is: `Books are locked up to <date>. Change the lock date
  first.`
- Lock date must be a valid calendar date on or after the books beginning date.
- Set and clear actions are written to the audit log.

## CSV export

- Press `X` or click **Export CSV** on Day Book, Ledger, Trial Balance,
  Profit & Loss, Balance Sheet, Stock Summary, GST Summary, GST Sales,
  Purchase, Credit Note and Debit Note Registers, HSN Summary, Receivables and
  Payables.
- Files are written to the app data `exports/` folder as
  `<stem>-YYYYMMDD-HHMMSS.csv`.
- Amounts are rupees with two decimals. Fields with commas, quotes, CR or LF
  are quoted per RFC 4180.

## Data safety

- New columns via `ALTER TABLE`: `ledgers.address`, `companies.lock_date`.
- New table `bill_allocations` is created on open for old databases.
- Old databases open and migrate in place; no data is lost.
- Restoring a 1.0.0 backup runs the schema migration, so the restored data gets
  the new table and columns.

## Known limits

- Linux AppImage is the only built and tested package. Windows steps are
  documented but not tested.
- Out of scope for 1.1.0: payroll, bank reconciliation, GST portal filing,
  e-invoice / e-way bill, multi-currency, cost centres, batches,
  manufacturing, discounts and freight lines, TDL scripting, multi-user server,
  Tally XML or Excel import.
- No bill due dates or credit periods; ageing uses days from the bill date.
- No import (Tally XML, Excel or CSV).
- CSV export has no save dialog; it always writes to the app data `exports/`
  folder.
- Print / PDF goes through the webview print dialog; no saved PDF template.
- Lock date applies to vouchers only, not masters or company details.
- Negative stock is allowed and valued at the last purchase rate. Negative
  stock is not flagged in the UI.
- HSN Summary has no separate credit/debit note view; returns are netted in
  the sales and purchase totals.
