# ZledgerCraft 2.25.0 Release Notes

Date: 1 January 2027

## What is new

- **Save PDF on reports.** Report screens with Export CSV (Trial Balance,
  Day Book, Profit & Loss, Balance Sheet, registers and others) now have a
  **Save PDF** button. It asks for a folder and saves a plain PDF with the
  report title, notes and tables.
- **Save PDF on invoices.** The invoice print view (Tax Invoice, Purchase
  Voucher, Credit Note, Debit Note) has **Save PDF** next to Print / PDF.
  It saves the company and party details, item table, totals, amount in
  words and narration.
- The PDF is built inside the app with no extra library. It uses A4
  landscape pages, repeated table headers and page numbers. Rupee marks show
  as `Rs.`.

## Checks

- `cargo test`: 81 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.25.0_amd64.AppImage`, 110,266,872 bytes,
  SHA-256 `a961c194bc92a304e2f7d73813e7b555770f2e0510d9d47cb4303b9a6a0370d7`.
- Real AppImage smoke: Trial Balance shows Save PDF; the click opened the
  "Choose export folder" window; Escape closed it. A `save_pdf` LAN call
  wrote a 1679-byte PDF that `pdfinfo` and `pdftotext` read as one A4
  landscape page with `Rs.` amounts and "Page 1 of 1".
- Not seen live: picking a folder in the dialog so the UI saves the file,
  and the invoice print view Save PDF button.

## Not in 2.25.0

- No styled invoice PDF template. Payslip, statements and health check keep
  Print / PDF only.
- The Windows installer is still not code-signed (SignPath was not
  approved).
