# Phase 31 (2.22.0): Close the Update Gaps — Task Plan

Date: 1 January 2027

## Goal

Close the gaps left after Phase 30 (updates from GitHub Releases):

1. The live install path was not seen because GitHub has no release newer
   than 2.14.0.
2. No check on startup.
3. The panel did not show the update file or the checked SHA-256.
4. Releases had to be made by hand; the workflow only uploaded build files.
5. A compiler warning for the unused `REPO` constant.

## Small choices

- **Startup check.** New app setting `update_check_on_startup`, on by default.
  Tick box **Check for updates at start** in App Settings. After sign-in the
  app runs `check_updates(true)`; when an update is available it shows a
  sticky notice at the top of the screen. A failed check stays quiet.
- **Panel details.** When an update is offered, the panel shows the file name
  and size. After an install, the panel shows the SHA-256 value that was
  checked.
- **Test update source.** `ZC_UPDATE_API_URL` can point the update check to a
  loopback address. `allowed_update_url` allows `https://` and
  `http://127.0.0.1:` / `http://localhost:` only. This lets a local test
  server act as GitHub for a real AppImage smoke test of the install path.
- **Release job.** `.github/workflows/build-windows.yml` now has a `release`
  job. On a tag push `v*` it downloads both build files and creates a GitHub
  Release with `softprops/action-gh-release@v2`. The workflow permission
  `contents` changes from `read` to `write`.
- **Not in this phase (cannot be done here):** a live Windows installer run,
  code signing (needs the SignPath approval and secrets), pushing the repo or
  creating the GitHub Release (needs the user's go-ahead).

## Tasks

- [x] `updater.rs`: remove `REPO`; add `allowed_update_url` and the
  `ZC_UPDATE_API_URL` test hook.
- [x] `models.rs`, `auth.rs`, `commands.rs`: `update_check_on_startup` setting
  and `set_app_settings` argument.
- [x] `scripts/gen_lan_dispatch.py` run to rebuild `lan_dispatch.rs`.
- [x] `App.tsx`: startup check and sticky update notice.
- [x] `Users.tsx`: App Settings tick box; file name/size; SHA-256 line.
- [x] `api.ts`: `AppSettings` and `setAppSettings` new field.
- [x] `tests.rs`: settings tests; allowed URL checks.
- [x] Workflow `release` job.
- [x] Version 2.22.0, docs, `scripts/independent_check.sh`.
- [ ] `cargo test`, `npm run build`, AppImage build, `independent_check.sh`
  and the real AppImage smoke test with a loopback test server. Results go
  below.

## Smoke test (2.22.0 AppImage)

Checks: `cargo test` 79 passed, 0 failed, 1 ignored; `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.22.0_amd64.AppImage`, 110,160,376 bytes, SHA-256
`4839f9c0feaa3086a5078f1639a6bd5a08b85d434cb7c0bd9197a1ba2065fd5d`.

Test server on `127.0.0.1:48765` served a release JSON (v99.0.0, asset 136
bytes, `sha256:3676e9...`) and the asset. A copy of the 2.22.0 AppImage ran
from `/tmp/zc_smoke222/app` with
`ZC_UPDATE_API_URL=http://127.0.0.1:48765/releases/latest`.

Seen on screen (screenshots `/tmp/zc_smoke222/tests/p1..p6/shots`):

- After sign-in the sticky notice: "Update available: ZledgerCraft 99.0.0.
  Open Users & Settings (U) to download and install it." A click closed it.
- App Settings shows "Check for updates at start" ticked.
- Check for Updates: Latest release on GitHub 99.0.0; "Version 99.0.0 is
  available on GitHub. You have 2.22.0."; "File:
  ZledgerCraft_99.0.0_amd64.AppImage (0.0 MB)".
- Download and Install Update: confirm box "Download and install ZledgerCraft
  99.0.0 from GitHub Releases? The file is checked with its SHA-256
  checksum."
- OK: the server log shows the asset GET 200. The panel shows "ZledgerCraft
  99.0.0 was installed. Restart the app to use it." and "SHA-256 checked:
  3676e9...". The AppImage copy changed to SHA-256 `3676e9...` (the test
  asset).
- Restart Now: the old window closed and a new process started. The new
  window showed the Sign In screen.

Not seen live: the Windows installer path, code signing, and a bad checksum
in the UI (the Rust test covers the wrong checksum).

Published release: `main` and tag `v2.22.0` were pushed. Workflow run
`53117943211` finished with the windows, linux and release jobs all success.
GitHub Release `v2.22.0` has `ZledgerCraft_2.22.0_amd64.AppImage` (83,216,888
bytes, `sha256:d67ac50a...`) and `ZledgerCraft_2.22.0_x64-setup.exe`
(3,730,248 bytes, `sha256:bc027850...`), both with digests.

Real GitHub check with the 2.22.0 AppImage: after sign-in no notice appeared
(already on the newest release). Check for Updates showed "Latest release on
GitHub 2.22.0" and "You are up to date. The newest GitHub release is 2.22.0
(you have 2.22.0)."
