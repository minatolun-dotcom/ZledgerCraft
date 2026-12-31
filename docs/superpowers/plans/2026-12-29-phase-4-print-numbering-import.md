# ZledgerCraft Phase 4 Plan: Print, Numbering and Data Import

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks and the fresh verification pass. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Release ZledgerCraft 1.3.0. Documents become shareable and printable (party statement, receivables summary, Payment/Receipt voucher print), voucher numbers get an optional prefix and manual number, and ledgers and stock items can be imported from CSV. Close two small 1.1.0 report gaps: HSN Credit Note and Debit Note views, and a negative stock mark in Stock Summary.

**Architecture:** Keep Tauri 2 + React 18 + TypeScript + Rust `rusqlite` (bundled SQLite). Add one new table (`voucher_prefixes`) in `SCHEMA`; old databases get it on open with no data loss. `VoucherDetail` gains `voucher_prefix`; `VoucherInput` gains optional `voucher_no`. CSV import reads files from the app data `imports/` folder, validates every row before writing, and writes all rows in one transaction. All money stays integer paise.

**Tech Stack:** Tauri 2, React 18, TypeScript, Vite, Rust, rusqlite, SQLite.

**Spec:** `docs/superpowers/specs/2026-12-28-zledgercraft-design.md` (base rules); this plan adds the 1.3.0 rules. Roadmap: `docs/superpowers/plans/2026-12-29-roadmap.md` (Phase 4).

## Global Constraints

- Clean-room: own code and assets only. Never copy TallyPrime code, data or images.
- Money is integer paise. Ledger amounts are signed: positive = debit, negative = credit.
- Every voucher must balance. Every write, including prefix change, manual-number create and CSV import, is logged in `audit_log`.
- Existing databases migrate in place without losing data.
- Keep the Tally-style navy UI, menu keys, `Esc` back, `Ctrl+S` save.
- Write all user-facing text in short, simple English.
- Keep version `1.3.0` for the final build. AppImage output: `ZledgerCraft_1.3.0_amd64.AppImage`.
- 1.2.0 behavior must not regress: returns, FIFO, GST netting, bill allocations, lock date, CSV export, invoice print, instrument details, bank reconciliation, backup/restore, data guards.

## Out of Scope for 1.3.0

Tally XML import, Excel (`.xlsx`) import, a custom print format editor, cheque printing, bank statement import, discounts, freight, batches, cost centres, payroll, GST portal filing, e-invoice / e-way bill, multi-user login, Windows build. These stay in later phases of the roadmap.

## Files Touched

- Modify: `src-tauri/src/db.rs`, `models.rs`, `core.rs`, `reports.rs`, `commands.rs`, `lib.rs`, `tests.rs`
- Modify: `src/api.ts`, `src/screens/Masters.tsx`, `Vouchers.tsx`, `DayBook.tsx`, `Reports.tsx`, `src/theme.css`
- Create: `src/screens/StatementView.tsx`, `src/screens/VoucherPrintView.tsx` (or small print helpers in `InvoiceView.tsx`)
- Create in Task 8: `docs/RELEASE_NOTES_1.3.0.md`
- Modify in Task 8: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `README.md`, design doc, `scripts/independent_check.sh`

## Review Focus

- Voucher numbering: default stays auto (highest saved number + 1). A manual number is allowed only on create; it must be a whole number greater than zero and not already used for the same company and voucher type. A prefix is display only and never changes the stored number. Editing a voucher never changes its number.
- Party statement: opening balance + rows + closing balance must equal the Ledger report for the same ledger and dates. Amount in words uses the closing balance with Dr/Cr.
- Receivables/Payables summary: one line per party; total outstanding and overdue amount equal the sum of the bill rows behind them.
- Voucher print: Payment, Receipt and Contra print shows entries, total, amount in words and the instrument line when saved.
- CSV import: file must live in app data `imports/` and pass the same safe-name rules as CSV export. Header must match. Every row is checked. If any row has an error, nothing is written. A successful import writes all rows and one audit row per imported master.
- HSN Summary: Sales and Purchases stay net of returns. Credit Notes and Debit Notes are separate views with positive figures.
- Stock Summary marks negative closing stock in red in the UI; old totals do not change.

