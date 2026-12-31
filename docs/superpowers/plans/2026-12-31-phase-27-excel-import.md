# Phase 27 (2.18.0): Excel (.xlsx) Import — Task Plan

Date: 31 December 2026

## Goal

Close the known limit "CSV only import": ledger, stock item and bank
statement import also accept `.xlsx` files.

## Small choices

- **Own reader.** `src-tauri/src/xlsx.rs` reads the zip container with a
  small stored/deflated reader and reads XML with `quick-xml`. Dependencies
  `flate2 = "1"` and `quick-xml = "0.42"` were already in the offline
  registry cache.
- **First sheet only.** Read `xl/workbook.xml` for the first sheet and its
  relation target. Read `xl/sharedStrings.xml` when present.
- **Cells.** Shared strings (`t="s"`), inline text (`t="inlineStr"`), plain
  text (`t="str"`), numbers and XML escapes are read. Cell reference letters
  give the column, so empty cells keep their place. Short rows are padded to
  the widest row.
- **Same rules.** `read_csv_table` uses `read_first_sheet` for `.xlsx` and
  the CSV parser for `.csv`. Header and row checks stay the same. CSV row
  width errors stay the same (padding is only for `.xlsx`).
- **Files.** `list_import_files` and `import_file_path` accept `.csv` and
  `.xlsx` (case-insensitive).
- **Errors.** `Not a valid Excel (.xlsx) file.` and
  `Excel file has no sheet.`

## Tasks

- [x] `xlsx.rs`: zip entries, sheet lookup, shared strings, cell reader.
- [x] `Cargo.toml`, `lib.rs`: deps and module.
- [x] `core.rs`: accept `.xlsx` in file list, path and table reader.
- [x] Test `xlsx_import_reads_first_sheet` (ledgers via shared strings,
  stock items via inline strings, bad file error).
- [x] `Masters.tsx`, `Reports.tsx`: text says CSV or Excel.
- [x] Version 2.18.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.18.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated.
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Smoke test (2.19.0 AppImage, 31 December 2026)

- Import Ledgers listed `ledgers_excel.xlsx` beside `statement_apr.csv` and
  showed `Use a .csv or .xlsx file (first sheet).`
- Picking `ledgers_excel.xlsx` showed the preview: Rows 1, Valid 1, New 1,
  Errors 0, row 2 `Excel Trader`, `Sundry Debtors`, 100.5, `Maharashtra`,
  `Goods & Services`, 30.
- **Import All** was clicked later in the same window: the modal closed, the
  Ledgers list showed `Excel Trader | Sundry Debtors | Maharashtra |
  ₹100.50 Dr`, and the database had ledger 13 with opening balance 10050
  paise, state Maharashtra, credit days 30 and audit `import` /
  `1 rows from ledgers_excel.xlsx`.

## Not in this phase

- `.xls` files, other sheets, formulas, styles, date serial numbers.
- Tally XML import.
