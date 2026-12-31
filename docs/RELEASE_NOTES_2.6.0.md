# ZledgerCraft 2.6.0 Release Notes

Date: 29 December 2026

Phase 15: CSV import can update existing ledgers and stock items.

## What is new

- **Update existing masters checkbox** in the CSV import modal (Masters >
  Ledgers or Stock Items > Import CSV). It is off by default. With it off,
  rows with an existing name are errors, the same as before.
- **With it on**, a row whose name matches an existing ledger or stock item
  in the same company (ignoring case) updates that record instead of failing.
  Other rows create new masters as before.
- **Preview plan:** each row has an **Action** column (New, Update or Error).
  The preview shows New and Update counts. Ticking or unticking the checkbox
  reloads the preview for the chosen file.
- **What is updated:** all CSV columns replace the stored values. The stored
  name is kept; the CSV name is used only to find the record. A stock item
  update keeps its Batch-wise stock flag and Reorder level, because those are
  not CSV columns.
- **All-or-nothing stays:** one bad row blocks the whole file and changes
  nothing. Updated masters write `update` audit rows. The import audit row
  shows `(X new, Y updated)` when any row updated.
- **Message:** after import the app says, for example, `Imported 2 ledger(s)
  (1 new, 1 updated).`

## Checks

- `cargo test`: 59 passed (new update import test).
- `npm run build`: passed.
- `scripts/independent_check.sh`: passed.
- Real AppImage window checked; see final report for what was viewed and
  what was not.
- AppImage: `ZledgerCraft_2.6.0_amd64.AppImage`.

## Not in 2.6.0

Delete or rename a master from CSV, partial field updates (an empty cell still
clears that value), Excel (`.xlsx`) import, Tally XML import.