## Verification Rule

After each task: run that task's checks, then run an independent fresh verification pass against the plan text only. If the Freebuff subagent runner is available, dispatch a new read-only tester subagent for the task; otherwise write and run a fresh standalone verifier against a temporary database and record that fallback. Fix every failure before moving to the next task.

---

### Task 1: Voucher Numbering (Backend)

**Files:**
- Modify: `src-tauri/src/db.rs` (`SCHEMA`), `models.rs`, `core.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `SCHEMA` adds table `voucher_prefixes (company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE, voucher_type TEXT NOT NULL, prefix TEXT NOT NULL DEFAULT '', PRIMARY KEY (company_id, voucher_type))`. Created on open for old databases.
- `VoucherPrefix { voucher_type: String, title: String, prefix: String }`.
- `VoucherInput` adds `#[serde(default)] pub voucher_no: Option<i64>`.
- `VoucherDetail` adds `pub voucher_prefix: String`.
- `core::list_voucher_prefixes(conn: &Connection, company_id: i64) -> Result<Vec<VoucherPrefix>, String>`.
- `core::set_voucher_prefix(conn: &mut Connection, company_id: i64, voucher_type: &str, prefix: &str) -> Result<VoucherPrefix, String>`.
- Commands: `list_voucher_prefixes(company_id)`, `set_voucher_prefix(company_id, voucher_type, prefix)`. Add both to `generate_handler!`.

- [x] `normalize_prefix`: trim. Max 10 characters (`"Prefix is too long (max 10 characters)."`). Allowed characters: ASCII letters, digits, `-`, `_`, `/` (`"Prefix can use only letters, digits, - _ and /."`). Empty clears the prefix.
- [x] `list_voucher_prefixes`: validate company (`"Company not found."`); return one row per `VOUCHER_TYPES` in order with `title = voucher_type_title(type)` and stored prefix or `""`.
- [x] `set_voucher_prefix`: validate type (`"Unknown voucher type."`), company, and prefix. Store or clear the row. Audit: action `"update"`, entity `"voucher_prefix"`, entity_id `None`, detail `"<Title> prefix '<prefix>'"` or `"<Title> prefix cleared"`.
- [x] `create_voucher`: when `input.voucher_no` is `Some(n)`: must be `> 0` (`"Voucher number must be greater than zero."`), at most `1_000_000_000` (`"Voucher number is too large."`), and not used for the same company and type (`"Voucher number <n> already exists for <Title>. Enter another number."`). When `None`, use highest saved number + 1. Check inside the transaction.
- [x] `update_voucher`: never changes `voucher_no` (ignore `input.voucher_no`).
- [x] `get_voucher`: return `voucher_prefix` from `voucher_prefixes` (empty when none).
- [x] Tests:
  - New company lists 8 voucher types with empty prefix.
  - Set prefix `SI/` for sales; list returns it; audit row exists. Empty prefix clears. Bad type, too long, bad character rejected with exact errors.
  - Auto numbers: first payment is 1, second is 2. Manual number 5 saves; `get_voucher` returns 5 and prefix `SI/` when set on payment; next auto number is 6.
  - Duplicate manual number rejected with exact error; zero, negative and too-large rejected.
  - Editing a voucher keeps its number.
  - Old database without the new table opens and lists empty prefixes.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

### Task 2: Party Statement and Receivables Summary (Backend)

