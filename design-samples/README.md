# ZledgerCraft UI design directions (1.8.0)

Five standalone mockups for the UI redesign. Same books, same screen size (1440×900), same sample data for Acme Traders, FY 2026-27.

**Chosen and locked: 04 Bazaar Bold.** The app now follows this direction on every screen. See `docs/UI_DESIGN_BAZAAR_BOLD.md`.

Open `index.html` in a browser to compare all five, or open any mockup file directly.

| # | Direction | Feel | Palette | Type | Signature | File |
|---|-----------|------|---------|------|-----------|------|
| 01 | **Khata Press** (recommendation) | Traditional Indian ledger book | Ivory, oxblood, bottle green, brass | Georgia + Cantarell | Ruled ledger, red margin, "Balanced" rubber stamp, file index tabs | `01-khata-press.html` |
| 02 | **Night Audit** | Dark control desk for long sessions | Graphite, amber, mint | Maple Mono + Cantarell | Balance beam fulcrum between debit and credit | `02-night-audit.html` |
| 03 | **Cedar & Ink** | Calm, airy studio | Limestone, deep pine, terracotta, sage | Georgia + Cantarell | Stitched-sidebar seal: "Books in order" | `03-cedar-ink.html` |
| 04 | **Bazaar Bold** | Indian block-print shop sign | Cream, peacock teal, marigold, vermilion | Georgia + Adwaita Sans | Block-print border, chunky folder tabs, cut-corner panels | `04-bazaar-bold.html` |
| 05 | **Drafting Table** | Working drawing on a drafting board | Cool paper, ink, cobalt, rust | Cantarell + Maple Mono | Ruler edge, dimension line, title block, quick voucher form | `05-drafting-table.html` |

Screenshots: `screens/01-khata-press.png` through `screens/05-drafting-table.png`.
Gallery: `index.html` (also rendered at `screens/gallery.png`).

## Notes

- Every mockup uses `:root` tokens for colour and type, a visible keyboard focus style, no gradients/glows/emoji icons, and simple sentence-case labels.
- Early lead recommendation was Khata Press. The user chose **04 Bazaar Bold**, now locked for the app.
- 1.8.0 replaced `src/theme.css` and the app shell with the Bazaar Bold tokens and signature. This folder stays as design reference.
