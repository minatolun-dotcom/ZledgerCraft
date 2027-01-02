# ZledgerCraft 2.28.0 Release Notes

Date: 2 January 2027

## What is new

- **GST on other charges.** A charge line on a sales, purchase, credit
  note or debit note can have a GST rate. The GST posts to the
  CGST/SGST/IGST ledger and shows in the voucher totals and on the
  invoice print view.
- **Employer PF and ESI.** A pay head can be marked Paid By Employer.
  Payroll posts the cost and a payable; it does not reduce net pay. The
  payslip shows a separate employer contributions table, and Add Default
  Pay Heads adds Employer PF and Employer ESI.
- **Merge a backup.** Backup & Data has a **Merge** button for `.db`
  backups. It adds companies from that backup that are not in the books
  yet, with their masters, vouchers, charges and payroll. A company with
  the same name is skipped. A safety backup is saved first.

## Limits

- Merge does not combine two companies with the same name.
- Encrypted `.zcb` backups cannot be merged; restore them instead.
- GST rates are entered as a plain percent (0 to 100).

## Checks

- `cargo test`: 86 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- AppImage: `ZledgerCraft_2.28.0_amd64.AppImage`, 110303736 bytes,
  SHA-256 `6814512df09db82f143111591e955d3cecc71b92ec1d95a4267fab10e047e877`.
- Real AppImage smoke: merged "Branch Books" from `branch.db`, created a
  sales invoice with 18% GST on a 5000 charge (total 17700, CGST 1350),
  and ran payroll with Employer PF 120000 and Employer ESI 32500 shown
  on the payslip and not taken from net pay.

## Not in 2.28.0

- The Windows installer is still not code-signed.
