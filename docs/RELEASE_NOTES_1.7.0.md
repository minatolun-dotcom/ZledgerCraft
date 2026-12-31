# ZledgerCraft 1.7.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Payroll screen** from Gateway (`P`): Employees, Pay Heads, Attendance &
  Payroll Run, and Payroll Reports.
- **Employees**: code, name, department, designation, joining date, monthly
  basic pay, PAN, UAN, ESI number, bank details and active flag.
- **Pay Heads**: earning or deduction, PF/ESI/TDS tag, fixed monthly amount or
  percent rate (basic pay; gross pay for deductions). One click adds default
  Basic, HRA, PF, ESI and TDS heads.
- **Attendance & Payroll Run**: paid days and leave per month, then one balanced
  payroll voucher per month. Paid days prorate basic pay and fixed earnings.
  The voucher posts salary expense, deduction payables and Salary Payable
  automatically and writes an audit row.
- **Payslip**: print view with net pay in words and year-to-date totals.
- **Payroll reports**: Salary Register, Pay Head Break-up, Employee Ledger, and
  PF / ESI / TDS working files per month with CSV export.

## Rules and limits

- One payroll run per month. A posted month cannot be run again and attendance
  is locked for that month.
- Payroll date cannot be before books beginning or on or before the lock date.
- Payroll vouchers cannot be edited or deleted from Day Book.
- PF, ESI and TDS are simple working files from rates entered by the user. No
  income tax slabs, gratuity, bonus act rules, employer contributions, portal
  login or filing.
- Not in 1.7.0: income tax slab engine, gratuity valuation, bonus act rules,
  employer PF/ESI contributions, arrears, payroll portal filing.

## Upgrade

Open the app normally. Existing databases gain the payroll tables and the
`payroll` voucher type in place. Books without payroll look and total the same.
