# Phase 37 (2.28.0): GST on Charges, Payroll Extras and Backup Merge — Task Plan

Date: 2 January 2027

## Goal

1. Other charges on invoices and returns can carry GST.
2. Payroll supports employer PF and ESI contributions.
3. A backup can be merged into the live books without replacing them.

## Choices

- **GST on charges.** `ChargeInput.gst_rate` (0..100, default 0).
  `validate_charges` splits each charge with the same intra-state /
  inter-state rule as item GST and returns a `BuiltCharge`. Charge tax
  joins the voucher CGST/SGST/IGST totals and ledger postings; the charge
  ledger gets the charge amount alone. `voucher_charges` gets four
  columns (rate, CGST, SGST, IGST) with defaults for old rows. The
  voucher form has a GST % column and shows charge GST; the invoice view
  shows the rate. Returns use the original invoice's inter-state flag.
- **Payroll extras.** `pay_heads.employer_paid` flag. An employer head
  must be a deduction head tagged PF or ESI. Payroll posts expense and
  payable entries and stores item kind `employer`; net pay and employee
  deductions are not changed. Payslip has an `employer` list shown as a
  separate table. PF/ESI statutory files keep the employee share only.
  Default pay heads add Employer PF (12% basic) and Employer ESI (3.25%
  gross).
- **Backup merge.** New module `merge.rs`. The backup is attached
  read-only as `bk`, checked with the normal database check, and each
  backup company whose name is not in the live books is copied table by
  table with new ids and moved references. Same-name companies are
  skipped. A `ZledgerCraft-pre-merge` safety backup is written first.
  Audit log rows are copied without `entity_id`. Command `merge_backup`
  needs `PERM_RESTORE`; screen has a Merge button on Backup & Data.
- **Not changed:** no merge into a same-name company; no live bank feed.

## Tasks

- [x] DB columns and migrations; models; charge splitting in core.
- [x] Employer pay heads in payroll run, payslip, statutory filter.
- [x] Merge module, command, lib.rs, dispatch, Gateway button.
- [x] Frontend: api.ts, Vouchers.tsx, InvoiceView.tsx, Payroll.tsx,
  PayslipView.tsx, Gateway.tsx.
- [x] Three Rust tests.
- [x] Version 2.28.0, docs, `scripts/independent_check.sh`.
- [x] Checks and smoke test. Results go below.

## Smoke test (2.28.0 AppImage)

AppImage: `ZledgerCraft_2.28.0_amd64.AppImage`, 110303736 bytes,
SHA-256 `6814512df09db82f143111591e955d3cecc71b92ec1d95a4267fab10e047e877`.

- `cargo test`: 86 passed, 0 failed, 1 ignored. `npm run build`: passed.
- Smoke `/tmp/zc_smoke228/` with the real AppImage and LAN API:
  - Merge: `branch.db` (copy of the demo books renamed "Branch Books")
    merged: `{"merged":["Branch Books"],"safety":".../ZledgerCraft-pre-merge-20270102-095807.db","skipped":[]}`.
    Company list shows both companies. Trial balance for the merged
    company as on 30-Apr-2026 has copied balances (Capital 31050000,
    CGST 119250, SGST 119250, IGST debit 333000).
  - GST on charge: sales invoice with item 10000 @18% and charge 5000
    @18% via `/api/create_voucher`: total 17700, CGST 1350, SGST 1350,
    charge row `gst_rate` 18, `cgst_amount` 450, `sgst_amount` 450.
  - Payroll: Basic, Employer PF (12% basic, `employer_paid` true) and
    Employer ESI (3.25% gross, `employer_paid` true) created; one
    employee at 1000000; `run_payroll` 2026-04 gave net 1000000 and
    payslip employer list `[('Employer PF', 120000), ('Employer ESI', 32500)]`,
    not part of net pay.
  - UI screenshot: Backup & Data modal shows Merge beside `branch.db`
    and the safety backup (`tests/p5/shots/G1-backup-modal.png`).
- Not checked in the UI: the charge GST column, the employer pay head
  checkbox and payslip employer table were not viewed in a screenshot.
