# ZledgerCraft 2.14.0 Release Notes

Date: 31 December 2026

Release 2.14.0: Trust, encrypted backups and Books Health Check.

## What is new

- **Books Health Check:** Reports > Books Health Check (key `X`) shows a score
  from 0 to 100 and lists risks: unbalanced or empty vouchers, overdrawn cash or
  bank ledgers, negative stock, GST ledger mismatch, missing party GSTIN,
  missing HSN, old receivables and payables (over 90 days), large cash payments
  (INR 10,000 or more), and future-dated vouchers.
- **Encrypted backups:** In Gateway > Backup & Data, enter a passphrase
  (at least 8 characters) and click **Encrypted Backup**. The backup file uses
  the `.zcb` extension. It is encrypted and authenticated with AES-256-GCM.
  The key comes from the passphrase with PBKDF2-HMAC-SHA256 and a random salt.
  The passphrase is never stored.
- **Encrypted restore:** Encrypted backups show `encrypted` in the backup list.
  Click Restore, enter the passphrase, and click **Restore Backup**. A wrong
  passphrase or a damaged file stops the restore and leaves the current data
  unchanged. A safety backup is saved before a successful restore. Old `.db`
  backups restore as before.
- **Backup list:** The list now shows both `.db` and `.zcb` files and marks
  encrypted files.
- **Version:** 2.14.0.

## Stress test fixes

- Receivables and Payables now show the first 200 bills with a "Show 500 more"
  button. CSV export and Print / PDF still include all bills.
- Fixed a slow bill-totals query in the bundled SQLite and removed two SQL date
  queries per bill. Outstanding fell from 7.57 s to 84 ms on 25,008 vouchers.
- Books Health Check fell from 8.2 s to 0.67 s backend time (2 s screen load)
  on 25,008 vouchers.
- A single mouse click on a report in the Reports menu opens it.
- The Reports filter is a plain text field, so clicks and typing work without
  native search-field behavior. Reports views accept `Enter` and `Return`.

## Checks

- `cargo test --release --offline`: 70 passed, 0 failed, 1 ignored (manual
  large-book benchmark).
- `npm run build`: passed.
- Release binary built with `--features tauri/custom-protocol`.
- AppImage rebuilt: `ZledgerCraft_2.14.0_amd64.AppImage`,
  SHA-256 `24e9a83368d5fc4a473a17692be32c56793fef2caa4583e9f8956e10e2cdc94f`.
- Encrypted backup was checked in the real AppImage: create, list, wrong
  passphrase, correct restore, safety copy and database integrity.
- Stress test results and limits are in `docs/STRESS_TEST_2.14.0.md`.

## Not in 2.14.0

- No Windows installer. It still needs a Windows build machine.
- No signed automatic update. The app still opens the owner-set https update
  page.
