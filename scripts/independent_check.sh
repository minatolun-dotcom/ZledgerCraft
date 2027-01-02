#!/usr/bin/env bash
# Fresh release check for ZledgerCraft 2.28.0.
# Runs the Rust tests, the frontend typecheck/build, and checks the AppImage.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APPIMAGE="$ROOT/ZledgerCraft_2.28.0_amd64.AppImage"

echo "== Rust tests =="
(cd "$ROOT/src-tauri" && cargo test)

echo "== Frontend typecheck and build =="
(cd "$ROOT" && npm run build)

echo "== AppImage =="
if [ ! -f "$APPIMAGE" ]; then
  echo "FAIL: missing $APPIMAGE" >&2
  exit 1
fi
ls -lh "$APPIMAGE"
sha256sum "$APPIMAGE"

echo "== Release files =="
for f in README.md docs/WINDOWS_BUILD.md docs/RELEASE_NOTES_2.28.0.md docs/RELEASE_NOTES_2.27.0.md docs/RELEASE_NOTES_2.26.0.md docs/RELEASE_NOTES_2.25.0.md docs/RELEASE_NOTES_2.24.0.md docs/RELEASE_NOTES_2.23.0.md docs/RELEASE_NOTES_2.22.0.md docs/RELEASE_NOTES_2.21.0.md docs/RELEASE_NOTES_2.20.0.md docs/RELEASE_NOTES_2.19.0.md docs/RELEASE_NOTES_2.18.0.md docs/RELEASE_NOTES_2.17.0.md docs/UI_DESIGN_BAZAAR_BOLD.md docs/superpowers/plans/2026-12-29-phase-12-overdue-interest.md docs/superpowers/plans/2026-12-29-phase-13-interest-grace-import.md docs/superpowers/plans/2026-12-29-phase-14-post-interest.md docs/superpowers/plans/2026-12-29-phase-15-import-update.md docs/superpowers/plans/2026-12-29-phase-16-expired-batch-warning.md docs/superpowers/plans/2026-12-29-phase-17-more-expired-batch-warnings.md docs/superpowers/plans/2026-12-29-phase-18-remaining-expired-batch-warnings.md docs/superpowers/plans/2026-12-29-phase-19-in-app-confirm-dialogs.md docs/superpowers/plans/2026-12-29-phase-20-expired-batch-warnings-stock-manufacturing.md docs/superpowers/plans/2026-12-29-phase-21-batch-wise-switch-safety.md docs/superpowers/plans/2026-12-29-phase-22-unit-change-safety.md docs/superpowers/plans/2026-12-29-phase-23-opening-stock-safety.md docs/superpowers/plans/2026-12-31-phase-24-keyboard-access-and-loading.md docs/superpowers/plans/2026-12-31-phase-25-stock-journal-reclassification.md docs/superpowers/plans/2026-12-31-phase-26-manual-bank-match.md docs/superpowers/plans/2026-12-31-phase-27-excel-import.md docs/superpowers/plans/2026-12-31-phase-28-scheduled-backup-and-recovery.md docs/superpowers/plans/2026-12-31-phase-29-lan-sharing.md docs/superpowers/plans/2027-01-01-phase-30-github-release-updates.md docs/superpowers/plans/2027-01-01-phase-31-update-gaps.md docs/superpowers/plans/2027-01-01-phase-32-update-extras.md docs/superpowers/plans/2027-01-01-phase-33-export-and-login-limit.md docs/superpowers/plans/2027-01-01-phase-34-saved-pdf.md docs/superpowers/plans/2027-01-01-phase-35-lan-clients.md docs/superpowers/plans/2027-01-01-phase-36-ofx-qif-cheque.md docs/superpowers/plans/2027-01-02-phase-37-gst-payroll-merge.md; do
  if [ ! -f "$ROOT/$f" ]; then
    echo "FAIL: missing $f" >&2
    exit 1
  fi
done

echo "OK: tests, frontend build, AppImage and docs are present."
