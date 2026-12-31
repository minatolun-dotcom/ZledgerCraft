# ZledgerCraft 1.3.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Party Statement print**: press `S` in the Ledger report for a printable
  statement with opening balance, dated rows, running balance, closing balance,
  balance in words and party address.
- **Receivables / Payables summary print**: press `S` in Receivables or Payables
  for one line per party with total outstanding and overdue amount.
- **Voucher numbering**: optional prefix per company and voucher type, and an
  optional manual number on create with a duplicate check.
- **Voucher print**: press `P` in Day Book for Payment, Receipt and Contra
  vouchers. The print shows the instrument line, entries, total and amount in
  words.
- **CSV import** for ledgers and stock items from the app data `imports/`
  folder, with a preview table and row errors. Import is all-or-nothing.
- **Report gaps closed**: HSN Summary gets separate Credit Note and Debit Note
  views. Stock Summary marks negative stock in red.

## Voucher numbering and prefixes

- Masters > **Voucher Numbering** (`V`) lists the eight voucher types. Set a
  prefix per type and click Save. A prefix is trimmed, at most 10 characters,
  and may use letters, digits, `-`, `_` and `/`. Empty clears the prefix.
- The prefix shows before the number, for example `SI/12`, on the voucher entry
  form, Day Book list and detail, invoice print and voucher print.
- The stored number is always a whole number. Auto numbers stay the default
  (highest saved number for that company and type + 1).
- On create you may type a manual number (whole number 1 to 1,000,000,000) or
  leave the field empty for auto. A number already used for the same company
  and voucher type is rejected:
  `Voucher number <n> already exists for <Title>. Enter another number.`
- Editing a voucher never changes its number.
- Every prefix change is written to the audit log.

## Party Statement

- Reports > Ledger: press `S` or click **Statement (S)**.
- Shows company and party details (address, GSTIN, state, group), the period,
  Opening Balance, rows with Date, Particulars, Voucher, Debit, Credit and
  running Balance, Closing Balance, and the closing balance in words with Dr/Cr.
- Opening balance = ledger opening + entries before From. Rows = entries from
  From to To. Opening + rows + closing equal the Ledger report for the same
  dates.
- Print / PDF uses the invoice print style; `Esc` returns to the Ledger report.

## Receivables and Payables summary

- Reports > Receivables or Payables: press `S` or click **Summary (S)**.
- Shows one line per party: Bills, Total Outstanding, Overdue Amount, plus
  totals and total outstanding in words. Overdue Amount counts only bills past
  their due date.
- `S` or `Esc` returns to the bill list. Print / PDF prints the summary.

## Voucher print for Payment, Receipt and Contra

- Day Book detail: press `P` for a Payment, Receipt or Contra voucher.
- The view shows company details, voucher title, number with prefix, date, the
  instrument line when saved (for example `Cheque #123456 dated 29-Dec-2026`;
  Cash shows `Cash`), all debit/credit lines with totals, amount in words,
  narration and a signature line.
- Invoice prints for Sales, Purchase, Credit Note and Debit Note are unchanged.

## CSV import for ledgers and stock items

- Files are read from the app data `imports/` folder. A file name must be
  `<stem>.csv` where the stem uses only ASCII letters, digits, `-` and `_` (max
  80 characters). The file must be UTF-8, at most 2 MB.
- In Masters > Ledgers or Stock Items press `I` or click **Import CSV**. Pick a
  file to see a preview table: row number, each column, and row errors. Summary
  chips show Rows, Valid and Errors.
- **Import All** is enabled only when every row is valid. All rows are inserted
  inside one transaction. If any row has an error nothing is imported and the
  message reads `Import has <n> row error(s). Nothing was imported.`
- Each imported master gets one audit row (`create`, `ledger` or `stock_item`).
- Ledger columns:
  `Name, Group, Opening Balance, GSTIN, State, GST Tax Type, Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch`
  - `Group` is matched by name inside the company.
  - `Opening Balance` is signed rupees text with up to 2 decimals; positive =
    Dr, negative = Cr; empty = 0.
  - `Credit Days` empty = 0. GSTIN, State, GST Tax Type, Address and bank fields
    follow the same rules and messages as normal ledger entry.
  - Existing ledger name or the same name twice in the file is a row error.
- Stock item columns:
  `Name, Stock Group, Unit, Opening Qty, Opening Rate, HSN, GST Rate`
  - `Stock Group` and `Unit` are matched by name inside the company.
  - `Opening Qty` must be zero or more; `Opening Rate` is rupees; `GST Rate`
    must be 0 to 100 (empty = 0).
- Quoted fields may hold commas and quotes (`""` escapes a quote). The header
  row must match the expected columns (case-insensitive). A wrong header, a file
  with no data rows and bad file names return clear errors before any preview.

## Report gaps from 1.1.0

- HSN Summary now has four views and keys: `S` Sales, `P` Purchases, `C` Credit
  Notes, `D` Debit Notes. Sales and Purchases stay net of returns. Credit Notes
  and Debit Notes show positive figures from return vouchers only.
- Stock Summary marks rows with negative closing stock in red, shows a
  `Negative` label next to the closing quantity, shows the count of negative
  items, and adds a `Negative` CSV column (`Yes` or empty). Totals are
  unchanged.

## Data safety

- New table `voucher_prefixes (company_id, voucher_type, prefix)` is created on
  open for old databases. No columns are removed or rewritten. Old data stays
  intact.
- Auto numbering stays highest saved number + 1, so old databases continue from
  the next number.

## Known limits

- Linux AppImage is the only built and tested package. Windows steps are
  documented but not tested.
- Out of scope for 1.3.0: Tally XML import, Excel (`.xlsx`) import, a custom
  print format editor, bank statement file import, cheque printing, interest
  calculation, line discounts, freight, batches, cost centres, payroll, GST
  portal filing, e-invoice / e-way bill, multi-user login.
- CSV import creates new masters only. It does not update existing masters.
- Party statements show the voucher number without the prefix.
- Print views use the webview print dialog. There is no saved PDF template.
