# Phase 35 (2.26.0): LAN Clients and Remote Sign-Out — Task Plan

Date: 1 January 2027

## Goal

Show the owner which screens and LAN browser clients are signed in, and let
the owner sign a client out from the desktop app.

## Choices

- **Session data.** `Session` keeps the user, `last_active` and a new
  `client` field: the client computer address from the TCP connection, or
  "This computer" for the desktop window. `commands::with_request` sets the
  token and the address for the command thread; the old `with_token` calls
  it with an empty address. `lan::api_core_from` takes the address and
  `api_core` keeps its old signature for tests.
- **List.** `list_lan_clients` (permission `users`) drops idle sessions,
  then returns each session as `LanClient { id, user, role, client,
  last_active_secs, current }`, current screen first. `id` is a 16-hex
  hash of the token, so the cookie token is never sent to a screen.
- **Sign out.** `sign_out_client(id)` (permission `users`) removes the
  matching session at once and adds the audit row "Signed out <user> on
  <client>". It refuses the current screen ("Use Lock instead") and an
  unknown id ("That client is no longer signed in.").
- **Turn off sharing.** Turning LAN sharing off clears all LAN sessions
  (keeps the desktop "This computer" session).
- **Screen.** Users & Settings, LAN Sharing panel: when sharing is on, a
  table with User, Role, Client, Last active, and Sign out for other
  clients, plus a Refresh button. A confirm box asks before sign out.
- **Not changed:** plain HTTP; no separate LAN-only permission.

## Tasks

- [x] Backend: session client, `with_request`, `LanClient`,
  `list_lan_clients`, `sign_out_client`, audit row, clear LAN sessions.
- [x] `lan.rs` passes the peer address; `lan_dispatch.rs` regenerated.
- [x] `api.ts` and `Users.tsx` client table.
- [x] Rust test `lan_client_list_and_remote_sign_out`.
- [x] Version 2.26.0, docs, `scripts/independent_check.sh`.
- [ ] Checks and smoke test. Results go below.

## Smoke test (2.26.0 AppImage)

Checks: `cargo test` 82 passed, 0 failed, 1 ignored (new
`lan_client_list_and_remote_sign_out`); `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.26.0_amd64.AppImage`, 110,262,776 bytes, SHA-256
`0b7b004b714a10c5053c3deddde5b2ac72d172b14c84f4241e871b89e8f6783b`.

Seen with the real AppImage (`/tmp/zc_smoke226/tests/p1/shots/L2..L6`):

- Users & Settings, LAN Sharing panel, with sharing on: **Signed-in
  clients** table with Refresh button. The screen itself shows
  "asha (this screen) | Owner | This computer | just now".
- HTTP LAN flow (`s1.log`): two browser logins as `asha` from 127.0.0.1.
  `list_lan_clients` returned 3 rows: the two 127.0.0.1 clients (one
  current) and the desktop "This computer" session.
- `sign_out_client` with another client's id returned ok. That client's
  next call returned 401 "Sign in to continue.". The list then had 2
  rows.

Not seen live: a second LAN client in the UI table while the screenshot
was taken, and a click on the **Sign out** button (the API step did the
same action). Audit row is covered by the Rust test.