**Files:**
- Modify: `src-tauri/src/models.rs`, `reports.rs`, `commands.rs`, `lib.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `PartyStatementRow { date: String, voucher_type: String, voucher_no: i64, voucher_id: i64, particulars: String, amount: i64, balance: i64 }`.
- `PartyStatement { ledger_id: i64, ledger_name: String, group_name: String, address: String, gstin: String, state: String, from: String, to: String, opening_balance: i64, closing_balance: i64, rows: Vec<PartyStatementRow> }`.
- `reports::party_statement(conn, company_id: i64, ledger_id: i64, from: &str, to: &str) -> Result<PartyStatement, String>`.
- `OutstandingSummaryRow { party_ledger_id: i64, party_name: String, bills: i64, total_outstanding: i64, overdue_amount: i64 }`.
- `OutstandingSummary { kind: String, as_on: String, rows: Vec<OutstandingSummaryRow>, total_outstanding: i64, total_overdue: i64 }`.
- `reports::outstanding_summary(conn, company_id: i64, as_on: &str, kind: &str) -> Result<OutstandingSummary, String>`.
- Commands: `party_statement(company_id, ledger_id, from, to)`, `outstanding_summary(company_id, as_on, kind)`. Add both to `generate_handler!`.

- [x] `party_statement`: same date validation as `ledger_report` (`"Enter valid From and To dates."`, `"From date must be on or before To date."`); ledger must exist (`"Ledger not found."`) and belong to the company (`"Ledger does not belong to this company."`). Return address, gstin and state.
- [x] Opening = ledger opening balance + all entries before `from`. Rows = entries from `from` to `to` ordered by date, voucher id, entry position. `particulars` = names of the other ledgers in the voucher joined by `", "`; if none, `"<Title> #<no>"`. Running balance after each row. Closing = final running balance.
- [x] `outstanding_summary`: call `outstanding` to validate and get bill rows. Group by party: `bills` = count, `total_outstanding` = sum of `outstanding`, `overdue_amount` = sum of `outstanding` where `overdue_days > 0`. Totals across parties. Keep party order by name.
- [x] Tests:
  - Party with opening 1,000.00 Dr, a sale, a receipt and an expense payment; statement opening, row amounts, running balances and closing equal `ledger_report` for the same period. `particulars` shows the other ledger name (e.g. `Sales` or `Bank`). Address, GSTIN and state are returned.
  - As on with `from` after some entries: opening includes earlier entries.
  - Bad date, bad range, missing ledger, and ledger from another company return the exact errors.
  - Receivables summary: two parties with bills; summary total and overdue amount equal the sums of the outstanding rows and the report total; a bill due today is not overdue; a bill past due date is overdue.
  - Bad kind and bad date return the `outstanding` errors.
- [x] Check: `cargo test`.

### Task 3: Voucher Numbering UI

**Files:**
- Modify: `src/api.ts`, `src/screens/Masters.tsx`, `src/screens/Vouchers.tsx`, `src/screens/DayBook.tsx`

**Interfaces:**
- TS `VoucherPrefix { voucher_type: VoucherType; title: string; prefix: string }`.
- TS `VoucherDetail` adds `voucher_prefix: string`; `VoucherInput` adds `voucher_no?: number | null`.
- `api.listVoucherPrefixes(company_id)`, `api.setVoucherPrefix(company_id, voucher_type, prefix)`.

- [x] Masters menu adds `{ key: "V", label: "Voucher Numbering", desc: "Prefixes for voucher numbers", sub: "numbering" }` and a numbering screen: one row per voucher type with prefix input and Save; reload after save; show a message. Hint: `"Prefix shows before the number, for example SI/1. Numbers stay auto unless you type one on create."` `Esc` back.
- [x] Voucher entry: on create, load the prefix for the type and the next auto number; show `Voucher No.` as an editable whole-number field prefilled with the next number, with the prefix shown before it. On alter, show the saved prefix and number read-only.
- [x] Client check on create: empty means auto (`null`); otherwise whole number 1 to 1,000,000,000 (`"Voucher number must be a whole number greater than zero."`). Send `voucher_no` in `VoucherInput`. Backend duplicate error shows in the form.
- [x] Day Book list and detail modal show `prefix + number` (for example `SI/12`). Voucher form after save notify still shows the number.
- [x] Check: `npm run build`.

### Task 4: Party Statement, Receivables Summary and Voucher Print Views (UI)

**Files:**
- Modify: `src/api.ts`, `src/screens/Reports.tsx`, `src/screens/DayBook.tsx`
- Create: `src/screens/StatementView.tsx`, `src/screens/VoucherPrintView.tsx`

**Interfaces:**
- TS `PartyStatementRow`, `PartyStatement`, `OutstandingSummaryRow`, `OutstandingSummary` match the Rust structs.
- `api.partyStatement(company_id, ledger_id, from, to)`, `api.outstandingSummary(company_id, as_on, kind)`.

- [x] `StatementView`: print layout in the same style as the invoice print view. Company header; title `Party Statement`; period From-To; party name, address, GSTIN, state, group; table `Date | Particulars | Voucher | Debit | Credit | Balance` with Opening Balance row, dated rows, Closing Balance row; closing balance in words with Dr/Cr (`amountInWords`); signature line; Print / PDF button; `Esc` back. Uses `printing-invoice` body class so only the statement prints.
- [x] Ledger report: add `Statement (S)` button and key `S`. Loads `api.partyStatement` for the current ledger, from and to, then shows `StatementView`. `Esc` in the statement returns to the ledger report; `Esc` again returns to Reports.
- [x] Receivables and Payables: add `Summary (S)` toggle and key `S`. Summary view: company header, title `Receivables Summary` or `Payables Summary`, `As on <date>`, table `Party | Bills | Total Outstanding | Overdue Amount`, total row. `Esc` returns to the bill list. Print / PDF prints the summary.
- [x] `VoucherPrintView`: for `payment`, `receipt` and `contra`. Company header; title `Payment Voucher` / `Receipt Voucher` / `Contra Voucher`; number with prefix; date; instrument line when saved (`Instrument: Cheque #123456 dated 29-Dec-2026`, Cash shows `Instrument: Cash`); entries table `Particulars | Debit | Credit` with total row; amount in words; narration; signature line; Print / PDF; `Esc` back. Uses `printing-invoice`.
- [x] Day Book: `P` (and Print button) works for payment, receipt and contra too, opening `VoucherPrintView`. Invoice print for sales, purchase, credit note and debit note stays unchanged.
- [x] Check: `npm run build`.

