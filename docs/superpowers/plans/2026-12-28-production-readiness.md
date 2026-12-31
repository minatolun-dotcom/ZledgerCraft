# ZledgerCraft 1.0 Production Readiness Plan

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks and the fresh verification pass. Steps use checkbox (`- [x]`) syntax.

**Goal:** Make ZledgerCraft 1.0 production-ready on Linux: safe data handling, backup and restore, sales/purchase returns (credit/debit notes) with correct GST and FIFO stock, complete UI and reports, release packaging and independent verification.

**Architecture:** Keep Tauri 2 + React 18 + TypeScript + Rust `rusqlite` (bundled SQLite). Add returns as two voucher types (`sales_return`, `purchase_return`) linked to the original line (`ref_item_id`). Money stays in integer paise. All voucher writes stay inside one SQLite transaction.

**Tech Stack:** Tauri 2, React 18, TypeScript, Vite, Rust, rusqlite (add `backup` feature), SQLite.

**Spec:** `docs/superpowers/specs/2026-12-28-zledgercraft-design.md`

## Global Constraints

- Clean-room: own code and assets only. Never copy TallyPrime code, data or images.
- Money is integer paise. Ledger amounts are signed: positive = debit, negative = credit.
- Every voucher must balance. Every write is logged in `audit_log`.
- Existing databases must migrate in place without losing data. New columns use `ALTER TABLE`; the `vouchers` CHECK constraint is rebuilt only when needed.
- Sales return = Credit Note: Dr Sales + Dr tax, Cr Party; stock comes back at original FIFO cost.
- Purchase return = Debit Note: Dr Party, Cr Purchase + Cr tax; stock goes out at original cost.
- A return must reference the original invoice. Quantity cannot exceed original quantity minus earlier returns. Return date cannot be before the invoice date.
- GST on returns uses the original line's HSN, GST rate and inter-state flag.
- Keep the Tally-style navy UI, menu keys, `Esc` back, `Ctrl+S` save.
- Keep the app version at `1.0.0` for the final build. AppImage output: `ZledgerCraft_1.0.0_amd64.AppImage`.
- Write all user-facing text in short, simple English.

## Out of Scope for 1.0

Payroll, banking, GST portal filing, e-invoice/e-way bill, multi-currency, TDL scripting, multi-user server, Tally XML import/export, Windows installer build. These are post-1.0 items. Windows build steps are documented but not built or verified on this Linux machine.

## Review Focus

- Restore a backup while the database is open: data must match the backup and the app must keep working; a pre-restore safety backup must exist.
- Partial return of one line across several credit notes: cumulative quantity must stop at the invoice quantity, and editing/deleting a return must free quantity again.
- Delete or edit an invoice that has returns: must be blocked with a clear message.
- Old database (version 0.1.0 schema) opened by 1.0: vouchers, entries and items must survive and new return vouchers must save.
- Bad calendar dates and huge amounts: reject with a clear message, never panic or overflow.

## Verification Rule

After each task: run that task's checks, then run an independent fresh verification pass against the plan text only. If the Freebuff subagent runner is available, dispatch a new read-only tester subagent for the task; otherwise write and run a fresh standalone verifier against a temporary database and record that fallback. Fix every failure before moving to the next task.

---

### Task 1: Data Foundation and Input Guards

