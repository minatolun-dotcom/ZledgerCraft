# ZledgerCraft 2.24.0 Release Notes

Date: 1 January 2027

## What is new

- **Choose export folder.** In the desktop app, CSV and JSON exports ask for
  a folder first. The default `exports/` folder on the host is still used in
  the LAN browser client. A wrong folder shows a clear error.
- **Sign-in limit.** After 5 wrong passwords for one user name, that name is
  locked for 5 minutes. The message shows how many minutes are left. A good
  sign in clears the count. This works for the desktop app and LAN clients.
  The count resets when the app restarts.

## Checks

- `cargo test`: 80 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.24.0_amd64.AppImage`, 110,246,392 bytes,
  SHA-256 `b2c11e4816fb470634b7885f899a5a398d388a7ae1a0408d63140d573a303a26`.
- Real AppImage smoke: five wrong passwords locked the user name for 5
  minutes; a new app start cleared the lock; pressing X on Trial Balance
  opened the "Choose export folder" window.
- Not seen live: choosing a folder in the dialog and writing the CSV there.
  Saved PDF is not in this release.

## Not in 2.24.0

- Saved PDF for invoices and reports (next phase).
- The Windows installer is still not code-signed (SignPath was not
  approved).
