# ZledgerCraft 2.18.0 Release Notes

Date: 31 December 2026

## What is new

- **Excel (`.xlsx`) import.** Ledger import, stock item import and bank
  statement import now read `.xlsx` files as well as `.csv` files. The app
  reads the **first sheet** of the workbook. The first row must be the header.
- **Same checks for CSV and Excel.** Each Excel row is checked with the same
  rules as a CSV row. Any error stops the whole import. An empty trailing cell
  counts as an empty text field.
- **Cell text support:** shared strings, inline text, plain text, numbers and
  XML escapes (`&amp;` and similar) are read. Formulas, styles, dates as
  Excel serial numbers and other sheets are not converted.
- **Clear error:** a file that is not a valid `.xlsx` file shows
  `Not a valid Excel (.xlsx) file.`
- Frontend texts in Masters import and Bank Reconciliation now say CSV or
  Excel.

## Checks

- `cargo test --offline`: passed (75 passed, 0 failed, 1 ignored; includes
  new test `xlsx_import_reads_first_sheet`).
- `npm run build`: passed.

## Not in 2.18.0

- No `.xls` (old Excel) files, no other sheets, no formulas or date serials.
- No Tally XML import.
- The Windows installer is not code-signed yet.
