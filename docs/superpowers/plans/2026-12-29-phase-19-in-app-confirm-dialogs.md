# Phase 19 (2.9.1): In-App Confirm Dialogs — Task Plan

Date: 29 December 2026

## Goal

Replace the webview's `window.confirm` box with the app's own confirm dialog.
The old box had the title `JavaScript - tauri://localhost` and looked like an
error. The new dialog uses the Bazaar Bold modal style, with a clear title,
the message, and Cancel / OK buttons. Keyboard still works: Esc cancels and
Enter confirms.

## Small choices

- **One shared helper:** `src/confirm.tsx` exports `confirmDialog(message)`
  (returns a Promise of true/false) and `<ConfirmHost />`, mounted once in
  `App.tsx`. All 21 old `window.confirm` call sites now use
  `await confirmDialog(...)`.
- **Same text, same behaviour:** every message is unchanged. Cancel stops the
  action; OK runs it. The background page cannot take clicks or keys while
  the dialog is open.
- **Keys:** Enter confirms the focused button (OK by default). Esc always
  cancels. A click on the dark backdrop cancels too.
- **Fallback:** if the host is not mounted, `confirmDialog` falls back to the
  webview box. It is mounted for every signed-in screen.
- **No rule changes:** no backend or database change. No money or voucher
  logic touched.

## Tasks

- [x] `src/confirm.tsx`: Promise-based `confirmDialog` and `ConfirmHost`
  modal (Bazaar Bold modal classes, Cancel / OK, Enter / Esc).
- [x] `theme.css`: `.confirm-text` and `.confirm-actions` styles.
- [x] `App.tsx`: mount `<ConfirmHost />`.
- [x] Replace all `window.confirm` calls (Sale, Purchase, Delivery Note,
  Credit Note, Debit Note, Receipt Note warnings; delete company, voucher,
  godown, ledger, group, stock group, unit, stock item, user, employee, pay
  head, cost category, cost centre; restore backup; run payroll) with
  `await confirmDialog(...)`.
- [x] Version 2.9.1 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.9.1.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.9.1.
- [x] Real AppImage window smoke test: Stock Items delete shows the in-app **Please Confirm** dialog (title bar, message, Cancel (Esc) / OK (Enter), Bazaar Bold modal, no `JavaScript` window). Esc kept the item (`Keyboard` stayed in the list). OK ran the delete; the server refused with the expected banner because the item is used in vouchers. A fresh owner and the sample company were used in the test database.
