# Phase 29 (2.20.0): Local Network (LAN) Sharing — Task Plan

Date: 31 December 2026

## Goal

Let other computers in the same local network use the books. One computer
runs ZledgerCraft as the host. People on other computers open a web address in
a browser, sign in with their own user and work in the same app. This closes
the known limit "multi-user over a network" for a local network only.

## Small choices

- **Host on the desktop app.** New owner setting **Share books on the local
  network** in Users & Settings, default off. When on, the desktop app starts
  a small web server on port 48120 and shows the address to open on the other
  computers (for example `http://192.168.1.5:48120/`). The setting is saved,
  so the server starts again on the next launch.
- **Web clients, no install.** Other computers use a normal browser. The
  server sends the same built frontend that the desktop window uses, and a
  small JSON API (`POST /api/<command>`) that calls the same command bodies.
  No new dependencies: `std` TCP sockets and `ring` for tokens.
- **One session per client.** The single desktop session becomes a map of
  sessions keyed by a token. The desktop window keeps the fixed token
  `local`. Each browser client gets a random token in an HttpOnly,
  SameSite=Strict cookie when it signs in. Lock, idle lock and roles work per
  client. The audit log records the user of each session.
- **One database on the host.** The database stays in the host's app data
  folder. Every write still goes through the same command bodies and the
  same database lock. No network database file, no merge.
- **Same commands.** Each Tauri command is now a thin wrapper around a
  `*_inner(&AppState, ...)` body. `src-tauri/src/lan_dispatch.rs` (generated
  by `scripts/gen_lan_dispatch.py` from `commands.rs`) routes each command
  name to its inner body. Run the script again after adding a command.
- **HTTP only.** The connection is plain HTTP. The UI says: "Use only a
  trusted local network. The connection is not encrypted."
- **Host files stay on the host.** Imports are read from the host's
  `imports/` folder, exports, backups and restore work on the host's folders.
  The import file list shows the host path.

## Tasks

- [x] `commands.rs`: `sessions` map keyed by token, `with_token`,
  `LOCAL_TOKEN`, wrapper + inner bodies for every command, `lan_info`,
  `set_lan_share`, `lan` handle in `AppState`.
- [x] `auth.rs`: `lan_share` and `set_lan_share` settings in `app_settings`
  with an audit row (`LAN sharing on` / `LAN sharing off`).
- [x] `models.rs`: `LanInfo`.
- [x] `lan.rs`: HTTP server (port 48120), static files from the app assets,
  JSON API, cookie token, login/logout cookie handling, stop switch,
  `local_urls` finder.
- [x] `scripts/gen_lan_dispatch.py` and `src-tauri/src/lan_dispatch.rs`
  (115 core + 16 app commands, plus the 2 new commands).
- [x] `lib.rs`: start the server on launch when sharing is on; register
  `lan_info` and `set_lan_share`.
- [x] `api.ts`: browser transport (fetch `/api/<command>`) when not in the
  desktop window; `lanInfo`, `setLanShare`.
- [x] `CompanySelect.tsx`: quit key works in a browser (`window.close`).
- [x] `Users.tsx`: Local Network (LAN) Sharing panel with the toggle, the
  address and the warning.
- [x] Tests `lan_api_sessions_are_separate_and_roles_apply` and
  `lan_http_login_sets_cookie_and_logout_clears_it`.
- [x] Version 2.20.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.20.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.20.0.
- [ ] `scripts/independent_check.sh`, AppImage build and UI smoke test: run
  at the release step.

## Smoke test (2.20.0 AppImage, 31 December 2026)

Filled in at the release step.

## Not in this phase

- Internet sharing, port forwarding, a cloud server or a hosted service.
- HTTPS or encrypted traffic. Share only on a trusted local network.
- Fixed user letters on the host (a LAN client runs in a browser; the
  desktop app on the host keeps its normal window).
- Merging two databases or editing the database file over a network share.
- Showing which users are signed in, or forcing another client to sign out.
