# ZledgerCraft 1.6.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Close Financial Year** from Gateway (`Y`): validates the year, saves a
  safety backup, records closing ledger and stock balances, sets the next
  books-from date, and locks the old year. The action is logged in the audit
  trail.
- **Year closed banner** on Gateway shows the closed date and the new
  books-from date.
- **Fiscal Year selector** in Reports lists closed years and the current
  year. Reports open with the selected year's dates.
- **GSTR-1 working file** (`F`): B2B invoices, B2C supplies grouped by rate,
  credit/debit notes with original invoice number, and HSN summary. Export
  JSON and CSV.
- **GSTR-3B Summary** (`U`): outward and inward taxable/tax, net tax per head
  and net payable, with CSV export.
- **e-Invoice / e-Way Bill working file** (`W`): select a sales invoice, see
  clear validation errors for missing company/party details or HSN, or preview
  and export the JSON.
- **Exception Report** (`V`): negative stock, missing party GSTIN, missing HSN
  and tax ledger mismatches, with CSV export.

## Rules and limits

- Closing a year needs no vouchers dated after the year end.
- After close, the old year is read-only. The lock date cannot be cleared or
  moved back while a year is closed.
- Working files only. No filing, portal login, IRN generation or GSTN API
  calls.
- Company GSTIN and state are set at company creation only in this release.
- Not in 1.6.0: filing, portal login, IRN generation, GSTN APIs, editing
  company GSTIN/state after creation.

## Upgrade

Open the app normally. Existing databases gain the new column and close
tables in place. No data is lost.
