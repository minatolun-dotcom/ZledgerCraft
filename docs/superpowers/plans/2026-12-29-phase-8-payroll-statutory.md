# Phase 8 (1.7.0): Payroll and Statutory — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done.

## Goal

Run simple Indian payroll and keep statutory working files. Employees and pay
heads feed a monthly payroll journal that posts balanced vouchers. Payslips
and payroll reports tie to the same figures. PF, ESI and TDS working files
export to CSV. No full income tax slab engine, no portal login.

## Small choices (to keep 1.7.0 small)

- **Employee master:** code, name, department, designation, date of joining,
  basic pay (monthly paise), PAN, UAN, ESI number, bank details, active flag.
  Code is unique per company.
- **Pay heads:** name, kind `earning` or `deduction`, statutory tag
  `none`/`pf`/`esi`/`tds`, calculation `fixed` or `percent`, fixed monthly
  amount or percent rate, percent base `basic` or `gross`.
  - Percent earning heads use basic pay.
  - Percent deduction heads use basic or gross pay as set on the head.
  - Fixed earning heads are prorated by paid days. Fixed deductions are full.
- **Attendance:** paid days and leave days per employee per month
  `YYYY-MM`. Paid plus leave cannot exceed the days in the month. Missing
  rows default to all days paid and zero leave.
- **Payroll month:** one payroll voucher per company per month, dated on the
  last day of the month. Paid days prorate basic pay. Basic earned is the
  base for percent heads. Payroll is refused if the date is before books
  from, inside the lock date, if already posted, if no earning pay head, or
  if deductions exceed earnings.
- **Posting:** debit each earning pay head ledger (expense) with the total
  earned, credit each deduction pay head ledger (liability) and credit
  `Salary Payable`. All entries balance. Auto-created ledgers:
  `Salary - <head>` under Indirect Expenses; `<head> Payable` under Current
  Liabilities; `Salary Payable` under Current Liabilities. The action writes
  an audit row.
- **Payslip:** employee and company details, month, paid/leave days,
  earnings and deductions lines, gross, deductions, net, amount in words
  (frontend), and year-to-date totals from books-from month to this month.
- **Reports:**
  - Salary Register: rows per month and employee with attendance, gross,
    deductions and net, plus totals.
  - Pay Head Break-up: per pay head total for a month.
  - Employee Ledger: one employee, month by month, with totals.
  - Statutory working files: PF, ESI or TDS per month, employee-wise rows
    with PAN/UAN/ESI number, paid days, amount, and month totals. CSV export
    from the UI.
- **UI:** Gateway menu key `P` opens a Payroll screen with Employees, Pay
  Heads, Attendance & Run, and Reports (register, break-up, employee ledger,
  statutory, payslip). Default pay head button adds Basic 100% of basic,
  HRA 40% of basic, PF 12% of basic, ESI 0.75% of gross, TDS 10% of gross.
- **Not in 1.7.0:** income tax slab engine, gratuity, bonus act rules,
  payroll portal login, employer PF/ESI contributions, arrears, loans.

---

## Task 1: Schema and migration

- [x] Add `payroll` to the `vouchers.voucher_type` CHECK and the voucher
  type rebuild migration. Old databases rebuild without data loss.
- [x] New tables `pay_heads`, `employees`, `attendance`, `payroll_runs`,
  `payroll_lines`, `payroll_line_items` and indexes.
- [x] `VOUCHER_TYPES`, `voucher_type_title`, backup table list include
  payroll voucher/tables.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

## Task 2: Models and backend payroll rules

- [x] Models: `PayHead`, `PayHeadInput`, `Employee`, `EmployeeInput`,
  `AttendanceRow`, `AttendanceSaveRow`, `PayrollMonthView`,
  `PayrollLineView`, `PayrollRunResult`, `Payslip`, `PayslipItem`,
  `SalaryRegisterRow`, `SalaryRegister`, `PayHeadBreakupRow`,
  `PayHeadBreakup`, `EmployeeLedgerRow`, `EmployeeLedger`, `StatutoryRow`,
  `StatutoryMonthTotal`, `StatutoryReport`.
- [x] `payroll.rs`:
  - Pay head list/create/update/delete with validation; delete blocked when
    used by payroll lines.
  - Employee list/create/update/delete with code uniqueness and validation;
    delete blocked when used by payroll or attendance? Attendance can cascade.
  - Attendance get/save for month.
  - `run_payroll(conn, company_id, month)` with month validation, lock and
    books-from checks, duplicate check, computation, ledger creation, voucher
    and line rows, audit row.
  - `payroll_month_view(company_id, month)`.
  - `payslip(conn, company_id, employee_id, month)` with YTD totals.
  - Reports: `salary_register`, `pay_head_breakup`, `employee_ledger`,
    `statutory_report`.
- [x] Commands in `commands.rs` and registered in `lib.rs`.
- [x] Check: `cargo test`.

## Task 3: Backend tests

- [x] `payroll_posts_balanced_voucher_and_reports_tie`: company, pay heads
  (Basic 100%, HRA 40%, PF 12% basic, ESI 0.75% gross, TDS 10% gross),
  employees, attendance with partial paid days; run payroll; check voucher
  entries balance, gross/deductions/net, audit row, duplicate month refused,
  lock date refused, salary register, pay head break-up, employee ledger and
  payslip YTD tie.
- [x] `statutory_report_groups_pf_esi_tds_per_month`: two months run; PF,
  ESI and TDS rows carry employee PAN/UAN/ESI numbers and month totals.
- [x] `old_books_without_payroll_are_unchanged`: existing ledger/voucher
  flow and reports still work with no payroll rows; payroll tables empty.
- [x] Check: `cargo test`.

## Task 4: Frontend

- [x] `api.ts`: payroll types and methods; `payroll` voucher title.
- [x] `Payroll.tsx`: menu; Employees tab (list, add, edit, delete); Pay Heads
  tab (list, add, default heads, delete); Attendance & Run tab (month, rows,
  save attendance, run payroll, posted summary with payslip buttons);
  Reports tab (salary register, pay head break-up, employee ledger,
  statutory PF/ESI/TDS with CSV, payslip view/print).
- [x] `PayslipView.tsx`: print-friendly payslip with amount in words and YTD.
- [x] `App.tsx`: view `payroll`, render `Payroll`.
- [x] `Gateway.tsx`: item `P` Payroll.
- [x] `DayBook.tsx`/`api.ts`: show payroll voucher title.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 5: Release

- [x] UI smoke test notes (viewed / not viewed).
- [x] Version 1.7.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_1.7.0.md`, README, design doc, roadmap status,
  plan checkboxes.
- [x] `scripts/independent_check.sh` updated to 1.7.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
