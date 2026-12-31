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
- `scripts/independent_check.sh`: exit 0 (tests, frontend build, AppImage
  and docs present).
- Linux AppImage built locally: `ZledgerCraft_2.19.0_amd64.AppImage`,
  109,046,264 bytes, SHA-256
  `cca4ab0e89593af47bc85c665bb0d0a04d4a391573a00e9ce91a36b0e1c9933b`.
- Real AppImage window smoke test on the 2.15.0 to 2.19.0 changes
  (keyboard focus and loading ring, Stock Journal To Item, bank Match
  picker, CSV/Excel import list and Excel preview, scheduled backup,
  recovery code and Forgot Password?). Results are in the phase 24 to 28
  plan files. The Windows installer was not built on this machine.

## Not in 2.19.0

- No email or remote reset. Recovery works on this computer only.
- A recovery code is made only for your own account. The owner resets other
  users in Users & Settings.
- The Windows installer is not code-signed yet.
