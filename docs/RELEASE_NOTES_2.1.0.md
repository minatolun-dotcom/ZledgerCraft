# ZledgerCraft 2.1.0 Release Notes

Date: 29 December 2026

Phase 10: settings, role menus and daily-use polish.

## App Settings (owner)

- New **App Settings** panel in **Users & Settings**:
  - **Idle Lock (minutes)**: whole number from 5 to 120, default 15.
  - **Auto-Backup Copies Kept**: whole number from 1 to 20, default 5.
- The backend session check, the frontend lock timer and the exit backup all
  use the saved values. Each save writes an audit row.
- Out-of-range values are refused with a clear message.

## Role-aware Gateway

- The Gateway menu now shows only the actions a role may use:
  - Owner: all items, including Backup & Data, Lock Books, Close Financial
    Year and Users & Settings.
  - Operator and viewer: Masters, Transactions, Reports, Payroll and Change
    Company only.
- The viewer read-only note stays on the Gateway.

## Lock and sign-in

- **Ctrl+L** locks the screen from any signed-in screen. The header Lock
  button still works.
- The lock screen notice shows the saved idle time in minutes.
- **Sign In** fills in the last user name used on this computer. The password
  is never saved.

## Fix from the 2.0.0 real-window check

- After sign-in, when companies already exist, **Select Company** now opens
  in list mode. Before this fix it could show the creation form first.

## Checks

- `cargo test`: 52 passed (new test for settings limits and idle check).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked with real keyboard and mouse input: owner
  setup, sign-in, wrong password refusal, user creation for operator and
  viewer, Lock, role refusal messages, exit auto-backup and the Select
  Company fix.
- AppImage: `ZledgerCraft_2.1.0_amd64.AppImage`.

## Not in 2.1.0

Remote multi-user, cloud sync, password recovery, per-user company access.
