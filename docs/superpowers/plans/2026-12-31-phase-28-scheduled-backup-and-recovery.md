# Phase 28 (2.19.0): Scheduled Backup and Password Recovery — Task Plan

Date: 31 December 2026

## Goal

Close the known limits "backups run on exit only" and "no password recovery".

## Small choices

- **Scheduled backup setting.** New app setting `auto_backup_hours`
  (0 to 24, default 0 = off). `AppSettings` carries it through
  `get_app_settings` and `set_app_settings`. Users & Settings has the field
  **Scheduled Backup (hours)**.
- **When it runs.** A new command `scheduled_backup` checks the setting and
  the timestamp of the newest `ZledgerCraft-auto-*.db` file. It writes a new
  auto backup only when there is none or the newest is older than the set
  hours. The check reuses the exit backup code (same keep count, same audit
  action `auto_backup`, detail `Scheduled backup`). The app calls it every
  minute while signed in and ignores errors.
- **Recovery code.** New `users` columns `recovery_hash` and `recovery_salt`
  (migration entries added). Only the hash is stored. The code is 16
  characters from an easy alphabet in four groups, for example
  `ABCD-EFGH-JKLM-NPQR`. It is shown one time.
- **Make a code.** `create_recovery_code` (owner only, own account only)
  stores a new hash and replaces any old code. Users & Settings shows the
  code once.
- **Use a code.** `recover_password` (no session needed) checks user name,
  code and active flag, checks the password length rule, sets the new
  password, clears the code (one time) and writes an audit row. Sign In has
  a **Forgot Password?** panel. Lower case and missing dashes are accepted.
- **No new dependencies.**

## Tasks

- [x] `db.rs`: recovery columns in schema and migrations.
- [x] `auth.rs`: `auto_backup_hours`, settings changes, `create_recovery_code`,
  `recover_password`.
- [x] `core.rs`: `scheduled_backup` and shared auto backup helper.
- [x] `commands.rs`, `lib.rs`: `create_recovery_code`, `recover_password`,
  `scheduled_backup`, settings argument.
- [x] `models.rs`, `api.ts`: `auto_backup_hours` and new commands.
- [x] `App.tsx`: backup timer while signed in.
- [x] `Users.tsx`: scheduled backup field, Create Recovery Code button.
- [x] `Auth.tsx`: Forgot Password? panel.
- [x] Tests `scheduled_backup_runs_when_due` and
  `recovery_code_resets_password_once`.
- [x] Version 2.19.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.19.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated.
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Smoke test (2.19.0 AppImage, 31 December 2026)

- Users & Settings showed `Scheduled Backup (hours)` and `Create Recovery
  Code`. Create Recovery Code showed a code one time (format
  XXXX-XXXX-XXXX-XXXX) and the audit row `create_recovery_code`.
- Set Scheduled Backup (hours) to 1 and Save Settings: the page showed
  `App settings saved.`; the database stored `auto_backup_hours = 1`. Within
  24 seconds a `ZledgerCraft-auto-*.db` file was written with audit
  `auto_backup` / `Scheduled backup`.
- Forgot Password? on Sign In opened the Reset Password panel. A code typed
  in lower case with dashes reset the password. The audit row was
  `recover_password` and the stored code hash was cleared. The old password
  showed `Wrong user name or password.`; the new password signed in. The same
  code again showed `Wrong user name or recovery code.`

## Not in this phase

- Email or remote password reset.
- Backup to a cloud folder or network share.
- A password recovery code for other users (the owner resets them in Users &
  Settings).
