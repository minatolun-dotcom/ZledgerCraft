# Phase 8b (1.8.0): Bazaar Bold UI Redesign — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks. Mark each checkbox as `[x]` when done.

## Goal

Replace the old navy theme across the whole app with the chosen Bazaar Bold design, add the new header and folder-tab shell, add short block-print motion, and lock the design in docs so every old and future screen follows it.

## Locked direction

- Chosen from five samples: **04 Bazaar Bold** (`design-samples/04-bazaar-bold.html`).
- Cream paper, peacock teal, marigold, vermilion, ink borders, offset block shadows, block-print strip, folder tabs, cut-corner title panels.
- All rules are recorded in `docs/UI_DESIGN_BAZAAR_BOLD.md`.
- No backend or accounting changes.

---

## Task 1: Design system and shell

- [x] Write Bazaar Bold tokens in `src/theme.css`: palette, type stacks, shadows, focus and selection, scrollbars and legacy aliases.
- [x] Restyle shared components: buttons, inputs, selects, comboboxes, menus, panels, tables, forms, document headers, modals, banners, messages, reports, invoice/statement/payslip print views and print media rules.
- [x] Add shell markup in `src/components.tsx`: block-print strip, brand tile, company chip, date/FY block, company selection header and folder tabs for Gateway, Vouchers, Reports, Payroll and Masters, plus Change company.
- [x] Wire folder tabs to app views in `src/App.tsx` and keep `Vouchers` remounting when a voucher type is chosen.
- [x] Check: `npm run build`.

## Task 2: Motion

- [x] Screen entry, banner drop, modal rise, backdrop fade and lookup drop animations.
- [x] Button press into block shadow; tab and menu hover feedback.
- [x] Use only transform and opacity for motion; no `transition: all`.
- [x] Respect `prefers-reduced-motion`.
- [x] Check: rendered screens in browser with sample data at 1280×820.

## Task 3: Visual check of all screen families

- [x] Viewed browser renders with mocked Tauri commands: Company Select, Gateway, Vouchers menu, Sales voucher entry, Masters menu, Reports menu, Payroll menu.
- [x] Viewed list and report renders: Day Book, Ledgers, Trial Balance.
- [x] Fixed issues found in the renders (title spacing, table selection and form control styling).
- [x] AppImage smoke check noted at release.

## Task 4: Lock in docs

- [x] New `docs/UI_DESIGN_BAZAAR_BOLD.md` design system and new-screen checklist.
- [x] Roadmap rules updated: Bazaar Bold is required for every phase; 1.8.0 added as Done.
- [x] Design spec updated with the 1.8.0 UI section.
- [x] README updated for 1.8.0 and Bazaar Bold.
- [x] `design-samples/README.md` marks 04 Bazaar Bold as chosen.

## Task 5: Release

- [x] Version 1.8.0 in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`.
- [x] `docs/RELEASE_NOTES_1.8.0.md`.
- [x] `scripts/independent_check.sh` updated to 1.8.0.
- [x] Build AppImage, copy to project root, print sha256, run `scripts/independent_check.sh`.
- [x] UI smoke notes: what was viewed and what was not viewed.
