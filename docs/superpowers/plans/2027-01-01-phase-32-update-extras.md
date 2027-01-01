# Phase 32 (2.23.0): Update Extras — Task Plan

Date: 1 January 2027

## Goal

Close the small and medium update items from the feature list:

1. One-click install from the update notice.
2. Beta (pre-release) channel.
3. Roll back to the previous version.
4. `SHA256SUMS` file on each GitHub Release.

## Choices

- **Notice.** `BannerState` now has an optional `actions` list. The update
  notice shows **Download and Install**, asks with the in-app confirm box,
  runs `install_update`, then shows **Restart Now**. A failed call shows an
  error banner.
- **Beta channel.** New app setting `update_beta_channel` (off by default)
  and App Settings tick box **Include beta (pre-release) updates**. The
  update check reads `releases?per_page=20` when on and skips drafts and
  items without a version tag. Version compare now treats a plain version
  as newer than a pre-release of the same version.
- **Rollback.** `replace_file` keeps the old AppImage as `.<name>.old`.
  `rollback_file` swaps it back. New command `rollback_update` (host desktop
  only, settings permission) and **Roll Back to Previous Version** button.
  `UpdateInfo.rollback_available` drives the button. Only the Linux AppImage
  can roll back; other systems get a message.
- **SHA256SUMS.** The `release` workflow job writes `dist/SHA256SUMS` with
  `sha256sum` and uploads it with the release.
- **Not changed:** silent background install and delta downloads.

## Tasks

- [x] `updater.rs`: beta list parse, `version_parts` with pre-release,
  backup path, rollback, `rollback_available`.
- [x] `models.rs`, `auth.rs`, `commands.rs`, `lib.rs`: beta setting,
  `rollback_update` command, `lan_dispatch.rs` regenerated.
- [x] `App.tsx`, `Users.tsx`, `api.ts`, `theme.css`: notice buttons, beta
  tick box, rollback button.
- [x] Tests in `tests.rs`.
- [x] Workflow `SHA256SUMS` step.
- [x] Version 2.23.0, docs, `scripts/independent_check.sh`.
- [ ] Checks and the real AppImage smoke test. Results go below.

## Smoke test (2.23.0 AppImage)

Checks: `cargo test` 79 passed, 0 failed, 1 ignored; `npm run build` passed;
`scripts/independent_check.sh` exit 0. AppImage
`ZledgerCraft_2.23.0_amd64.AppImage`, 110,168,568 bytes, SHA-256
`cd34791960f989848f79e3bebb57373d3e284d1da299ff21798cc1decfba9ed1`.

Test server on `127.0.0.1:48766` served a v99.0.0 release and a 136-byte
test asset. A copy of the 2.23.0 AppImage ran from `/tmp/zc_smoke223/app`
with `ZC_UPDATE_API_URL=http://127.0.0.1:48766/releases/latest`.

Seen on screen (screenshots `/tmp/zc_smoke223/tests/p1..p5/shots`):

- After sign-in the notice shows "Update available: ZledgerCraft 99.0.0."
  with a **Download and Install** button.
- Clicking it shows the confirm box "Download and install ZledgerCraft 99.0.0
  from GitHub Releases? The file is checked with its SHA-256 checksum."
- OK: the server log shows the asset GET 200. The notice changes to
  "ZledgerCraft 99.0.0 was installed. Restart the app to use it." with
  **Restart Now**. The AppImage copy changed to the test asset
  (`sha256:c93e9f...`) and `.ZledgerCraft_2.23.0_amd64.AppImage.old` held the
  original file.
- **Restart Now** in the notice: the old process exited and a new process
  started (pid 119702).
- App Settings shows the new tick box **Include beta (pre-release) updates**.
- With a saved `.old` file next to the AppImage, the panel shows **Roll Back
  to Previous Version**. Clicking it shows the confirm box "Put the previous
  ZledgerCraft version back? The app will restart to use it." Enter put the
  saved file back: the AppImage copy became the saved test file
  (`sha256:ec60ef...`), `.old` was removed, and the panel showed "The
  previous version was put back. Restart the app to use it." with **Restart
  Now**.

Not seen live: the beta release-list fetch against real GitHub (no
pre-release exists yet; the Rust test covers list parse and pre-release
compare), and `SHA256SUMS` on a release (the workflow adds it on the next
tag push). Windows installer start and code signing are still untested.
