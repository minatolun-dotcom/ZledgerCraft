# Phase 34 (2.25.0): Saved PDF — Task Plan

Date: 1 January 2027

## Goal

Add a **Save PDF** button to invoices and reports, without the webview print
dialog.

## Choices

- **Writer.** A small built-in writer in `src-tauri/src/pdf.rs` uses the
  base-14 Helvetica fonts. No new crate, no font files and no network call.
  A4 landscape (842 x 595 points), margins 36, page breaks, repeated table
  headers and "Page X of Y". Rupee marks become `Rs.`; brackets and
  backslashes are escaped; other non-ASCII marks become `?`. Limits: 20
  columns, 40 text lines, 5000 rows, title 200 chars.
- **Command.** `save_pdf(file_stem, title, lines, tables, folder)` writes
  `<stem>-<time>.pdf` through `core::export_pdf` into the chosen folder or
  the app `exports/` folder, with an `export` audit row. It needs export
  permission and works from LAN clients too (the file is saved on the host).
  The folder picker comes from the 2.24.0 dialog helper.
- **Frontend.** `src/pdf.ts` reads the visible print area: for the invoice
  print view (`.invoice-print`) it takes the company, party, title, amount
  in words and narration lines plus every table. For report screens it takes
  the report headings and tables inside `main.content`, skipping `.no-print`
  controls. Reports with Export CSV get a **Save PDF** button; the invoice
  print view gets **Save PDF** next to Print / PDF with a saved-path message.
- **Not changed:** other screens (payslip, statements, health check) keep
  Print / PDF only. No styled invoice PDF.

## Tasks

- [x] `pdf.rs`, `core::export_pdf`, `commands::save_pdf`, `lib.rs`.
- [x] `lan_dispatch.rs` regenerated (17 app commands).
- [x] `api.ts`, `pdf.ts`, Reports CSV header, InvoiceView header.
- [x] Tests in `tests.rs`.
- [x] Version 2.25.0, docs, `scripts/independent_check.sh`.
- [ ] Checks and smoke test. Results go below.

## Smoke test (2.25.0 AppImage)

Checks: `cargo test` 81 passed, 0 failed, 1 ignored (new
`pdf_writer_makes_pages_tables_and_escapes_text`); `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.25.0_amd64.AppImage`, 110,266,872 bytes, SHA-256
`a961c194bc92a304e2f7d73813e7b555770f2e0510d9d47cb4303b9a6a0370d7`.

Seen with the real AppImage (screens in `/tmp/zc_smoke225/tests/p1` and
`p2/shots`, logs `s1.log` and `s2.log`):

- Trial Balance shows **Save PDF** next to Export CSV (X).
- A click on **Save PDF** opened a window titled "Choose export folder"
  after about 1 second. Escape closed it and the report stayed.
- A LAN call to `save_pdf` (signed in as `asha`, folder given) returned
  `/tmp/zc_smoke225/out/trial-balance-20270101-234241.pdf` and wrote a
  1679-byte file. `pdfinfo` read it as PDF 1.4, one page, 842 x 595 points.
  `pdftotext` showed the title, the lines, the table with `Rs.` amounts and
  "Page 1 of 1". The audit row is covered by the Rust test.

Not seen live: picking a folder in the dialog so the UI saves the file, and
the invoice print view **Save PDF** button (code only, no screenshot). The
first UI run did not see the dialog in 3 seconds; a second run did.