### Task 5: CSV Import for Ledgers and Stock Items (Backend)

**Files:**
- Modify: `src-tauri/src/models.rs`, `core.rs`, `commands.rs`, `lib.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `ImportFileList { dir: String, files: Vec<String> }`.
- `ImportRow { row_number: i64, values: Vec<String>, errors: Vec<String> }` (`row_number` = file line number, header is line 1).
- `ImportPreview { kind: String, file_name: String, header: Vec<String>, rows: Vec<ImportRow>, valid_count: i64, error_count: i64 }`.
- `ImportResult { kind: String, file_name: String, imported: i64 }`.
- Ledger header: `Name, Group, Opening Balance, GSTIN, State, GST Tax Type, Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch`.
- Stock item header: `Name, Stock Group, Unit, Opening Qty, Opening Rate, HSN, GST Rate`.
- `core::list_import_files(imports_dir: &Path) -> Result<Vec<String>, String>`.
- `core::preview_import(conn, imports_dir, company_id, kind, file_name) -> Result<ImportPreview, String>`.
- `core::import_masters(conn: &mut Connection, imports_dir, company_id, kind, file_name) -> Result<ImportResult, String>`.
- Commands: `list_import_files(app)`, `preview_import_csv(app, state, company_id, kind, file_name)`, `import_csv(app, state, company_id, kind, file_name)`. `imports_dir(app)` = app data `imports/`, created on demand. Add all three to `generate_handler!`.

- [x] File rules: `file_name` must be `<stem>.csv` where stem passes `valid_file_stem` (ASCII letters, digits, `-`, `_`; max 80). Else `"Invalid file name."`. Missing file: `"Import file not found."`. File over 2 MB: `"Import file is too large (max 2 MB)."`. `kind` must be `ledgers` or `stock_items` (`"Import kind must be 'ledgers' or 'stock_items'."`). Company must exist (`"Company not found."`).
- [x] CSV parser: UTF-8, optional BOM, quoted fields, doubled quotes, commas and newlines inside quotes, CRLF or LF line ends, blank lines skipped. Unclosed quote: `"CSV has an unclosed quote."`. Header must match the expected columns (trimmed, case-insensitive); else `"Header row does not match. Expected columns: <columns>."`. No data rows: `"The import file has no data rows."`.
- [x] Ledger rows: `Group` matched by name (case-insensitive) inside the company (`"Group '<name>' not found."`); `Opening Balance` = signed rupees text with up to 2 decimals (`"Enter a valid opening balance (for example 1000.50 or -500)."`), empty = 0; `GSTIN`, `State`, `GST Tax Type`, `Address`, bank fields, `Credit Days` use the same rules and messages as `create_ledger`. `Credit Days` empty = 0; non-whole or out of range -> `"Credit days must be a whole number from 0 to 365."` plus the normal range rule. Existing ledger name -> `"A ledger named '<name>' already exists."`; same name twice in the file -> `"Duplicate ledger name '<name>' in this file."`.
- [x] Stock item rows: `Stock Group` and `Unit` matched by name in the company (`"Stock group '<name>' not found."`, `"Unit '<name>' not found."`); `Opening Qty` = number >= 0 (`"Enter a valid opening quantity."`); `Opening Rate` = rupees >= 0 (`"Enter a valid opening rate (for example 100.50)."`); `HSN` max 20; `GST Rate` = 0..100 (`"Enter a valid GST rate (for example 18 or 5)."`), empty = 0. Duplicate rules use the same messages with `stock item`.
- [x] Row with the wrong column count gets error `"Expected <n> columns, found <m>."`. Row errors are collected per row; valid rows still show in preview.
- [x] `preview_import`: returns header, rows (values padded to the header length), `valid_count`, `error_count`. Writes nothing.
- [x] `import_masters`: validate all rows first. If any row has an error: `Err("Import has <n> row error(s). Nothing was imported.")`. Else in one transaction insert every row (same validation as create) and write one audit row per master (`create`, `ledger`/`stock_item`, detail `"Ledger '<name>'"`/`"Stock item '<name>'"`). Commit only after all rows succeed. Return imported count.
- [x] Refactor `create_ledger`/`update_ledger`/`create_stock_item`/`update_stock_item` to share prepare helpers so import and normal create use the same rules and messages.
- [x] Tests:
  - Ledger file with two rows (one with quoted address `"12, MG Road"` and bank fields): preview has 0 errors; import returns 2; saved ledgers match all fields exactly; audit rows exist.
  - One bad row (unknown group) among valid rows: preview shows the error on the right row; import returns `"Import has 1 row error(s). Nothing was imported."` and ledger count is unchanged.
  - Duplicate name inside file and existing name: row errors; import writes nothing.
  - Wrong header, header-only file, bad file name (`../x.csv`, `x.txt`, empty), missing file -> exact errors.
  - Stock item file: valid import matches fields; bad unit, group, qty, rate and GST rate give row errors and nothing is written.
  - Wrong column count row gives `"Expected 12 columns, found 2."` (ledgers).
  - Preview and import for wrong `kind` -> exact error.
- [x] Check: `cargo test`.

### Task 6: CSV Import UI

**Files:**
- Modify: `src/api.ts`, `src/screens/Masters.tsx`, `src/theme.css`

**Interfaces:**
- TS `ImportFileList`, `ImportRow`, `ImportPreview`, `ImportResult` match the Rust structs.
- `api.listImportFiles()`, `api.previewImportCsv(company_id, kind, file_name)`, `api.importCsv(company_id, kind, file_name)`.

- [x] Shared `ImportModal` in `Masters.tsx` used by Ledger List (kind `ledgers`) and Stock Item List (kind `stock_items`).
- [x] Ledger List and Stock Item List add `Import (I)` key and button. While the modal is open, list keys do not fire; `Esc` closes the modal.
- [x] Modal: shows the imports folder path and files (`.csv`). If none: `"No CSV files in the imports folder. Put a .csv file in the folder shown above."` Click a file to preview. Hint lists expected columns. Preview table: row number, one column per header, errors. Summary: `Rows: N · Valid: N · Errors: N`. Buttons: `Import All` (disabled when errors > 0, rows = 0, or busy), `Refresh List`, `Close (Esc)`.
- [x] On success: notify `"Imported <n> ledger(s)."` or `"Imported <n> stock item(s)."`, close the modal, reload the list. Errors show in the modal.
- [x] Check: `npm run build`.

### Task 7: HSN Note Views and Negative Stock Flag

**Files:**
- Modify: `src-tauri/src/models.rs`, `reports.rs`, `tests.rs`, `src/api.ts`, `src/screens/Reports.tsx`, `src/theme.css`

**Interfaces:**
- `StockSummaryRow` adds `pub negative: bool`.
- `reports::hsn_summary` accepts `kind` `sales`, `purchase`, `credit_note`, `debit_note`.

- [x] `stock_summary`: `negative = closing_qty < -0.0000001`. Old totals unchanged.
- [x] `hsn_summary`: `sales` and `purchase` behave as in 1.2.0 (net of returns). `credit_note` uses only `sales_return` vouchers; `debit_note` uses only `purchase_return` vouchers; amounts are positive. Bad kind keeps the existing error.
- [x] Reports UI:
  - Stock Summary: negative rows get class `negative` (`tr.negative td { color: var(--red); }` in `theme.css`), Closing Qty shows `Negative` mark, a summary chip shows the count of negative items, and CSV adds a final `Negative` column (`Yes` or empty).
  - HSN Summary: four buttons and keys `S` Sales, `P` Purchases, `C` Credit Notes, `D` Debit Notes. Title/CSV stem and note text follow the selected kind.
- [x] Tests:
  - Stock with negative closing qty has `negative == true`; normal item `false`.
  - Credit note HSN view returns only credit note rows with positive qty and amounts; debit note view only debit notes; sales view still nets the credit note.
- [x] Check: `cargo test` and `npm run build`.

### Task 8: Release 1.3.0, Docs and Final Verification

**Files:**
- Modify: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`
- Modify: `README.md`, `docs/superpowers/specs/2026-12-28-zledgercraft-design.md`, `scripts/independent_check.sh`
- Create: `docs/RELEASE_NOTES_1.3.0.md`
- Output: `ZledgerCraft_1.3.0_amd64.AppImage`

