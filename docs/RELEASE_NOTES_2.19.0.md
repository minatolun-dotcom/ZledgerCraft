# ZledgerCraft 2.19.0 Release Notes

Date: 31 December 2026

## What is new

- **Scheduled backup.** App Settings has a new field **Scheduled Backup
  (hours)**. Set 1 to 24 hours to write an auto backup while the app stays
  open. 0 is off (backup on exit only). The app checks every minute. It
  writes a copy only when the newest auto backup is older than the set
  number of hours. Auto backups still keep the saved number of copies. The
  audit row says `Scheduled backup`.
- **Password recovery with a one-time code.** Users & Settings ->
  Change My Password has a new button **Create Recovery Code**. It shows a
  code like `ABCD-EFGH-JKLM-NPQR` one time. Only the hash is stored. Write the
  code down.
- **Forgot Password?** The Sign In screen has a **Forgot Password?** button.
  Enter the user name, the recovery code and a new password. The code works
  one time. After use it is cleared. Lower case and missing dashes are
  accepted. The audit row is `recover_password`.

## Checks

- `cargo test --offline`: passed (75 passed, 0 failed, 1 ignored; includes
  new tests `scheduled_backup_runs_when_due` and
  `recovery_code_resets_password_once`).
- `npm run build`: passed.

## Not in 2.19.0

- No email or remote reset. Recovery works on this computer only.
- A recovery code is made only for your own account. The owner resets other
  users in Users & Settings.
- The Windows installer is not code-signed yet.
