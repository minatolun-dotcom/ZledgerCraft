# Phase 15 (2.6.0): CSV Import Update Existing Masters — Task Plan

Date: 29 December 2026

> **For agentic workers:** Follow the tasks in order. Every UI task follows
> `docs/UI_DESIGN_BAZAAR_BOLD.md` and its new-screen checklist.

## Goal

Close a limit left since 1.3.0: CSV import creates new ledgers and stock items
only. A row whose name already exists is an error. Now the import preview has
an **Update existing masters** checkbox. When it is on, a row whose name
matches an existing ledger or stock item updates that record instead of
failing.

## Small choices (to keep 2.6.0 small)

- **Default stays the same:** the checkbox is off by default. With it off, an
  existing name is still an error. Old import files and old behaviour do not
  change.
- **Preview shows the plan:** each preview row carries `action`: `create`,
  `update` or `error`. The modal shows an **Action** column (New / Update /
  Error) and counts for New and Update. Changing the checkbox reloads the
  preview for the chosen file.
- **Match by name:** names match ignoring case inside the same company. The
  stored name is kept (the CSV name only finds the record). All other CSV
  columns replace the stored values. A ledger update keeps no hidden fields
  because all ledger CSV columns are present.
- **Stock item extras:** `track_batches` and `reorder_level` are not CSV
  columns, so an update keeps their stored values.
- **All-or-nothing:** the whole file still runs in one transaction. One bad
  row writes nothing. A failed row leaves the existing records unchanged.
- **Audit:** an updated ledger writes `update ledger Ledger 'Name'`; an
  updated stock item writes `update stock_item Stock item 'Name'`. The import
  audit row adds `(X new, Y updated)` when any row updated.
- **API:** `preview_import_csv` and `import_csv` take `update_existing`.
  `ImportRow.action`, `ImportPreview.create_count`, `ImportPreview.update_count`,
  `ImportResult.created` and `ImportResult.updated` are new. `imported` stays
  the total.

**Not in 2.6.0:** delete or rename a master from CSV, partial field updates
(empty cell clears the value as before), Excel or Tally XML import.

---

## Task 1: Backend and tests

- [x] `models.rs`: `ImportRow.action`, `ImportPreview.create_count` and
  `update_count`, `ImportResult.created` and `updated`.
- [x] `core.rs`: `resolve_ledger_row` and `resolve_stock_item_row` take
  `update_existing`; match the stored record by name, keep the stored name and
  stock item batch/reorder fields, validate with the existing record id;
  `validate_import_rows` sets the row action; `preview_import` returns counts;
  `import_masters` updates matching records in the same transaction and audits
  them.
- [x] `commands.rs`: `preview_import_csv` and `import_csv` take
  `update_existing`.
- [x] Tests: new `csv_import_updates_existing_ledgers_and_items` (off = error,
  on = update/create counts, ledger values replaced and name kept, stock item
  values replaced with batches and reorder level kept, audit, all-or-nothing
  on a bad row). Old tests call with `update_existing = false`.
- [x] Check: `cargo test` (59 passed).

## Task 2: Frontend

- [x] `api.ts`: import types and `previewImportCsv` / `importCsv` pass
  `update_existing`.
- [x] `Masters.tsx` Import modal: **Update existing masters** checkbox,
  preview reload on toggle, **Action** column, New/Update counts, result
  message shows new and updated counts. Bazaar Bold styles unchanged.
- [x] Check: `npx tsc --noEmit` and `npm run build`.

## Task 3: Real window check and release

- [x] Real AppImage check: sample company, put a CSV in the imports folder
  with one existing ledger (Ramesh Traders) and one new ledger, open Masters >
  Ledgers > Import CSV, view preview with checkbox off (Update row is an
  error), turn it on (Update row becomes Update), import, check the message,
  the ledger values and the audit row.
- [x] Version 2.6.0 in package files, Cargo files, tauri config.
- [x] Docs: `RELEASE_NOTES_2.6.0.md`, README, roadmap status.
- [x] `scripts/independent_check.sh` updated to 2.6.0.
- [x] Build AppImage, copy to project root, print sha256, run
  `scripts/independent_check.sh`.