- [x] Set version `1.3.0` in `package.json`, `package-lock.json` (root and app entries), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (app package entry), and `src-tauri/tauri.conf.json`. Keep the 1.0.0 CSP.
- [x] README: add party statement, receivables summary print, voucher numbering and prefixes, voucher print for Payment/Receipt/Contra, CSV import formats and `imports/` folder, HSN note views, negative stock flag, new keys table rows, known limits (no Tally XML import, no `.xlsx` import, no print format editor). Design doc: add a `## 1.3 Phase 4 (added)` section with the same rules. Create release notes `docs/RELEASE_NOTES_1.3.0.md`.
- [x] Update `scripts/independent_check.sh` to expect `ZledgerCraft_1.3.0_amd64.AppImage` and `docs/RELEASE_NOTES_1.3.0.md`.
- [x] Run full `cargo test`, `npm run build`, and `npm run tauri build -- --bundles appimage`. Copy the AppImage to `ZledgerCraft/ZledgerCraft_1.3.0_amd64.AppImage`. Print sha256.
- [x] Run `./scripts/independent_check.sh`; must exit 0.
- [x] UI smoke on the extracted AppImage (display `:1`): load the demo company; set a sales prefix `SI/` in Masters > Voucher Numbering; create a payment with manual number and cheque instrument; confirm Day Book shows `SI/...` numbering where set and open `P` voucher print to see the instrument line; open Ledger report and press `S` statement to see opening, rows, closing and words; open Receivables and press `S` summary; put a small ledger CSV in the app data `imports/` folder, preview and import it from Masters > Ledgers > Import, then confirm the ledger is listed; repeat with a bad file to confirm errors and that nothing is imported. Confirm Backup & Data still opens. Record exactly what was and was not viewed. Kill the app and remove the test app data folder after the smoke test.
- [x] Verify every checkbox above is `[x]` and all commands exit 0.
