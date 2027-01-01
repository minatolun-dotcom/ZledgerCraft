# ZledgerCraft 2.23.0 Release Notes

Date: 1 January 2027

## What is new

- **One-click update notice.** When an update is available, the notice at
  the top has a **Download and Install** button. It asks for confirm,
  downloads the file, checks the SHA-256 value, and then shows **Restart
  Now** in the notice.
- **Beta channel.** New App Settings tick box **Include beta (pre-release)
  updates**, off by default. When it is on, Check for Updates reads the
  release list on GitHub and offers pre-release builds too. A plain version
  is newer than a pre-release of the same version.
- **Roll back an update.** The old Linux AppImage is kept as a hidden
  `.old` file. **Roll Back to Previous Version** in Check for Updates puts
  it back and asks for a restart.
- **SHA256SUMS file on releases.** Each GitHub Release now includes a
  `SHA256SUMS` file with the checksums of the AppImage and the Windows
  installer.

## Checks

- `cargo test`: 79 passed, 0 failed, 1 ignored.
- `npm run build`: passed.
- `scripts/independent_check.sh`: exit 0.
- AppImage: `ZledgerCraft_2.23.0_amd64.AppImage`, 110,168,568 bytes,
  SHA-256 `cd34791960f989848f79e3bebb57373d3e284d1da299ff21798cc1decfba9ed1`.
- Real AppImage smoke with a loopback test server: the one-click notice,
  confirm box, download, SHA-256 check, install, Restart Now from the notice,
  the beta tick box, and Roll Back to Previous Version were seen. Details
  are in the Phase 32 plan.
- Not seen live: the beta release-list fetch against real GitHub (the Rust
  test covers it), `SHA256SUMS` on a release (added on the next tag push),
  the Windows installer path and code signing.

## Not in 2.23.0

- No silent background install, delta download or macOS package.
- Roll back works only for the Linux AppImage. On Windows, download an
  older installer from the GitHub Release page.
- The Windows installer is still not code-signed (SignPath was not
  approved).
