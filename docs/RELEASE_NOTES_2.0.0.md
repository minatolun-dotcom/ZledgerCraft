# ZledgerCraft 2.0.0 Release Notes

Date: 29 December 2026

Phase 9: security, multi-user and distribution.

## Users, sign in and roles

- New `users` table and a **Create Owner Account** screen on first run.
  Old 1.x databases have no users, so they ask for one owner account on
  first open and keep all companies and books.
- **Sign In** screen comes before company select. Passwords must have at
  least 4 characters and are stored as a salted SHA-256 hash (20,000
  rounds). No plain password is stored.
- **Roles:**
  - `owner`: all actions.
  - `operator`: masters write, voucher write, exports, reports.
  - `viewer`: reports and lists only.
- Every command now checks the session and the role. A denied action
  returns a clear message such as "Your role (viewer) is not allowed to do
  this action."
- The top bar shows the signed-in user, role and a **Lock** button.
- **Idle lock:** after 15 minutes with no activity the screen locks, the
  session is signed out and the password is asked again.

## Users & Settings

- New **Users & Settings** screen (owner, Gateway key `U`): add, edit, switch
  off and delete users, reset a password, and change your own password.
- The last active owner cannot be deleted, switched off or changed to
  another role. You cannot delete your own account.
- **Check for Updates**: shows the current version and opens a web page in
  the default browser when the owner has set an update page address. The
  app never downloads or installs an update by itself.

## Audit log

- `audit_log` gets a `user_name` column. Write actions in core and payroll
  write the signed-in user name. Old rows keep an empty name.
- Audit hardening: created ledgers and stock items, deleted companies,
  imports, exports, backups, restores and auto-backups now write audit
  rows too.
- The **Audit Log** report has filters for user, from date and to date, and
  a User column.

## Backup on exit and restore

- **Auto-backup on exit:** when a company exists, the app writes
  `ZledgerCraft-auto-<stamp>.db` and keeps the last 5 auto backups. Manual
  backups and pre-restore safety copies are never deleted.
- Restore checks the copy, runs the schema init and verifies the result
  again. A broken file is refused and the live database is left alone.

## Build and platform

- `sha2` dependency added for password hashing.
- `docs/WINDOWS_BUILD.md` is updated for 2.0.0. The Windows build is still
  not tested on this Linux machine; the steps and bundle config are in the
  doc.

## UI

- New screens (**Create Owner Account**, **Sign In**, **Users & Settings**)
  use the locked **Bazaar Bold** shell, tokens and form panels. No second
  theme was added.
- The Audit Log filter strip uses the shared `.doc-head` and `.inline-field`
  classes.

## Checks

- `cargo test`: 51 passed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- AppImage: `ZledgerCraft_2.0.0_amd64.AppImage`.

## Not in 2.0.0

Cloud sync, remote multi-user over a network, mobile, password recovery,
signing keys.
