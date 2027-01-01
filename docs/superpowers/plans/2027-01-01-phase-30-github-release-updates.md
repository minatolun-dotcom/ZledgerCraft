# Phase 30 (2.21.0): Updates from GitHub Releases — Task Plan

Date: 1 January 2027

## Goal

Close the limit "the update check only opens a web page; the Update Page
address is blank by default". The app checks GitHub Releases for
`minatolun-dotcom/ZledgerCraft`, shows the newest version, and the owner can
download and install the release file for this computer from GitHub.

## Small choices

- **GitHub Releases as the update source.** New `src-tauri/src/updater.rs`
  reads `https://api.github.com/repos/minatolun-dotcom/ZledgerCraft/releases/latest`.
  The blank "Update Page" address setting and its `set_update_url` command
  are removed. `check_updates` takes an `online` flag: `online = false` (panel
  open) only returns the current version and sends no request;
  `online = true` (Check for Updates click) reads GitHub.
- **One new dependency:** `reqwest` 0.12 (blocking, rustls-tls, webpki roots,
  no native TLS).
- **Version compare.** The tag (`v2.21.0`) is compared as whole numbers with
  the app version. A release is offered only when it is newer. A tag that
  cannot be read is never offered. An older GitHub release shows "You are up
  to date".
- **File for this computer.** Linux: the `*.AppImage` asset. Windows: the
  `*-setup.exe` asset (or any `.exe`). A release without a file for this
  computer shows the release page link only.
- **Install (owner only, host desktop only).** `install_update` reads the
  release again from GitHub, downloads the asset over HTTPS into the app
  data `updates/` folder, checks the file size and the `sha256:` digest from
  the release, and refuses a release without a checksum.
  - Linux AppImage: the checked file is copied next to the running AppImage
    (`$APPIMAGE`), checked again, set to 755 and renamed over the old file.
    The panel then shows `Restart Now` (`restart_app`, runs `app.restart()`).
    When the app does not run from an AppImage, the file stays in `updates/`
    with a message that tells the user the path.
  - Windows: the installer is downloaded to `updates/` and started. Not
    tested on this machine.
  - An audit row `install_update` records the download and the user.
- **LAN clients** can run the check (the host makes the request), but
  `install_update` and `restart_app` work only in the host desktop window.
- **Panel (Users & Settings -> Check for Updates).** Shows current version,
  latest release on GitHub, the message, Check for Updates, Download and
  Install Update (with the in-app confirm box), Open Release Page and, after a
  successful AppImage install, Restart Now.

## Tasks

- [x] `Cargo.toml`: `reqwest` 0.12 (blocking, rustls-tls).
- [x] `updater.rs`: GitHub release read, version compare, asset pick, digest
  check, HTTPS download, size + SHA-256 check, AppImage replace, install and
  audit row, `idle_info`, `latest_release_page`.
- [x] `models.rs`: `UpdateInfo` new fields, `UpdateInstallResult`.
- [x] `auth.rs`: remove `valid_update_url`, `set_update_url`, `update_info`;
  add `log_app_event`.
- [x] `commands.rs`: async `check_updates(online)` and `install_update`,
  `restart_app`, new `open_update_page` (opens the GitHub release page);
  remove `set_update_url`.
- [x] `lib.rs`: `mod updater`, handler list updated.
- [x] `scripts/gen_lan_dispatch.py`: rebuild `lan_dispatch.rs`.
- [x] `api.ts` and `Users.tsx`: new panel; remove the Update Page field.
- [x] Tests `github_release_update_check_compares_versions_and_picks_assets`
  and `update_download_checks_sha256_and_replaces_appimage`; old auth test
  updated.
- [x] Version 2.21.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.21.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.21.0.
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test.

## Smoke test (2.21.0 AppImage, 1 January 2027)

- `cargo test --offline`: 79 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- AppImage: `ZledgerCraft_2.21.0_amd64.AppImage`, 110,160,376 bytes,
  SHA-256 `8693a1bbd122e62091ad709ed4a29be9df583a3fae7fdbb0d6b0d2cd176121f5`.
- `scripts/independent_check.sh`: exit 0.
- Real AppImage UI (clean copy of `base.db`, signed in as `asha`, Users &
  Settings, scrolled to the panel):
  - Panel shows `Current version 2.21.0`, the text "Click Check for Updates
    to look at GitHub Releases.", Check for Updates enabled, Download and
    Install Update disabled, Open Release Page disabled.
  - No Update Page address field is shown.
  - A click on Check for Updates shows the busy labels for about one second.
    Then the panel shows `Latest release on GitHub 2.14.0` and "You are up to
    date. The newest GitHub release is 2.14.0 (you have 2.21.0)." Download
    and Install Update stays disabled. Open Release Page becomes enabled.
  - A click on Open Release Page shows "The release page is open in your web
    browser." The browser was started by `xdg-open`.
- Not seen live: the "update available" state, the confirm box, download,
  checksum check, AppImage replace and Restart Now. GitHub has no release
  newer than 2.14.0 on this date, so the live app reports "up to date" only.
  Those paths are covered by the Rust tests (release parse, version compare,
  asset pick, download, size and SHA-256 checks, file replace). The Windows
  installer path was not run.

## Not in this phase

- Automatic background checks or silent updates.
- Update channels (beta, nightly), rollback, or delta downloads.
- macOS packaging.
- A release step in the GitHub workflow (releases are still made by hand).
- Installing over a LAN browser client.
