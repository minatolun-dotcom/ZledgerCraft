# Phase 24 (2.15.0): Menu Keyboard Access and Loading Ring — Task Plan

Date: 31 December 2026

## Goal

Close the two open items from `docs/UI_AUDIT_2026-12-30.md`: menu rows were
not reachable with Tab (U4), and loading states were plain text only (U11).

## Small choices

- **Menu rows:** every `ul.menu` that holds selectable rows gets
  `role="listbox"` and a label. Each row gets `role="option"`,
  `aria-selected`, `tabIndex={0}`, `onFocus` sets the selection, and Space
  opens the row (same action as double-click). Enter keeps using the screen's
  global key handler. Group headings and the empty message are
  `role="presentation"`. A `:focus-visible` outline in peacock shows focus.
- **Loading:** one shared `Loading` component in `components.tsx` shows the
  text plus a small spinning ring inside `role="status"`.
- **No backend or database change.**

## Tasks

- [x] `components.tsx`: `Loading` component.
- [x] `theme.css`: focus outline for menu options, `.spinner` and `spin`.
- [x] Menus in `Gateway.tsx`, `Vouchers.tsx`, `Reports.tsx`, `Payroll.tsx`
  (two menus), `Masters.tsx`: listbox/option roles, Tab focus, Space key.
- [x] Replace loading text with `Loading` in `App.tsx`, `DayBook.tsx`,
  `Masters.tsx`, `Reports.tsx`, `Vouchers.tsx`, `Phase6.tsx`.
- [x] Version 2.15.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.15.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.15.0.
- [x] `npm run build` passed.
- [x] `cargo test`: passed (no backend change in this release).
- [x] `scripts/independent_check.sh`, AppImage build and UI smoke test: run at
  the release step for the phase series.

## Smoke test (2.19.0 AppImage, 31 December 2026)

- In the AppImage window (915x1048 on this machine: the desktop tiles the
  app in the same column as the terminal; redraw was slow), Tab moved focus
  through the Gateway menu rows one by one. A dark outline showed on the
  focused row. Space opened the focused row (the Vouchers menu opened). A
  window at the 1280x820 default size was not viewed; the desktop tiling
  ignores the app's window size requests.
- The app start screen showed `Loading ZledgerCraft...` with the small
  moving ring before the Sign In screen.

## Not in this phase

- Table rows are still not Tab-focusable. Tables keep their row buttons.
- The hint bar still says "Esc Cancel" while a lookup list is open.
- No change to theme colors, spacing or layout.
