# ZledgerCraft 1.2.0 Release Notes

Release date: 29 December 2026

## Highlights

- **Credit days and due dates**: party ledgers carry Credit Days (0 to 365).
  New Sales and Purchase bills store a Due Date = bill date + credit days.
- **Overdue ageing**: Receivables and Payables show Due Date and Overdue Days.
  Overdue rows are marked in red. The ageing bucket stays on bill age.
- **Bank ledger details**: bank name, account number, IFSC and branch on bank
  ledgers. They show on the ledger form.
- **Instrument details**: Payment, Receipt and Contra vouchers can store a
  type (Cash, Cheque, NEFT, RTGS, UPI, Card, Other), number and date.
- **Bank Reconciliation**: press `K` on Reports for a bank ledger and a date.
  Shows book balance, cleared balance, uncleared total and the entry list.
  Mark entries cleared or uncleared with key `T`.

## Credit days and due dates

- Credit Days is on the ledger form. It must be a whole number from 0 to 365.
  0 means the bill is due on the bill date.
- New Sales and Purchase bills store `due_date = bill date + credit days`.
- Changing a party's credit days later does not change saved bills.
- Editing a bill recomputes its due date from the new bill date and the party's
  current credit days.
- Old bills from 1.1.0 get a due date equal to their bill date on first open.
- Receivables and Payables show Due Date and Overdue Days. Overdue days start
  on the day after the due date. A bill due today is not overdue. The ageing
  bucket still uses days from the bill date.
- CSV export for Receivables and Payables adds `Due Date` and
  `Overdue Days` columns.

## Bank ledger details

- Bank ledgers have Bank Name, Account Number, IFSC and Branch. Fields show
  only when the selected group is under Bank Accounts.
- Checks: bank name at most 100 characters, account at most 40, branch at most
  100, IFSC (when given) 11 characters like `SBIN0001234`, stored uppercase.

## Instrument details

- Payment, Receipt and Contra vouchers show an Instrument block: Type, Number,
  Date. The block is hidden for other voucher types.
- Cash and None store no number or date. Cheque, NEFT, RTGS, UPI, Card and
  Other need a number (max 60 characters) and a valid date.
- Day Book detail shows the instrument line, for example
  `Instrument: Cheque #123456 dated 2026-01-05`.

## Bank Reconciliation

- Reports menu key `K` opens **Bank Reconciliation**.
- Pick a bank ledger and an As on date. The screen shows:
  - Opening balance, Book Balance, Cleared Balance, Uncleared Total, Entries.
  - All bank ledger entries up to that date: date, voucher, particulars,
    debit, credit and status.
- Book Balance equals the ledger report closing balance for the same dates.
- Cleared Balance counts an entry only when it is marked cleared and its
  cleared date is on or before the As on date. Uncleared Total = Book Balance
  minus Cleared Balance.
- `T` or the button toggles an entry. Marking cleared asks for a cleared date
  (prefilled with the As on date). Clearing an entry removes the cleared date.
- Toggle actions are written to the audit log as `reconcile` or `unreconcile`.
- `X` exports the entry list as CSV to the app data `exports/` folder.

## Data safety

- New columns via `ALTER TABLE`:
  - `ledgers.credit_days`, `ledgers.bank_name`, `ledgers.bank_account`,
    `ledgers.bank_ifsc`, `ledgers.bank_branch`
  - `vouchers.due_date`, `vouchers.instrument_type`, `vouchers.instrument_no`,
    `vouchers.instrument_date`
  - `voucher_entries.reconciled`, `voucher_entries.cleared_date`
- Old databases open and migrate in place; old bills get due date = bill date.
  No data is lost.

## Known limits

- Linux AppImage is the only built and tested package. Windows steps are
  documented but not tested.
- Out of scope for 1.2.0: bank statement file import, cheque printing, interest
  calculation, auto bank feeds, party statement print, receivables print,
  voucher numbering and prefixes, CSV import, line discounts, freight, batches,
  cost centres, payroll, GST portal filing, e-invoice / e-way bill, Tally XML
  import, multi-user login.
- No bill due dates on returns (Credit/Debit Notes); they carry no due date.
- Instruments are free text plus a fixed type list. No cheque print format.
- Bank reconciliation is a manual mark per ledger entry. There is no statement
  matching.
- CSV export has no save dialog; it writes to the app data `exports/` folder.
