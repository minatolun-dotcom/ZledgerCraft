# ZledgerCraft 2.26.0 Release Notes

Date: 1 January 2027

## What is new

- **Signed-in clients list.** When LAN sharing is on, the Users & Settings
  screen shows every signed-in screen and browser client: user, role,
  client computer address, last active time, and "(this screen)" for the
  window you are using.
- **Remote sign-out.** The owner can press **Sign out** on another client.
  That client must sign in again at once. The action is written to the
  audit log.
- Turning LAN sharing off now also signs out all LAN clients.

## Checks

- `cargo test`: 82 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.26.0_amd64.AppImage`, 110,262,776 bytes,
  SHA-256 `0b7b004b714a10c5053c3deddde5b2ac72d172b14c84f4241e871b89e8f6783b`.
- Real AppImage smoke: the LAN Sharing panel shows the "Signed-in clients"
  table with "asha (this screen) | Owner | This computer | just now".
  Over HTTP, two browser logins showed in `list_lan_clients` next to the
  desktop session; `sign_out_client` ended one client session, and its
  next call returned 401 "Sign in to continue.".
- Not seen live: the Sign out button click (the API step did the same
  action).

## Not in 2.26.0

- The LAN connection is still plain HTTP on a trusted local network.
- The Windows installer is still not code-signed.
