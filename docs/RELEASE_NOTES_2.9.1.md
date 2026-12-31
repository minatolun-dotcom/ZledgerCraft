# ZledgerCraft 2.9.1 Release Notes

Date: 29 December 2026

Phase 19: in-app confirm dialogs.

## What is new

- **No more "JavaScript - tauri://localhost" popup.** Every confirm box is
  now an in-app Bazaar Bold dialog titled **Please Confirm**. It shows the
  same message as before and has **Cancel (Esc)** and **OK (Enter)** buttons.
- **Same places, same behaviour:** expired batch warnings on Sale, Purchase,
  Delivery Note, Credit Note, Debit Note and Receipt Note; negative stock
  warning; delete company, voucher and all masters; delete user, employee,
  pay head, cost category and cost centre; restore backup; run payroll.
- **Keyboard:** Enter confirms (OK by default), Esc cancels. A click on the
  dark backdrop also cancels. Keys and clicks do not reach the form behind
  the dialog.
- **No rule changes:** no backend or database change.

## Checks

- `cargo test`: 62 passed.
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.9.1_amd64.AppImage`.

## Not in 2.9.1

No change to warning text, voucher rules, or which actions ask for
confirmation.
