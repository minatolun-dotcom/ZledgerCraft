# ZledgerCraft 2.15.0 Release Notes

Date: 31 December 2026

## What is new

Release 2.15.0 closes the open items from the 30 December UI audit
(`docs/UI_AUDIT_2026-12-30.md`). Most audit findings were already fixed in
earlier passes. This release fixes the two that were still open.

- **Menu rows work with Tab.** Every menu list (Gateway, Vouchers, Reports,
  Payroll, Masters) is now a list box. Tab moves through the rows. Focus
  selects the row. Enter or Space opens it. A teal outline shows the focused
  row. Arrow keys, letter keys and double-click work as before.
- **Loading shows a small ring.** A wait now shows a moving ring beside the
  loading text. The text is in a live region, so a screen reader reads it.
  This covers app start, Day Book, report views, voucher forms, orders,
  manufacturing, masters preview and the import preview.

## Checked in the code (already done before 2.15.0)

- Number table headers align right with their numbers.
- The selected menu row scrolls into view.
- Sign In form width is 520px.
- Company Select has New Company, Load Sample, Open and Delete buttons.
- Ledgers and Stock Items have a New button beside Import CSV.
- Sign In hint labels match the buttons. The roles box shows on first run
  only.
- Shared modal: dialog role, focus trap, focus return, Esc close.
- Banner has a close mark and a live region.
- Report menu has group headings and a filter box (Ctrl+K).
- Dates show one visible format beside the native date input.

## Checks

- `npm run build`: passed.
- `cargo test`: passed (no backend change in this release).
- No backend or database change. Old databases open as before.

## Not in 2.15.0

- The Windows installer is not code-signed yet. SignPath Foundation approval
  is pending.
