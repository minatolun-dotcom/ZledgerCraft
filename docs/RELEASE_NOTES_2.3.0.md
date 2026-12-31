# ZledgerCraft 2.3.0 Release Notes

Date: 29 December 2026

Phase 12: overdue interest on party ledgers.

## What is new

- **Interest % p.a. on ledgers:** the ledger form in Masters has a new box
  `Interest % p.a.` (0 to 100, up to 2 decimals; empty or 0 means no interest).
  The value is saved as whole basis points (1 = 0.01% a year) and checked on
  save. Old databases get 0 for every ledger.
- **Receivables (`R`) and Payables (`Y`)**: each open bill now shows `Rate %`
  and `Interest`. Interest is simple interest on the open bill amount from
  the due date to the report date with a 365-day year, rounded to the nearest
  paise:
  `outstanding × rate% × overdue days / 365`.
  A bill not yet due has 0 interest. A rate of 0 gives 0 interest.
- **Totals:** the report total row shows total interest. The Summary view and
  print add an **Interest** column per party and a total interest line.
- **CSV export:** Receivables and Payables CSV files add `Interest Rate %` and
  `Interest` columns at the end.
- Part payments and returns already lower the outstanding amount, so they
  lower the interest in the same way.

## Checks

- `cargo test`: 54 passed (new overdue interest test, migration check).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.3.0_amd64.AppImage`.

## Not in 2.3.0

Interest invoices or vouchers, compounding, penal rates, grace days, interest
on opening balances or advances, interest rate in the ledger CSV import.
