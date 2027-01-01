# ZledgerCraft 2.21.0 Release Notes

Date: 1 January 2027

## What is new

- **Updates from GitHub Releases.** Users & Settings -> **Check for Updates**
  now reads the latest release of `minatolun-dotcom/ZledgerCraft` on GitHub.
  It shows the current version, the latest release on GitHub and a clear
  message: a newer version is available, or you are up to date. The blank
  **Update Page** address field is removed.
- **Download and install the update.** When a newer release has a file for
  this computer, the owner can press **Download and Install Update**. The app
  asks to confirm, downloads the file from GitHub Releases, checks the file
  size and the release SHA-256 checksum, and then:
  - Linux AppImage: puts the new AppImage in place of the running AppImage
    file and shows **Restart Now**.
  - Windows: downloads the installer to the app data `updates/` folder and
    starts it.
  - A release without a checksum, or with a wrong checksum, is not installed.
- **Open Release Page** opens the latest release page on GitHub in the
  browser.
- The check sends no personal data. It reads the release list from
  `api.github.com` only when you press **Check for Updates**.

## Checks

- `cargo test --offline`: 79 passed, 0 failed, 1 ignored. New tests:
  `github_release_update_check_compares_versions_and_picks_assets` and
  `update_download_checks_sha256_and_replaces_appimage`.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- Linux AppImage built locally: `ZledgerCraft_2.21.0_amd64.AppImage`,
  110,160,376 bytes, SHA-256
  `8693a1bbd122e62091ad709ed4a29be9df583a3fae7fdbb0d6b0d2cd176121f5`.
- Real AppImage UI smoke test: the panel shows version 2.21.0. Check for
  Updates read GitHub live and showed "You are up to date. The newest GitHub
  release is 2.14.0 (you have 2.21.0)." Open Release Page opened the release
  page in the browser. The update-available, download, checksum, install and
  Restart Now paths were not seen live, because GitHub has no release newer
  than 2.14.0; the Rust tests cover them. The Windows installer was not built
  on this machine.

## Not in 2.21.0

- No automatic or silent background updates. The check runs when you press
  Check for Updates.
- No beta channel, rollback or macOS package.
- A LAN browser client can check but cannot install the update; install on
  the host computer.
- The Windows installer is not code-signed yet.
