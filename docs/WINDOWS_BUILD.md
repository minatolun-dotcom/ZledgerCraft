# Building ZledgerCraft on Windows

You can build the Windows installer on GitHub's Windows build machines. You do
not need a Windows PC. See "Build on GitHub Actions" first.

The local steps are for a Windows 10/11 x64 host.

## Build releases on GitHub Actions

A workflow is in `.github/workflows/build-windows.yml` (named
**Build releases**). It builds two files on GitHub machines:

- Windows NSIS installer (`ZledgerCraft-windows-installer` artifact).
- Linux AppImage (`ZledgerCraft-linux-appimage` artifact).

To start it, open the repository on GitHub, click **Actions**, select
**Build releases**, then click **Run workflow**. A push of a `v*` tag also
starts it. Wait 5 to 15 minutes, open the run, and download the artifacts.

Notes:
- Public repositories use GitHub Actions for free. Private repositories have
  a free monthly minute limit.
- The first run downloads NSIS, the WebView2 bootstrapper and the AppImage
  tools.
- The installer is **not code-signed**. Windows SmartScreen can show a
  "Windows protected your PC" warning. Click **More info**, then
  **Run anyway**. Signing needs a paid certificate.
- First full run (2026-12-31): both jobs passed. The files were downloaded
  and checked as a valid NSIS installer and AppImage.
- Keep `.env` out of Git. `.gitignore` already leaves it out.

## Local build steps

1. Install the prerequisites:
   - Rust (MSVC toolchain): https://rustup.rs
   - Node.js 20 or newer and npm: https://nodejs.org
   - Visual Studio Build Tools with the "Desktop development with C++" workload
   - WebView2 Runtime (included in current Windows 10/11)
2. Open a terminal in the `ZledgerCraft` project folder.
3. Install frontend packages:
   ```powershell
   npm install
   ```
4. Run the checks:
   ```powershell
   cd src-tauri
   cargo test
   cd ..
   npm run build
   ```
5. Build the Windows installer (NSIS is the primary target):
   ```powershell
   npm run tauri build -- --bundles nsis
   ```
   The installer is written under `src-tauri\target\release\bundle\nsis\`.
   If NSIS fails, try the MSI target instead:
   ```powershell
   npm run tauri build -- --bundles msi
   ```
6. Start the installer and test:
   - First run shows **Create Owner Account**. Create the owner, then create
     or load the sample company.
   - Add a sale, a purchase, a credit note, then check Day Book, GST Summary
     and Backup & Data.
   - Add an operator and a viewer in **Users & Settings** (Gateway key `U`).
     Check that the viewer cannot save a voucher and the operator cannot
     restore a backup.
   - Close the app and check that an auto backup `ZledgerCraft-auto-*.db`
     is written under `backups`.

Notes:
- The Tauri bundle config in `tauri.conf.json` keeps `appimage` as the Linux
  target. Pass `--bundles nsis` or `--bundles msi` on Windows as shown above.
- Data is stored in the Tauri app data folder (normally
  `%APPDATA%\com.zledgercraft.app\zledgercraft.db`). Backups go in its
  `backups` subfolder.
- The SQLite library is bundled; no separate database install is needed.
- Passwords are hashed with SHA-256 (the `sha2` crate). No extra system
  library is needed.
- The update check opens the update page with `cmd /C start`. No network
  call is made by the app itself.
- If the build fails, install the WebView2 development files or use the
  `--bundles msi` target instead.