**Files:**
- Modify: `src-tauri/src/db.rs`
- Modify: `src-tauri/src/core.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- Produces: `db::integrity_check(conn: &Connection) -> Result<(), String>`
- Produces: `core::valid_date(&str) -> bool` rejects impossible calendar dates.
- Produces: voucher item amount overflow returns `Err` with "too large".

- [x] Add `busy_timeout(5s)` and `PRAGMA foreign_keys = ON` in `db::open` and `db::open_in_memory` after `init`. Add `integrity_check` that runs `PRAGMA integrity_check` and returns an error if the result is not `ok`.
- [x] Make `valid_date` check real days per month, including leap years (2024-02-29 valid, 2026-02-29 and 2026-04-31 invalid).
- [x] In invoice item validation, reject a line amount that is not finite or is above `1_000_000_000_000` paise (₹10,000,000,000), and reject a rate above `1_000_000_000_000`.
- [x] Tests: invalid calendar dates rejected; leap day accepted; huge qty/rate rejected; integrity check passes on a fresh DB.
- [x] Check: `cd src-tauri && cargo test`.

### Task 2: Backup, Restore and Database Verification

**Files:**
- Modify: `src-tauri/Cargo.toml` (enable rusqlite `backup` feature)
- Modify: `src-tauri/src/models.rs` (`BackupInfo`, `DbHealth`)
- Modify: `src-tauri/src/core.rs` (backup list/restore/verify helpers)
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- Modify: `src/api.ts`, `src/screens/Gateway.tsx`, `src/theme.css`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- Produces:
  - `core::list_backups(backups_dir: &Path) -> Result<Vec<BackupInfo>, String>`
  - `core::restore_backup(conn: &mut Connection, backup_path: &Path, backups_dir: &Path) -> Result<String, String>` returns the pre-restore safety backup path.
  - `core::export_backup(conn: &Connection, backups_dir: &Path) -> Result<String, String>`
  - `core::verify_database(conn: &Connection) -> Result<DbHealth, String>`
- Commands: `list_backups`, `restore_backup(name)`, `verify_database`.
- `BackupInfo { name, size_bytes, modified }`; `DbHealth { ok, detail, companies, vouchers }`.

- [x] Write failing tests: create company, backup, add second company, restore first backup, second company is gone and tables intact; safety backup exists; invalid file rejected; list shows newest first.
- [x] Implement helpers. Restore must: open backup read-only, check `integrity_check` and required tables (`companies`, `vouchers`, `ledger`s), make a safety backup via `VACUUM INTO`, copy backup into the live connection with `rusqlite::backup::Backup::run_to_completion`, then return safety path.
- [x] Commands use `app_data_dir()/backups`. Restore validates the `name` has no path separators and is a `.db` file inside `backups/`. Never accept a path from the frontend.
- [x] Gateway: item B opens a Backup & Data modal. It lists backups (newest first), supports Backup Now, Verify Database, and Restore for the selected backup after a confirm. Show success and error text in the modal/banner. Keep `B` as shortcut.
- [x] Check: `cargo test`, `npm run build`.

### Task 3: Return Vouchers Backend and FIFO Costing

**Files:**
- Modify: `src-tauri/src/db.rs`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/core.rs`
- Modify: `src-tauri/src/reports.rs` (`value_item`)
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- Voucher types add `sales_return` (Credit Note) and `purchase_return` (Debit Note).
- `vouchers.ref_voucher_id INTEGER NULL REFERENCES vouchers(id)`; `voucher_items.ref_item_id INTEGER NULL REFERENCES voucher_items(id)`.
- `VoucherInput`: add `ref_voucher_id: Option<i64>`; `ItemInput`: add `ref_item_id: Option<i64>`.
- `VoucherDetail`: add `ref_voucher_id`, `ref_voucher_no`, `ref_voucher_type`.
- `VoucherItemView`: add `ref_item_id`.
- `core::return_source(conn, voucher_id, exclude_voucher_id: Option<i64>) -> Result<ReturnSource, String>`
- `core::list_invoice_options(conn, company_id, kind: "sales"|"purchase") -> Result<Vec<InvoiceOption>, String>`
- `ReturnSource { voucher_id, voucher_type, voucher_no, date, party_ledger_id, party_name, item_ledger_id, item_ledger_name, is_interstate, items: Vec<ReturnableItem> }`
- `ReturnableItem { voucher_item_id, item_id, item_name, unit_name, unit_decimals, hsn, gst_rate, rate, amount, sold_qty, returned_qty, returnable_qty }`
- `InvoiceOption { id, voucher_no, date, party_name, total }`

- [x] Migration: if `vouchers` table SQL lacks `sales_return`, set `PRAGMA foreign_keys=OFF`, `PRAGMA legacy_alter_table=ON`, rename old table, create the new `vouchers` table with the new CHECK and `ref_voucher_id`, copy all rows, drop the old table, restore pragmas. Add `ref_voucher_id` and `voucher_items.ref_item_id` to `MIGRATIONS`.
- [x] Return validation: require `ref_voucher_id` of the right original type and same company; same party and item ledger; each item requires `ref_item_id` from that original; no duplicate `ref_item_id` in one return; qty > 0 and <= original qty minus earlier returns (excluding the voucher being edited); return date >= original date; force original rate, HSN, GST rate and original inter-state flag. Build entries that exactly reverse the original invoice direction.
- [x] Block edits to an invoice that has returns. Block deleting an invoice that has returns. Block changing the reference invoice on an existing return. Allow returning less than the full quantity, across several returns.
- [x] Update `get_voucher` to return reference info and item reference ids. Update `voucher_type_title`: `sales_return` → "Credit Note", `purchase_return` → "Debit Note".
- [x] FIFO: purchase adds a layer tagged with the original voucher item id; sale consumes oldest layers and records the cost chunks it used for that sale line; sales return restores the remaining cost chunks of the original sale line (LIFO of chunks) and adds to inwards; purchase return removes from the original purchase layer first, else FIFO, else a short layer at the original purchase rate; negative stock is valued at the last purchase rate as a negative layer. Closing value is the sum of all layers.
- [x] Tests: intra-state sale + partial credit note (stock, GST, entries, P&L, balance sheet, FIFO value); second credit note stopping at sold quantity; excess return rejected; wrong party/ref/type rejected; date before invoice rejected; editing and deleting a return releases quantity; invoice edit/delete blocked while returns exist; inter-state purchase return with IGST; migration from the old vouchers schema preserves rows and accepts returns.
- [x] Check: `cargo test`.

