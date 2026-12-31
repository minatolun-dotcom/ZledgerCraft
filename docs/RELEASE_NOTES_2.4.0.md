# ZledgerCraft 2.4.0 Release Notes

Date: 29 December 2026

Phase 13: overdue interest grace days and interest in ledger CSV import.

## What is new

- **Grace Days on ledgers:** the ledger form in Masters has a new box
  `Grace Days` after `Interest % p.a.` (0 to 365, whole days; empty or 0 means
  interest starts on the due date). It is saved with the ledger and checked
  on save. Old databases get 0 for every ledger.
- **Interest rule with grace days:** interest now runs on
  `max(0, overdue days - grace days)` instead of the full overdue days.
  A bill inside its grace days shows 0 interest. The Overdue Days column in
  Receivables and Payables still shows the full days past the due date.
  Grace days 0 gives the same results as 2.3.0.
- **Ledger CSV import:** the header now has two more columns at the end:
  `Interest Rate %, Grace Days`. Rate is 0 to 100 with up to 2 decimals
  (empty = 0); grace days is a whole number 0 to 365 (empty = 0). Bad values
  show a row error and nothing is imported. The old 12-column header is still
  accepted; those files import with rate 0 and grace days 0.
- **Reports note:** the Receivables and Payables note says that interest is
  after grace days.

## Checks

- `cargo test`: 56 passed (new grace days test, new CSV interest columns test,
  migration check).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.4.0_amd64.AppImage`.

## Not in 2.4.0

Interest invoices or vouchers, compounding, penal rates, interest on opening
balances or advances, grace days in the ledger form for banks or non-party
ledgers (the box is shown on every ledger but only party ledgers use it).
