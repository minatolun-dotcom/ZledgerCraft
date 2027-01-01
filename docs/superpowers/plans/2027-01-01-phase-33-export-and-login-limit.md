# Phase 33 (2.24.0): Export Folder and Sign-in Limit — Task Plan

Date: 1 January 2027

## Goal

Two small features from the small/medium list:
1. Let CSV and JSON exports choose the folder.
2. Limit repeated wrong passwords.

Two other items from that list were checked and already exist: the Audit Log
screen already has user and date filters, and the keyboard keys already work
in the LAN browser client.

## Choices

- **Dialog.** Use Tauri's official dialog plugin (`tauri-plugin-dialog` 2,
  `@tauri-apps/plugin-dialog` 2.9.0). Capability file gets
  `dialog:allow-open`. A small `chooseExportFolder()` helper in `api.ts`
  returns `undefined` in a browser client (use the default folder), `null`
  when the user cancels, or the folder path.
- **Backend.** `export_csv` and `export_json` take `folder: Option<String>`.
  `export_dir` checks that a given folder exists; otherwise the app data
  `exports/` folder is used. Callers: Reports CSV/JSON, Day Book CSV and
  Payroll CSV.
- **Sign-in limit.** New module `login_limit.rs` with `LoginLimiter`, 5 wrong
  passwords max and a 5 minute lock per user name. `AppState` holds it;
  `login_inner` checks before the password check, counts only "Wrong user
  name or password." and clears on success. Counts are in memory only.
- **Deferred:** saved PDF file for invoices and reports goes to its own phase.

## Tasks

- [x] `login_limit.rs`, `AppState`, `login_inner`, `lib.rs` module.
- [x] Dialog plugin dependency, init, capability, npm package.
- [x] `export_dir` and `folder` argument; `lan_dispatch.rs` regenerated.
- [x] `api.ts`, Reports, Day Book, Payroll callers.
- [x] Tests in `tests.rs`.
- [x] Version 2.24.0, docs, `scripts/independent_check.sh`.
- [ ] Checks and smoke test. Results go below.

## Smoke test (2.24.0 AppImage)

Checks: `cargo test` 80 passed, 0 failed, 1 ignored; `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.24.0_amd64.AppImage`, 110,246,392 bytes, SHA-256
`b2c11e4816fb470634b7885f899a5a398d388a7ae1a0408d63140d573a303a26`.

Seen on screen with the real AppImage (screenshots
`/tmp/zc_smoke224/tests/p1` and `p2/shots`):

- Sign-in limit: five wrong passwords for `asha` were refused. The sixth
  try with the right password showed "Too many wrong passwords for this user
  name. Try again in 5 minutes." in red under the password box.
- Export folder: in Reports, Trial Balance, pressing X opened a window
  titled "Choose export folder" (found in the X window list next to the
  ZledgerCraft window).
- After a new app start the limiter was clear and sign-in worked again.

Not seen live: picking a folder in the dialog and writing the CSV file to it
(the Rust test covers the limiter; the export path code is shared with the
old exports folder path). Not built: saved PDF (next phase).