### Task 4: Return-Aware Reports and Return Data Commands

**Files:**
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/reports.rs`
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- Modify: `src/api.ts` (types only in this task)
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `GstSummary` adds `outward_returns: GstBracket`, `inward_returns: GstBracket`. Outward/inward brackets and rate rows are net of returns. Net tax is computed from the net brackets.
- `GstKind = "sales" | "purchase" | "credit_note" | "debit_note"`.
- `gst_register` accepts credit_note/debit_note and returns their rows. `hsn_summary` for sales nets sales returns; for purchase nets purchase returns.
- Commands: `return_source(voucher_id, exclude_voucher_id)`, `list_invoice_options(company_id, kind)`.

- [x] Write failing tests: credit note reduces GST summary outward, adds to outward_returns, appears in credit_note register, reduces HSN sales; debit note reduces inward; P&L sales/purchases net of returns; TB and BS tally; return_source remaining qty decreases after a return.
- [x] Implement report changes and commands, register them in `lib.rs`.
- [x] Check: `cargo test`.

### Task 5: Returns Frontend and Reports UI

**Files:**
- Modify: `src/api.ts`
- Modify: `src/screens/Vouchers.tsx`
- Modify: `src/screens/Gateway.tsx`
- Modify: `src/screens/DayBook.tsx`
- Modify: `src/screens/Reports.tsx`
- Modify: `src/theme.css`

**Interfaces:**
- Vouchers menu adds `Alt+F8` Credit Note and `Alt+F9` Debit Note; Gateway supports the same keys.
- Voucher entry for returns: pick original invoice, auto-fill party and ledger (read-only), show returnable lines with qty inputs, fixed rate, GST preview, save as return. Alter return loads its reference and quantities. Only qty > 0 lines are sent.
- Day Book detail shows `Against: Sales #n` (or Purchase) for returns.
- Reports: GST Summary shows credit/debit note totals and net figures; menu adds Credit Note Register and Debit Note Register; HSN Summary remains net.

- [x] Update api types and functions (`returnSource`, `listInvoiceOptions`, `VoucherInput.ref_voucher_id`, item `ref_item_id`, `voucherTitle`).
- [x] Implement return entry in `Vouchers.tsx` (shared invoice path for sales/purchase, separate return path; validate qty <= returnable).
- [x] Add menu items, Gateway hints/keys, DayBook reference line, Reports credit/debit registers, GST summary return chips.
- [x] Check: `npm run build`.
- [x] UI check: run the extracted AppImage on display `:1`, load the sample company, create a credit note against the demo sale, verify the Day Book detail and GST Summary/Credit Note Register screens by screenshot. Record what was and was not viewed.

### Task 6: Release Hardening, Docs and Final Verification

**Files:**
- Modify: `src-tauri/tauri.conf.json` (CSP, version)
- Modify: `package.json`, `src-tauri/Cargo.toml` (version 1.0.0)
- Modify: `README.md`, `docs/superpowers/specs/2026-12-28-zledgercraft-design.md`
- Create: `docs/WINDOWS_BUILD.md`, `docs/RELEASE_NOTES_1.0.0.md`, `scripts/independent_check.sh`
- Output: `ZledgerCraft_1.0.0_amd64.AppImage`

- [x] Set a production CSP (`default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`); check the app still starts and renders.
- [x] Bump version to `1.0.0` in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`. Update README with returns, backup/restore, scope, and known limits. Update design doc with returns and data safety.
- [x] Add `docs/WINDOWS_BUILD.md` (untested steps for a Windows host) and release notes. Add `scripts/independent_check.sh` that runs `cargo test`, `npm run build`, and checks the AppImage exists with its sha256.
- [x] Run full `cargo test` and `npm run build`; build AppImage; copy to `ZledgerCraft/ZledgerCraft_1.0.0_amd64.AppImage`; print sha256.
- [x] Final fresh verification pass: run the independent check, launch the AppImage, load the demo company, exercise Day Book, GST Summary, Credit Note entry, Backup & Data modal, and record results and gaps.
- [x] Check: all commands exit 0.
