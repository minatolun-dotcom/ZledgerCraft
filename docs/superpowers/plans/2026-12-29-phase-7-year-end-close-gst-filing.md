# Phase 7 (1.6.0): Year-End Close and GST Filing Preparation — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done.

## Goal

Close a financial year safely and prepare GST working files. Old books stay
readable. The new year starts on the next day with old year locked. No portal
login or filing.

## Small choices (to keep 1.6.0 small)

- **Year close:** `close_financial_year(company_id)` checks the current
  financial year end (`fy_end` from `books_from`). It rejects if the year is
  already closed, if any voucher is dated after `fy_end`, or if the company
  has no ledgers/items (not required; closing an empty year is allowed).
  Before any change it writes a safety backup `ZledgerCraft-pre-close-*.db`.
  Then it records a `year_closes` row with snapshot closing balances of every
  ledger and stock item, sets `companies.books_from = fy_end + 1 day`,
  `lock_date = fy_end`, and `year_closed_until = fy_end`. It adds an audit row
  `close` / `financial_year`.
- Old year data is kept. Reports already derive carry-forward balances from
  the old vouchers; the close snapshot records the closing balances explicitly.
  `set_lock_date` cannot move the lock date before `year_closed_until` or clear
  it while a year is closed.
- **Year closed banner:** Gateway shows "Year closed up to <date>". It also
  shows the new books-from date.
- **Fiscal year selector:** `list_financial_years` returns closed years from
  `year_closes` plus the current year. Reports menu has a selector. Range
  reports default to the selected year; as-on reports default to its end date.
- **GSTR-1 working file:** JSON and CSV. B2B invoices (party GSTIN present),
  B2C supplies grouped by place of supply and GST rate, credit/debit notes
  linked to the original invoice, HSN summary (net of returns), totals matching
  GST Summary outward figures.
- **GSTR-3B summary:** outward taxable and tax (net of returns), inward tax
  (net of debit notes), net tax per head and net payable, with CSV export.
- **e-Invoice / e-Way bill JSON:** chosen sales invoice, validation errors for
  missing company GSTIN/state, party GSTIN/state, item HSN, item quantity/unit,
  and zero invoice value. No IRN, no portal.
- **Exception report:** negative stock, missing party GSTIN (party ledger has
  state but no GSTIN on a sales/purchase invoice), missing HSN on stock lines,
  GST tax ledger mismatch against GST Summary for the period.
- **Not in 1.6.0:** filing, portal login, IRN generation, GSTN APIs, editing
  company GSTIN/state (company creation only).

---

## Task 1: Schema and migration

- [x] `companies` add `year_closed_until TEXT NOT NULL DEFAULT ''`.
- [x] New tables `year_closes`, `year_close_ledger_balances`,
  `year_close_stock_balances`.
- [x] `MIGRATIONS` adds `year_closed_until`; schema `CREATE TABLE IF NOT EXISTS`
  creates the close tables for old databases.
- [x] `Company` model and all company queries include `year_closed_until`.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

## Task 2: Models and backend rules

- [x] Models: `FinancialYear`, `CloseYearResult`, `YearCloseRow`, GSTR-1
  report structs, `Gstr3bSummary`, `EInvoiceFile`, `ExceptionRow`,
  `ExceptionReport`.
- [x] `list_financial_years(company_id)` returns closed years + current year.
- [x] `close_financial_year(conn, backups_dir, company_id)`:
  - Validate date ranges, already closed, vouchers after year end.
  - Safety backup first.
  - Compute ledger closing balance as on `fy_end` (opening + all entries to
    date) and stock closing qty/value from stock summary as on `fy_end`.
  - Insert `year_closes` + balance snapshots; update company dates; audit.
- [x] `set_lock_date` respects `year_closed_until`.
- [x] Commands: `close_financial_year(app, company_id)`,
  `list_financial_years(company_id)`, `gstr1_working_file`,
  `export_gstr1_json`, `gstr3b_summary`, `einvoice_file`,
  `exception_report`, `export_json`.
- [x] `export_json` writes `.json` to exports folder with valid file stem.
- [x] Check: `cargo test`.

## Task 3: Reports

- [x] `gstr1_working_file(company_id, from, to)`:
  - Sales invoices: B2B (party GSTIN present) with items; B2C aggregate by
    place of supply and item GST rate.
  - Credit/debit notes with original invoice link.
  - HSN rows net of returns from `hsn_summary`.
  - Totals from `gst_summary` outward figures.
- [x] `gstr1_json` builds portal-style working JSON (amounts in rupees).
- [x] `gstr3b_summary(company_id, from, to)` from `gst_summary`: outward net,
  inward net, net per head, net payable (positive per head sum).
- [x] `einvoice_file(company_id, voucher_id, kind)`:
  - Kind `einvoice` or `ewaybill`; voucher must be a sales invoice.
  - Validation errors list; JSON preview when no errors.
- [x] `exception_report(company_id, as_on)`:
  - Negative stock from stock summary.
  - Missing party GSTIN where party state is set and GSTIN is empty on
    sales/purchase invoices.
  - Missing HSN on sales/purchase stock lines.
  - Tax ledger mismatch: ledger net entries for `cgst`/`sgst`/`igst` from
    books-from to as-on versus GST Summary net tax per head.
- [x] Check: `cargo test`.

## Task 4: Frontend

- [x] `api.ts`: new types and methods; `Company.year_closed_until`.
- [x] `Gateway.tsx`:
  - Year closed banner with date and new books-from.
  - Menu item `Y` Close Financial Year with confirmation modal; calls command,
    shows backup path, updates company state.
  - Lock modal note: closed year cannot unlock.
- [x] `App.tsx`: pass `onCompanyUpdated` to Gateway.
- [x] `Reports.tsx`:
  - Fiscal year selector (current and closed years) shown in Reports menu;
    report views use selected year from/to or as-on defaults.
  - New menu items: `F` GSTR-1 Working File, `U` GSTR-3B Summary, `W`
    e-Invoice / e-Way Bill, `V` Exceptions.
  - GSTR-1 view: sections for B2B, B2C, notes, HSN; Export JSON and CSV.
  - GSTR-3B view: summary table and CSV export.
  - e-Invoice / e-Way view: sales invoice picker, kind toggle, error list or
    JSON preview, Export JSON.
  - Exception view: as-on date, rows, CSV export.
- [x] Check: `npm run build`.

## Task 5: Tests

- [x] `close_financial_year_carries_balances_and_locks_old_year`: create
  company, ledgers, stock, sales; close; check new books_from/lock_date/year
  closed, backup file exists, audit row, old voucher create/edit/delete
  rejected, new year voucher accepted, trial balance and balance sheet carry
  correct balances; double close rejected; vouchers after year end rejected.
- [x] `gstr1_and_gstr3b_match_gst_summary`: sales intra/inter-state, B2B and
  B2C, credit note; check B2B/B2C rows, note link, HSN, totals tie to
  GST Summary; GSTR-3B net payable matches net tax; JSON parses and uses
  rupees.
- [x] `einvoice_and_exception_reports`: missing GSTIN/HSN errors, valid sales
  invoice produces JSON; exception rows for negative stock, missing GSTIN,
  missing HSN.
- [x] `old_year_selector_lists_closed_and_current_years`: after close list has
  two years.
- [x] Check: `cargo test`.

## Task 6: Release

- [x] Version 1.6.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_1.6.0.md`, README, design doc, roadmap status,
  plan checkboxes.
- [x] Independent check script, AppImage build, sha256, UI smoke.
