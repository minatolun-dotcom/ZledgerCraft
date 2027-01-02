# Phase 36 (2.27.0): OFX/QIF Statement Import and Cheque Printing — Task Plan

Date: 2 January 2027

## Goal

1. The bank reconciliation import accepts OFX/QFX and QIF bank files.
2. A payment voucher paid by cheque can print a cheque sheet.

## Choices

- **File types.** `list_import_files` and `import_file_path` accept
  `.ofx`, `.qfx` and `.qif` next to `.csv` and `.xlsx`.
  `preview_bank_statement` calls `read_bank_statement_table`, which sends
  CSV/XLSX to the old reader and OFX/QIF to the new parsers. Both parsers
  produce rows in the same 5-column shape (date ISO, description,
  reference, withdrawal, deposit), so preview, matching and apply are
  shared. Row numbers start at 2 like a CSV data row, so
  `bank_statement_applied` works the same.
- **OFX/QFX.** Read `<STMTTRN>` blocks (works for OFX 1.x SGML and 2.x
  XML). `DTPOSTED` first 8 digits become YYYY-MM-DD. `TRNAMT` sign picks
  withdrawal (negative) or deposit (positive). `FITID` (or `CHECKNUM`) is
  the reference. `NAME` is the description; `MEMO` is added after " - "
  when different. A bad amount or date stays as raw text so the preview
  shows its normal row error. 2 MB limit.
- **QIF.** Only transaction sections: Bank, Cash, CCard, Oth A, Oth L.
  Other sections (Cat, Class, Memo, Account) are skipped. Records end at
  `^`; fields are D date, T amount (U when T is empty), P payee, M memo,
  N number. Dates are MM/DD/YYYY or MM/DD'YY; other forms show a date
  error. Bad amounts show the normal amount error.
- **Cheque printing.** `VoucherPrintView` shows a **Cheque Print** button
  for payment vouchers with instrument type `cheque`. The cheque sheet has
  the A/c Payee crossing, date (instrument date, else voucher date), payee
  (party name, else debit ledgers), amount in words, bank ledger name
  (credit entry in a Bank group, else credit ledgers), amount box, cheque
  number and signatory. Print / PDF prints only the cheque sheet.
  It is a plain-paper format; bank leaf offsets are not included.
- **Not changed:** no bank API connection.

## Tasks

- [x] Backend: extension lists, OFX and QIF parsers, dispatch in
  `preview_bank_statement`.
- [x] Screen text in Reports.tsx for the import panel.
- [x] Cheque sheet in VoucherPrintView.tsx and theme.css.
- [x] Rust test `bank_statement_ofx_and_qif_files_are_parsed`.
- [x] Version 2.27.0, docs, `scripts/independent_check.sh`.
- [ ] Checks and smoke test. Results go below.

## Smoke test (2.27.0 AppImage)

Checks: `cargo test` 83 passed, 0 failed, 1 ignored (new
`bank_statement_ofx_and_qif_files_are_parsed`); `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.27.0_amd64.AppImage`, 110,279,160 bytes, SHA-256
`51b9856f5eaafc9e518b2d8aa3cd6f86d6fdc971e36d45a02ae8192fcde9ad4f`.

Seen with the real AppImage (`/tmp/zc_smoke227/`):

- HTTP LAN (`s1.log`): `list_import_files` showed `stmt.ofx` and
  `stmt.qif` in the imports folder. `preview_bank_statement` returned 200
  with 0 errors for both:
  - OFX: date 2026-04-10, description "UPI from Customer", reference
    FIT001, deposit 50000; second row date 2026-04-14, withdrawal -200.
  - QIF: date 2026-04-10, description "Interest", reference CHQ9, deposit
    100000; the category section was skipped.
  - Applying the OFX file gave 400 "No statement rows match uncleared
    bank entries. Nothing was changed." because the smoke statement
    amounts did not match the demo entries. Apply is covered by the Rust
    test.
- UI (`tests/p4/shots`): Day Book, Payment Voucher #2 (cheque #000123
  dated 26-Apr-2026) shows the **Cheque Print** button. After the click
  the cheque sheet shows: A/c Payee Only, Date 26-Apr-2026, "Pay Sharma
  Suppliers or order", "Rupees Ten Thousand Only", SBI Bank,
  Rs.10,000.00 box, signatory, Cheque No. 000123. The buttons are Back to
  Voucher, Print / PDF and Back (Esc).

Not seen live: the browser print preview of the cheque sheet (Print / PDF
was not clicked) and an apply that marks entries cleared (Rust test).
