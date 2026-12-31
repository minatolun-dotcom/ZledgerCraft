# Phase 9 (2.0.0): Security, Multi-User and Distribution — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done. Every UI task follows `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Make ZledgerCraft safe for a small team and easy to install and update. A
login screen comes before company select. Roles (owner, operator, viewer)
control what a user may do. Passwords are salted hashes. The app locks after
idle time. Every write is audited with the user name. A backup runs on exit
and keeps the last N copies. Users can check for updates by hand only.

## Small choices (to keep 2.0.0 small)

- **Users table:** name (unique, case-insensitive), role
  `owner`/`operator`/`viewer`, salted password hash, active flag.
- **Password rule:** at least 4 characters. Salt is random per user. Hash is
  20,000 rounds of salted SHA-256 (new `sha2` dependency, already in the
  lock file). No plain password is stored anywhere.
- **First run:** when the database has no users, the app shows "Create Owner
  Account". Old 1.x databases have no users, so they get one owner account on
  first open and keep all data.
- **Session:** kept in app state with the user id, name and role, and a last
  active time. No activity for 15 minutes locks the screen and signs the
  user out. All commands except setup, login and status need a session.
- **Roles:**
  - owner: everything.
  - operator: masters write, voucher write, reports, exports. No backup,
    restore, lock date, year close, user management or app settings.
  - viewer: reports and lists only. No writes at all.
- **Permission check:** inside each Tauri command (`guard_read`,
  `guard_write`, `guard_owner`). A denied call returns a clear error.
- **Audit:** `audit_log` gets a `user_name` column. Old rows keep an empty
  name. The Audit Log report gets filters by user and date range.
- **Auto-backup on exit:** on app exit, if any company exists, write
  `ZledgerCraft-auto-<stamp>.db` and delete older auto backups so only the
  last 5 remain. Manual backups and pre-restore copies are never deleted.
  Restore already verifies the restored file; keep and test this.
- **Update check:** a "Check for updates" button shows the current version
  and opens a web page in the default browser. No download, no network call
  from the app. Owner can set the page address in Users & Settings.
- **Windows build:** bundle config and `docs/WINDOWS_BUILD.md` updated. Not
  run on this Linux machine; say so.

**Not in 2.0.0:** cloud sync, remote multi-user over a network, mobile,
password recovery, signing keys.

---

## Task 1: Schema, migration and auth module

- [x] `db.rs`: add `users` and `app_settings` tables; add migration
  `audit_log.user_name TEXT NOT NULL DEFAULT ''`; add them to backup table
  list and the existing in-place migration flow.
- [x] `models.rs`: `User`, `UserInput`, `UpdateUserInput`, `LoginInput`,
  `SessionUser`, `AuthStatus`, `UpdateInfo`.
- [x] New `auth.rs`: salted hash, setup owner, login, list users, create,
  update, delete user (last active owner and self-delete guarded),
  change password, role permission table, session idle timeout helper,
  thread-local current user name, app settings get/set, update info.
- [x] `Cargo.toml`: add `sha2 = "0.10"`.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

## Task 2: Core changes

- [x] `core::audit` and `payroll::audit` write the current user name.
- [x] `list_audit` takes optional user and date filters; `AuditRow` gets
  `user_name`.
- [x] `core::auto_backup(conn, dir, keep)` writes the auto backup, prunes
  older auto backups, skips when there are no companies, writes an audit
  row. Backup, restore and auto-backup write audit rows with company_id 0.
- [x] Audit hardening: every write function writes an audit row; list the
  read-only functions in the Phase 9 report.
- [x] `lib.rs`: `AppState` gets a `session` mutex. On `RunEvent::Exit`, run
  auto-backup.
- [x] Check: `cargo test`.

## Task 3: Commands and permissions

- [x] `commands.rs`: add `guard_read`, `guard_write`, `guard_owner` helpers
  that check session and role, refresh idle timer and set the thread-local
  user. Apply to every existing command.
- [x] New commands: `auth_status`, `setup_owner`, `login`, `logout`,
  `list_users`, `create_user`, `update_user`, `delete_user`,
  `change_password`, `set_update_url`, `check_updates`, `open_update_page`.
- [x] Register all new commands in `lib.rs`.
- [x] Check: `cargo test` and `cargo build` (no unused warnings for the new
  module).

## Task 4: Backend tests

- [x] `auth_setup_login_and_roles`: first run needs setup; setup creates one
  owner; second setup refused; wrong password refused; login works; user
  list hides hashes; owner can add operator and viewer; permission table
  checked for all three roles.
- [x] `users_guard_last_owner_and_self_delete`: last owner cannot be
  deleted, deactivated or demoted; a user cannot delete themselves; audit
  rows carry the user name.
- [x] `audit_filter_by_user_and_date`: two users write rows; filter by user
  and by date range.
- [x] `auto_backup_keeps_last_n_and_restore_verifies`: 3 auto backups with
  keep 2 leaves 2 auto files; manual backups are kept; no companies means no
  backup; restore of a valid backup passes verify; restore of a broken file
  fails.
- [x] `old_1_8_database_gets_owner_and_keeps_data`: database without users
  (old schema) opens, needs setup, setup adds the owner, companies/vouchers
  are unchanged.
- [x] Check: `cargo test`.

## Task 5: Frontend

- [x] `api.ts`: user, session, update types and methods; `AuditRow.user_name`;
  audit filter arguments.
- [x] `Auth.tsx`: Setup Owner screen and Login screen, using `Screen`, tokens,
  Bazaar Bold form panel. No tab row.
- [x] `Users.tsx`: Users & Settings screen (owner only): user list, add,
  edit role/active, reset password, delete, update page address, Check for
  updates.
- [x] `App.tsx`: check auth status on load; show setup/login; session user
  state; idle lock timer (15 minutes); sign out; pass user to header and
  Gateway.
- [x] `components.tsx`: topbar shows the signed-in user, role and a Lock
  button.
- [x] `Gateway.tsx`: Users & Settings item for owners (key U).
- [x] `Reports.tsx`: Audit Log gets user and date filters and a User column.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 6: Release

- [x] UI smoke test notes (viewed / not viewed).
- [x] Version 2.0.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.0.0.md`, README, design doc, roadmap status,
  `WINDOWS_BUILD.md`, plan checkboxes.
- [x] `scripts/independent_check.sh` updated to 2.0.0 and checks the new
  docs.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
