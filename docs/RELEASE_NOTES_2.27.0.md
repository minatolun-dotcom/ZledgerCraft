# ZledgerCraft 2.27.0 Release Notes

Date: 2 January 2027

## What is new

- **OFX/QFX and QIF bank statements.** Bank reconciliation **Import
  Statement** now reads `.ofx`, `.qfx` and `.qif` files from the imports
  folder, as well as `.csv` and `.xlsx`. The preview, automatic match,
  manual match and apply steps are the same.
- **Cheque printing.** A payment voucher with instrument type **Cheque**
  gets a **Cheque Print** button on its print screen. It shows a simple
  cheque sheet: A/c Payee crossing, date, payee, amount in words, bank
  name, amount box, cheque number and signatory. **Print / PDF** prints
  only the cheque sheet.

## Limits

- The cheque sheet is for plain paper. Bank-specific leaf alignment is
  not included.
- QIF dates must be MM/DD/YYYY or MM/DD'YY.
- No online bank connection.

## Checks

- `cargo test`: 83 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.27.0_amd64.AppImage`, 110,279,160 bytes,
  SHA-256 `51b9856f5eaafc9e518b2d8aa3cd6f86d6fdc971e36d45a02ae8192fcde9ad4f`.
- Real AppImage smoke: the imports folder listed an OFX and a QIF file;
  `preview_bank_statement` read both with 0 errors. A cheque payment
  voucher showed the Cheque Print button and the cheque sheet (date,
  payee, words, bank, amount box, cheque no., signatory).
- Not seen live: the browser print preview of the cheque sheet, and an
  apply that clears entries. Both are covered by Rust tests.

## Not in 2.27.0

- The Windows installer is still not code-signed.
