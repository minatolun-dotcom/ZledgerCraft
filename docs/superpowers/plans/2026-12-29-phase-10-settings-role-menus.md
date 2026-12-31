# Phase 10 (2.1.0): Settings, Role Menus and Daily-Use Polish — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done. Every UI task follows `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close the small gaps found while checking 2.0.0 in the real app window.
Owners can set the idle lock time and the number of auto backups kept. Each
role sees only the Gateway actions it may use. Ctrl+L locks the screen.
Sign In remembers the last user name. A sign-in bug is fixed.

## Small choices (to keep 2.1.0 small)

- **Idle lock minutes:** whole number 5 to 120, default 15. Stored in
  `app_settings`. The backend checks it on every command and the frontend
  timer uses it too.
- **Auto-backup copies kept:** whole number 1 to 20, default 5. Used on app
  exit.
- **Role-aware Gateway:** owner sees all items. Operator and viewer do not
  see Backup & Data, Lock Books or Close Financial Year. Only the owner
  sees Users & Settings. The viewer read-only note stays.
- **Ctrl+L** locks the screen from any signed-in screen. The Lock button
  still works.
- **Remembered user name:** Sign In fills in the last user name used on this
  computer. The password is never saved.
- **Fix from 2.0.0 check:** after sign-in with existing companies, Company
  Select opens in list mode (not the creation form).

**Not in 2.1.0:** remote multi-user, cloud sync, password recovery, per-user
company access.

---

## Task 1: Backend settings and idle limit

- [x] `models.rs`: `AppSettings { idle_minutes, auto_backup_keep }`;
  `AuthStatus` gets `idle_minutes`.
- [x] `auth.rs`: `idle_minutes(conn)`, `auto_backup_keep(conn)`,
  `app_settings(conn)`, `set_app_settings(conn, idle, keep)` with range
  checks and audit row; `session_idle(last_active, minutes)`.
- [x] `commands.rs`: `require_session` and `auth_status` use the saved idle
  limit. New commands `get_app_settings` (read) and `set_app_settings`
  (owner settings).
- [x] `lib.rs`: auto-backup on exit uses the saved keep count. Register the
  new commands.
- [x] Test `app_settings_limits_and_idle_check`: defaults, range errors,
  save and read back, audit row, idle check for the chosen minutes.
- [x] Check: `cargo test`.

## Task 2: Frontend

- [x] `api.ts`: `AppSettings`, `AuthStatus.idle_minutes`,
  `getAppSettings`, `setAppSettings`.
- [x] `App.tsx`: idle timer uses the saved minutes and notice text; Ctrl+L
  locks the screen; load settings after sign-in.
- [x] `Users.tsx`: App Settings panel with idle lock minutes and auto-backup
  copies kept; save and audit. Uses the shared `panel` / `field` classes.
- [x] `Gateway.tsx`: role-aware items (owner-only actions hidden for other
  roles).
- [x] `Auth.tsx`: prefill the last user name from local storage and save it
  on success.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: owner sign-in opens Select Company list; settings
  save with audit row; remembered user name; operator and viewer menus match
  the role and viewer note shows. (Ctrl+L: the test input path could not hold
  Ctrl, so it was not exercised on the real window.)
- [x] Version 2.1.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.1.0.md`, README, roadmap status, UI design doc
  note if needed, plan checkboxes.
- [x] `scripts/independent_check.sh` updated to 2.1.0 and checks the new
  release notes and plan.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
