# ZledgerCraft UI Design System: Bazaar Bold

Date: 29 December 2026
Status: **Locked** for all screens, all existing phases and every future phase.

Bazaar Bold was chosen on 29 December 2026 from five design directions. It replaces the old navy Tally-like theme. Do not bring back the navy theme on any old or new screen.

Source mockup: `design-samples/04-bazaar-bold.html`
Gallery: `design-samples/index.html`

## 1. The world

ZledgerCraft looks like a bright Indian shop sign and a block-printed ledger cover. Cream paper, peacock teal, marigold and vermilion sit inside chunky ink borders with flat, offset block shadows. Folder tabs feel like a physical book. Numbers are bold and confident. The tone is warm, direct and practical, not corporate and not glossy.

The design has four signature pieces. Keep them on every screen:

1. **Block-print strip** at the very top: teal strip with repeating marigold and vermilion blocks.
2. **Marigold folder tabs** under the header for Gateway, Vouchers, Reports, Payroll and Masters.
3. **Peacock title panels** with a marigold cut corner and block shadow.
4. **Paper panels and tables** with 2px ink borders, 4–6px offset ink shadows, marigold table headers and selected rows.

## 2. Tokens

All colours and type live in `src/theme.css` under `:root`. Use tokens only. Do not hard-code new hex values in screen files.

| Token | Value | Use |
|-------|-------|-----|
| `--cream` | `#f7efdc` | App background |
| `--cream-deep` | `#eee2c8` | Totals, quiet fills |
| `--paper` | `#fffaf0` | Panels, tables, forms, inputs |
| `--ink` | `#191510` | Text, borders, block shadows |
| `--ink-soft` | `#5a4e3d` | Secondary text |
| `--peacock` | `#0e4b4b` | Title panels, brand mark, active accents |
| `--peacock-deep` | `#0a3838` | Deeper teal states |
| `--marigold` | `#f0b21e` | Tabs, table headers, selection, primary buttons |
| `--marigold-deep` | `#d99a0c` | Primary button hover |
| `--marigold-soft` | `#f9e8bd` | Row hover, menu hover |
| `--vermilion` | `#d2492b` | Print block, danger accent |
| `--vermilion-deep` | `#a9341c` | Danger button, error banner, negative text |

Compatibility aliases (`--yellow`, `--cyan`, `--red`, `--green`, `--navy*`) map to the Bazaar Bold palette. New code must use the core tokens above.

Type:
- Display: `Georgia, "Liberation Serif", "DejaVu Serif", serif` for page titles, panel headings and document titles.
- Body: `"Adwaita Sans", Cantarell, "DejaVu Sans", Arial, sans-serif` for all UI text and figures.
- Mono: `"Maple Mono", "JetBrains Mono", "DejaVu Sans Mono", monospace` for keycaps, voucher numbers, document labels and code.

## 3. Shell

Every screen inside a company has this structure (`src/components.tsx`, `src/App.tsx`):

1. `.block-strip`
2. `.topbar`: Z brand tile, "ZledgerCraft" wordmark, "Books of <company>" line, company chip with GSTIN/state, date and financial year.
3. `.tab-row`: Gateway (G), Vouchers (V), Reports (R), Payroll (P), Masters (M), and "Change company" at the right. The active tab is marigold with an offset ink shadow.
4. `.screen`: peacock `.titlebar` with marigold cut corner, scrollable `.content`, and `.hints` key bar at the bottom.
5. Fixed overlays: `.banner` for messages, `.modal-back` / `.modal` for dialogs, `.combo .drop` for lookup lists.

Company selection, Create Owner Account and Sign In have no tab row. Signed-in screens show a paper user chip with the user name, role and a Lock button at the right of the top bar. Print views keep the shell on screen and hide it with `.no-print` in print CSS.

## 4. Components

- **Panels:** `.panel` = paper, 2px ink border, `5px 5px 0 var(--ink)` shadow, serif heading with a small marigold block mark.
- **Hover and selected must look different:** hover is always the pale `--marigold-soft` wash (`#f9e8bd`). Selected is full `--marigold` (`#f0b21e`) with an ink border or shadow, bold text and, in menus and tabs, an inverted keycap or raised tab. Never use full marigold for hover.
- **Menus:** `.menu li` rows with mono keycap. Selected row = marigold fill, ink border, `3px 3px 0` shadow, keycap inverted. Hover on other rows = marigold-soft wash.
- **Tables:** always inside `.table-wrap`; marigold `th` with ink underline, alternating warm rows. Hover = marigold-soft wash. Selected row = marigold with a 5px peacock inset marker; it stays selected while hovered. Totals use a double ink bottom rule.
- **Tabs:** active tab = marigold with ink border and raised shadow. Hover on an inactive tab = marigold-soft and a 1px lift.
- **Forms:** `.form` is a paper panel with `6px 6px 0` ink shadow. Inputs are paper with 2px ink border, square corners, peacock focus ring and marigold focus shadow. Labels are peacock except in dense `.doc-head` strips.
- **Buttons:** paper with 2px ink border and 2px offset shadow. Primary = marigold. Danger = deep vermilion with paper text. Press moves the button 2px into its shadow.
- **Messages:** `.state-msg` is a dashed ink note on paper. `.banner.info` is peacock; `.banner.error` is deep vermilion.
- **Print views:** `.invoice-print` keeps paper, ink rules, marigold table header on screen, and switches to clean black/white A4 print.

## 5. Motion

Motion supports the block-print world. Keep it short and physical.

- Screen entry: 240ms rise and fade (`transform` + `opacity`).
- Banner: 250ms drop-in from the top.
- Modal: 200ms rise and scale from 0.985; backdrop fades in.
- Lookup dropdown: 140ms drop-in.
- Buttons press into their offset shadow. Tabs lift 1px on hover.
- Only animate `transform` and `opacity`. Never use `transition: all`. Do not animate width, height, top, left, margin or box-shadow.
- Respect `prefers-reduced-motion: reduce`; all animation and transition durations collapse.

## 6. Hard rules for every phase

1. Every new screen must use `Screen` from `src/components.tsx` and the shared classes in `src/theme.css`.
2. Every list, form, modal, report, table and print view must match the Bazaar Bold components above before it ships.
3. Do not invent a second theme, a dark mode based on the old navy palette, or a new accent colour.
4. Use sentence-case labels and short, simple English. Buttons name their action.
5. Keep keyboard-first behaviour: arrow keys, Enter, Esc, Ctrl+S and F4–F9 must keep working.
6. Keep focus visible. Body text and placeholders must stay at 4.5:1 contrast or better.
7. Decorative graphics are flat geometry only: blocks, borders, cut corners, stripes. No gradients, glows, emoji icons or stock illustrations.
8. Every phase ends with a screenshot check of the changed screens and a note of what was and was not viewed.

## 7. New-screen checklist

- [ ] Rendered inside `Screen`, with the global header and folder tabs visible.
- [ ] Uses tokens from `:root`, no raw hex values.
- [ ] Title sits in the peacock `.titlebar`; primary action is marigold.
- [ ] Tables use `.table-wrap` and `.grid`; selected and total rows are styled.
- [ ] Forms use `.form` / `.field` / `.doc-head`; focus states are visible.
- [ ] Empty, loading, error and disabled states are present and readable.
- [ ] Motion uses `transform` and `opacity` only, with reduced-motion support.
- [ ] Print output still hides shell chrome and stays black on white.
- [ ] Checked at 1280×820 and at the 960px minimum window width.
