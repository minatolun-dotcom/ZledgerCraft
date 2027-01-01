# ZledgerCraft 2.22.0 Release Notes

Date: 1 January 2027

## What is new

- **Check for updates at start.** App Settings has a new tick box, on by
  default. After sign-in the app reads the latest release of
  `minatolun-dotcom/ZledgerCraft` on GitHub. When a newer version exists, a
  notice shows at the top of the screen. A failed check stays quiet. The
  check sends no personal data and can be turned off.
- **More update details.** When an update is offered, the Check for Updates
  panel shows the file name and size. After a download, the panel shows the
  SHA-256 value that was checked.
- **Releases on tag push.** The GitHub workflow now creates a GitHub Release
  on a `v*` tag push and uploads the AppImage and the Windows installer. The
  release then has the files and `sha256:` digests the app reads.
- The unused constant warning in `updater.rs` is gone.

## Test hook

`ZC_UPDATE_API_URL` can point the update check to a loopback test server
(`http://127.0.0.1:...` or `http://localhost:...`). All other update
addresses must be `https://`.

## Checks

- `cargo test`: 79 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.22.0_amd64.AppImage`, 110,160,376 bytes,
  SHA-256 `4839f9c0feaa3086a5078f1639a6bd5a08b85d434cb7c0bd9197a1ba2065fd5d`.
- Real AppImage smoke with a loopback test server: the startup notice, update
  file details, confirm box, download, SHA-256 check, AppImage replace and
  Restart Now were seen. Details are in the Phase 31 plan.
- Not seen live: the Windows installer path, code signing, and a wrong
  checksum in the UI (covered by the Rust test).

## Not in 2.22.0

- No silent install, beta channel, rollback, delta download or macOS package.
- The Windows installer path is still not run on a Windows machine here.
- The Windows installer is still not code-signed (SignPath approval and
  secrets are pending).
- A LAN browser client cannot install the update.
