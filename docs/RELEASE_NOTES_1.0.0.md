# ZledgerCraft 1.0.0 Release Notes

Release date: 28 December 2026

## Highlights

- **Sales and purchase returns**: Credit Note (`sales_return`) and Debit Note
  (`purchase_return`), each linked to an original invoice line.
- **Backup and restore**: create a backup, verify the database, and restore a
  backup with a pre-restore safety copy.
- **Return-aware reporting**: GST Summary, HSN Summary, P&L, Trial Balance and
  Balance Sheet include returns. New GST Credit Note and Debit Note registers.
- **Data guards**: calendar date checks and amount/rate limits.
- **Release packaging**: Linux x86_64 AppImage (`ZledgerCraft_1.0.0_amd64.AppImage`).

## Returns

- Open with `Alt+F8` (Credit Note) or `Alt+F9` (Debit Note). Pick the original
  sales or purchase invoice. Party, ledger, rate, HSN, GST rate and inter-state
  flag come from the invoice.
- Quantity cannot exceed the invoice quantity minus earlier returns. The return
  date cannot be before the invoice date.
- Credit Note: Dr Sales + Dr tax, Cr Party; stock comes back at its original
  FIFO cost.
- Debit Note: Dr Party, Cr Purchase + Cr tax; stock leaves at its original cost.
- An invoice with returns cannot be edited or deleted. Editing or deleting a
  return frees its quantity again.
- Day Book shows `Against Sales #n` (or Purchase) for returns.

## Backup and Data

On the Gateway screen press `B` for **Backup & Data**:
- **Backup Now** writes a copy to the app data `backups/` folder.
- **Verify Database** runs SQLite integrity and foreign-key checks.
- **Restore** checks the backup, makes a safety copy named
  `ZledgerCraft-pre-restore-*.db`, then replaces the live database.

## Data safety

- SQLite `busy_timeout` of 5 seconds and foreign keys enabled on every open.
- Invalid calendar dates (for example 31 April) are rejected.
- Item rate or amount over 1000000000000 paise is rejected with a clear message.
- Old 0.1.0 databases migrate in place; existing vouchers, entries and stock
  items are kept.

## Known limits

- Linux AppImage is the only built and tested package. Windows steps are
  documented but not tested.
- Out of scope for 1.0.0: payroll, banking, GST portal filing, e-invoice /
  e-way bill, multi-currency, TDL scripting, multi-user server, Tally XML
  import/export.
- Negative stock is allowed and valued at the last purchase rate. Negative
  stock is not flagged in the UI.
- HSN Summary is shown for sales and purchases only; returns are netted in
  those totals.
