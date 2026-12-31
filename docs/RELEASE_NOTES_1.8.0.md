# ZledgerCraft 1.8.0 Release Notes

Release date: 29 December 2026

## Highlights

- **New UI: Bazaar Bold.** The navy Tally-like theme is replaced across the whole app with an Indian block-print look: cream paper, peacock teal, marigold, vermilion, chunky ink borders, flat offset shadows and folder tabs.
- **New app shell:** block-print top strip, Z brand tile, company chip, date and financial year, plus clickable Gateway, Vouchers, Reports, Payroll and Masters tabs and a Change company button.
- **Every existing screen restyled:** company selection, Gateway, Masters, all voucher forms, Day Book, every report, payroll screens, payslips, invoices, statements and print views now share the same Bazaar Bold components.
- **Motion:** short screen, modal, banner and lookup entrances plus button and tab press feedback, using only transform and opacity with reduced-motion support.
- **Design locked:** `docs/UI_DESIGN_BAZAAR_BOLD.md` now holds the tokens, components, motion rules and a checklist. Every future phase must follow it.

## Notes

- No accounting, payroll or database rules changed. Data and reports are the same as 1.7.0.
- The design system uses local fonts already present on the system: Georgia, Adwaita Sans and Maple Mono with fallbacks.
- Print views keep a clean black-on-white A4 layout.
- The chosen mockup remains at `design-samples/04-bazaar-bold.html` for reference.

## Upgrade

Open the app normally. No database migration is needed.
