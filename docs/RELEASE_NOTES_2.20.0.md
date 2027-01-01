# ZledgerCraft 2.20.0 Release Notes

Date: 31 December 2026

## What is new

- **Share the books on your local network (LAN).** Users & Settings has a new
  owner setting **Share books on the local network**. When it is on, this
  computer is the host and runs a small web server on port 48120. The page
  shows the address to open on the other computers, for example
  `http://192.168.1.5:48120/`. The setting is saved and the server starts
  again on the next launch.
- **Use the app from a browser on another computer.** Other computers in the
  same local network open that address in a normal web browser. They see the
  same app screens. Each person signs in with their own user and role. Lock
  (Ctrl+L), the idle lock and roles work for each signed-in client.
- **One database on the host.** The books stay on the host computer. Every
  client writes through the same rules and the same database lock. The audit
  log records the user of each session. The host must stay on with the app
  open.
- **Host files stay on the host.** CSV and Excel imports are read from the
  host's `imports/` folder. Exports, backups and restore use the host's
  folders.
- **Warning:** the connection is plain HTTP and is not encrypted. Use this
  only on a trusted local network.

## Checks

- `cargo test --offline`: passed (77 passed, 0 failed, 1 ignored; includes
  new tests `lan_api_sessions_are_separate_and_roles_apply` and
  `lan_http_login_sets_cookie_and_logout_clears_it`).
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0 (tests, frontend build, AppImage
  and docs present).
- Linux AppImage built locally: `ZledgerCraft_2.20.0_amd64.AppImage`,
  109,165,048 bytes, SHA-256
  `7b294388e1ccfde6328b6e13de35a8c4267266c5a03b00fc0947acae58043a34`.
- Real AppImage smoke test on a test database copy: the LAN checkbox in
  Users & Settings turned sharing on and showed
  `http://172.16.0.2:48120/`; the server served the app page and API over
  HTTP; a login set the HttpOnly cookie; a ledger created through the API
  appeared on the desktop Ledgers screen; a viewer was refused a write; a
  second client's lock did not lock the first; a real Firefox window showed
  the Sign In screen, signed in as `asha Owner` and listed the company;
  the server started again after a restart; turning sharing off closed the
  port. Details are in the phase 29 plan file. All calls came from this
  computer through 127.0.0.1; a second physical computer was not used. The
  Windows installer was not built on this machine.

## Not in 2.20.0

- No internet sharing, cloud sync or HTTPS.
- No database sharing over a network file share.
- No list of signed-in clients and no remote sign-out.
- The Windows installer is not code-signed yet.
