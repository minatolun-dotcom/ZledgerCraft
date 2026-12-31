# ZledgerCraft 2.14.0 Stress Test

Date: 31 December 2026

## Test data

A copy of an existing large test book was used. The real app data was not
touched.

| Item | Value |
| --- | --- |
| Database size | 7.0 MB |
| Vouchers | 25,008 |
| Voucher entries | 50,021 |
| Voucher items | 5,005 |
| Ledgers | 2,012 |
| Stock items | 603 |
| Companies | 1 |

SQLite checks on the copy: `integrity_check` = `ok`, `foreign_key_check` = no
rows.

## What was run

The final `ZledgerCraft_2.14.0_amd64.AppImage` was started with
`--appimage-extract-and-run` on a copy of the data above.

1. Launch and login.
2. Open reports from the Reports menu.
3. Open Receivables; use "Show 500 more"; use "Print / PDF" to load all bills.
4. Open Books Health Check and check its load time.
5. Open Gateway > Backup & Data.
6. Create an encrypted backup with a passphrase.
7. Try to restore it with a wrong passphrase.
8. Restore it with the correct passphrase.
9. Check the live database after each restore step.
10. Check for leftover temporary files and processes.

`cargo test --release --offline`: 70 passed, 0 failed, 1 ignored (the manual
large-book benchmark). `npm run build` passed.

## Results

- AppImage launch and login: OK (about 4 seconds including extraction).
- Receivables: screen opens in under 1 second. It shows the first 200 of
  5,002 bills. **Show 500 more** changes the count to 700. **Print / PDF**
  loads all 5,002 bills before printing (the row count changed to
  "Showing 5002 of 5002 bills"). The native print dialog itself is a separate
  window and was not inspected. OK.
- Books Health Check: fully loaded 2 seconds after clicking the report. Score
  51/100, 0 critical, 5 warnings. OK.
- Backend benchmark on the 25,008-voucher copy (release build):
  - `outstanding` receivable: 84 ms (was 7,570 ms).
  - `exception_report`: 375 ms.
  - `stock_summary`: 47 ms.
  - `health_check`: 672 ms (was 8,209 ms).
- Day Book: loading at 4 s; all 25,008 vouchers shown by 12 s. OK.
- Trial Balance, Profit & Loss, Stock Summary, GST Summary, Bank
  Reconciliation, Audit Log: loaded in about 3 to 8 seconds. OK.
- Encrypted backup: created in under 1 second. File size 6.73 MB. The file
  starts with the encrypted format header, not the SQLite header. The list
  marks it as `encrypted`. OK.
- Wrong passphrase: shows "Wrong passphrase or damaged backup file."
  Vouchers stay at 25,008 and SQLite integrity stays `ok`. OK.
- Correct passphrase: restore succeeds, a safety copy
  `ZledgerCraft-pre-restore-*.db` is saved, the app returns to Select Company,
  and the database has 25,008 vouchers and integrity `ok`. OK.
- After restore, the default company opens. No leftover `.tmp` files were
  seen in the backups folder.

## Problems found and fixed during the stress test

- **Receivables was slow.** Two causes were found and fixed:
  1. The bill totals SQL join chose a slow plan in the bundled SQLite. The
     join now uses the voucher-entry index explicitly, and bill ageing uses
     Rust date math instead of two SQL date queries per bill.
     `outstanding` dropped from 7.57 s to 84 ms on 25,008 vouchers.
  2. The screen rendered all bills at once. It now shows the first 200 bills
     with **Show 500 more**. CSV export has all bills. Print / PDF loads all
     bills before printing.
- **Health Check was slow.** The same outstanding query ran twice inside
  Health Check. After the query fix, backend time dropped from 8.2 s to
  0.67 s, and the screen loaded in 2 s.
- **Reports menu interaction.** A single mouse click on a report now opens it.
  The filter box is a plain text field, so clicks and typing work without the
  native search-field behavior. Reports views accept both `Enter` and
  `Return`.

## Remaining limits

- Day Book still takes about 4 to 12 seconds to show all 25,008 rows.
- The test driver lost some synthetic key presses and clicks on the loaded
  machine. Only results seen in screenshots and database checks are listed.
- No Windows installer or signed automatic update was built or tested. Those
  need a Windows build host and signing keys.
