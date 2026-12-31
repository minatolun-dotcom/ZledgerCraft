# ZledgerCraft Phase 2 Plan: Billing, Outstanding and Posting Control

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks and the fresh verification pass. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Release ZledgerCraft 1.1.0 with three gaps closed: bill-wise payment settlement and outstanding/ageing reports, printable GST invoices with document titles for returns, and a posting lock date plus CSV report export.

**Architecture:** Keep Tauri 2 + React 18 + TypeScript + Rust `rusqlite` (bundled SQLite). Add one table (`bill_allocations`) for payment/receipt to invoice links. All money stays integer paise. All new columns use `ALTER TABLE` in `MIGRATIONS`. All voucher writes stay in one transaction.

**Tech Stack:** Tauri 2, React 18, TypeScript, Vite, Rust, rusqlite, SQLite.

**Spec:** `docs/superpowers/specs/2026-12-28-zledgercraft-design.md` (base rules); this plan adds the 1.1.0 rules.

## Global Constraints

- Clean-room: own code and assets only. Never copy TallyPrime code, data or images.
- Money is integer paise. Ledger amounts are signed: positive = debit, negative = credit.
- Every voucher must balance. Every write is logged in `audit_log`.
- Existing databases migrate in place without losing data.
- Keep the Tally-style navy UI, menu keys, `Esc` back, `Ctrl+S` save.
- Write all user-facing text in short, simple English.
- Keep version `1.1.0` for the final build. AppImage output: `ZledgerCraft_1.1.0_amd64.AppImage`.
- 1.0.0 behavior must not regress: returns, FIFO, GST netting, backup/restore, data guards.

## Out of Scope for 1.1.0

Payroll, bank reconciliation, GST portal filing, e-invoice / e-way bill, Tally XML or Excel import, multi-user login and roles, multi-currency, cost centres, batches, manufacturing, discounts and freight lines, TDL scripting, Windows installer build. These stay post-1.1.0.

## Files Touched

- Modify: `src-tauri/src/db.rs`, `models.rs`, `core.rs`, `reports.rs`, `commands.rs`, `lib.rs`, `tests.rs`
- Modify: `src/api.ts`, `src/screens/Gateway.tsx`, `Vouchers.tsx`, `DayBook.tsx`, `Reports.tsx`, `Masters.tsx`, `src/theme.css`
- Create: `src/screens/InvoiceView.tsx`, `src/amountInWords.ts`
- Create in Task 7: `docs/RELEASE_NOTES_1.1.0.md`
- Modify in Task 7: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `README.md`, design doc, `scripts/independent_check.sh`

## Review Focus

- Old 1.0.0 database opened by 1.1.0: existing invoices show their full amount as outstanding, and no data is lost.
- Over-settlement: a receipt or payment cannot allocate more than the bill open balance or more than the party line amount. Editing or deleting the receipt frees the amount again.
- Returns after settlement: a credit/debit note that would make a bill's allocated total exceed its net total is rejected with a clear message.
- Lock date: create, edit and delete of any voucher dated on or before the lock date fail, including returns, payments and receipts. Vouchers after the lock date still save.
- Print view with missing data: company or party with empty address, GSTIN or state still renders. A return prints its own title and the original invoice number.
- CSV fields with commas, quotes or newlines stay intact when read back. A file stem with `/`, `\` or `..` is rejected.

## Verification Rule

After each task: run that task's checks, then run an independent fresh verification pass against the plan text only. If the Freebuff subagent runner is available, dispatch a new read-only tester subagent for the task; otherwise write and run a fresh standalone verifier against a temporary database and record that fallback. Fix every failure before moving to the next task.

---

### Task 1: Bill-Wise Settlements (Backend)

**Files:**
- Modify: `src-tauri/src/db.rs` (schema), `models.rs`, `core.rs`, `commands.rs`, `lib.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- Table `bill_allocations (id INTEGER PRIMARY KEY AUTOINCREMENT, company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE, voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE, bill_voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE RESTRICT, ledger_id INTEGER NOT NULL REFERENCES ledgers(id) ON DELETE RESTRICT, amount INTEGER NOT NULL CHECK(amount > 0), created_at TEXT NOT NULL DEFAULT (datetime('now')))` with indexes on `voucher_id` and `bill_voucher_id`.
- `BillAllocationInput { bill_voucher_id: i64, amount: i64 }`; `VoucherInput` adds `#[serde(default)] pub bill_allocations: Option<Vec<BillAllocationInput>>`.
- `BillAllocationView { bill_voucher_id: i64, bill_voucher_type: String, bill_voucher_no: i64, bill_date: String, amount: i64 }`; `VoucherDetail` adds `pub bill_allocations: Vec<BillAllocationView>`.
- `OpenBill { bill_voucher_id, bill_voucher_type, bill_voucher_no, bill_date, total, returns, allocated, outstanding }` (all amounts `i64`).
- `core::bill_outstanding(conn: &Connection, bill_voucher_id: i64, exclude_voucher_id: Option<i64>) -> Result<i64, String>`: bill party amount minus linked returns minus allocations, ignoring the excluded receipt/payment voucher.
- `core::open_bills(conn: &Connection, company_id: i64, kind: &str, ledger_id: i64) -> Result<Vec<OpenBill>, String>`; `kind` is `"receivable"` (sales bills, party debited) or `"payable"` (purchase bills, party credited). Only bills with `outstanding > 0`, newest date first then bill no.
- Command: `open_bills(state, company_id: i64, kind: String, ledger_id: i64) -> Result<Vec<OpenBill>, String>`.

- [x] Add the table and indexes to `SCHEMA` with `CREATE TABLE IF NOT EXISTS`, so old databases get it on open.
- [x] Validate allocations in `create_voucher` and `update_voucher`:
  - Allocations are allowed only on `payment` and `receipt`. Error: `"Bill allocations are allowed only on Payment and Receipt vouchers."`
  - Each `amount` must be > 0 and <= `1_000_000_000_000`. Error: `"Allocation amount is too large."` (and `"Allocation amount must be more than zero."` for <= 0).
  - No duplicate `bill_voucher_id` in one voucher. Error: `"A bill can be allocated only once."`
  - The bill must exist, be in the same company, and be type `sales` for `receipt` or `purchase` for `payment`. Errors: `"Receipt can settle only Sales bills."`, `"Payment can settle only Purchase bills."`, `"Bill not found in this company."`
  - The bill's `party_ledger_id` must appear in the voucher entries with the right sign: for `receipt` its posted debit (positive) amount, for `payment` its posted credit (negative) absolute amount. Sum of allocations per ledger must be <= that posted amount. Error: `"Allocated amount is more than the {} amount for {}."` (Receipt/Payment, ledger name).
  - Per bill, allocation <= `bill_outstanding(conn, bill_id, Some(editing_voucher_id))`. Error: `"Allocated amount is more than the open balance of bill #{no}."`
  - Server stores `ledger_id` from the bill's `party_ledger_id`. Ignore nothing: reject wrong data.
- [x] Persist allocations in the same transaction as the voucher. On update, delete existing rows for that voucher and insert the new list. Audit detail notes the allocation count.
- [x] `update_voucher` and `delete_voucher` reject a `sales` or `purchase` voucher that has rows in `bill_allocations` as `bill_voucher_id`: `"This bill has payment allocations. Remove them first."` Deleting a receipt/payment cascades its allocations away.
- [x] Return validation (`sales_return`, `purchase_return`): reject if the return would make the bill's net total (original party amount minus all returns) smaller than the bill's allocated total. Error: `"This invoice has payment allocations. Reduce them first."`
- [x] `get_voucher` returns `bill_allocations` (joined to bill header, ordered by bill date then bill id). All other `VoucherDetail` builders return an empty list.
- [x] Tests:
  - Sale of 10,000.00 + receipt of 4,000.00 allocated to the sale: `bill_outstanding` is 6,000.00; `open_bills("receivable", party)` shows one bill with `outstanding == 600_000`.
  - Payment allocated to a purchase bill reduces the payable the same way.
  - Receipt with allocation to a purchase bill rejected (`"Receipt can settle only Sales bills."`).
  - Allocation above open balance rejected; allocation above the receipt party line rejected; duplicate bill in one receipt rejected; allocation on a journal voucher rejected.
  - Editing a receipt from 4,000.00 to 2,500.00 leaves 7,500.00 outstanding; deleting the receipt frees the full 10,000.00.
  - Edit and delete of a sales invoice with an allocation are rejected.
  - A full-amount credit note on a fully allocated bill is rejected; after deleting the receipt, the same credit note saves.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

### Task 2: Outstanding and Ageing Reports

**Files:**
- Modify: `src-tauri/src/models.rs`, `reports.rs`, `commands.rs`, `lib.rs`
- Modify: `src/api.ts`, `src/screens/Reports.tsx`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `OutstandingRow { party_ledger_id: i64, party_name: String, bill_voucher_id: i64, bill_voucher_type: String, bill_voucher_no: i64, bill_date: String, total: i64, returns: i64, allocated: i64, outstanding: i64, days: i64, bucket: String }`
- `OutstandingReport { kind: String, as_on: String, rows: Vec<OutstandingRow>, total: i64 }`
- `reports::outstanding(conn: &Connection, company_id: i64, as_on: &str, kind: &str) -> Result<OutstandingReport, String>`
- Command: `outstanding(state, company_id: i64, as_on: String, kind: String) -> Result<OutstandingReport, String>`.
- TS: `api.outstanding(companyId, asOn, kind: "receivable" | "payable")` and matching types.

- [x] Validate input: bad `as_on` -> `"Enter a valid date (YYYY-MM-DD)."`; `kind` not `receivable`/`payable` -> `"Unknown outstanding kind."`
- [x] Receivable rows: `sales` invoices with `date <= as_on`. `total` = bill party debit; `returns` = party credit on `sales_return` vouchers with `ref_voucher_id = bill` and `date <= as_on`; `allocated` = `bill_allocations` whose receipt has `date <= as_on`; `outstanding = total - returns - allocated`. Keep rows with `outstanding > 0`. Payable rows mirror this with `purchase`, `purchase_return` and payment allocations.
- [x] `days` = calendar days from `bill_date` to `as_on`. `bucket`: `days <= 30` -> `"0-30"`, `<= 60` -> `"31-60"`, `<= 90` -> `"61-90"`, else `">90"`. Order rows by party name (case-insensitive), then bill date, then bill no. `total` = sum of `outstanding`.
- [x] Reports menu in `Reports.tsx`: add key `R` Receivables and key `Y` Payables. Each opens a date prompt (default: today `YYYY-MM-DD`) then a table: Party, Bill, Date, Total, Returns, Adjusted, Outstanding, Days, Bucket, with a Total row. `Esc` goes back. Use existing report screen helpers and money formatting.
- [x] Tests:
  - Sale 10,000.00 on 2026-01-01, receipt 4,000.00 on 2026-01-15, as on 2026-02-15: outstanding 6,000.00, days 45, bucket `"31-60"`, report total 600_000.
  - Cutoff: a receipt dated after `as_on` is not counted.
  - Credit note of 2,000.00 on the bill reduces `returns` and `outstanding`.
  - Paid bill is not listed. Purchase bill plus partial payment appears under `"payable"`.
  - Bucket edges: days 30 -> `"0-30"`, 31 -> `"31-60"`, 60 -> `"31-60"`, 61 -> `"61-90"`, 90 -> `"61-90"`, 91 -> `">90"`.
  - Bad date and bad kind return the exact errors.
- [x] Check: `cargo test`, `npm run build`.

### Task 3: Settlement and Open-Bill UI

**Files:**
- Modify: `src/api.ts`
- Modify: `src/screens/Vouchers.tsx`

**Interfaces:**
- TS types `BillAllocationInput`, `BillAllocationView`, `OpenBill`; `VoucherInput` adds `bill_allocations?: BillAllocationInput[]`; `VoucherDetail` adds `bill_allocations: BillAllocationView[]`.
- `api.openBills(companyId, kind, ledgerId)`.

- [x] In `Vouchers.tsx`, for `payment` and `receipt` only: after the entry lines, take each ledger posted with the right sign (receipt: debit lines; payment: credit lines). Load `api.openBills(company.id, vtype === "receipt" ? "receivable" : "payable", ledgerId)` for each such ledger. Show a **Settle Bills** block only when the list is non-empty or the voucher being altered already has allocations for that ledger.
- [x] Each block lists open bills: bill no, date, outstanding, and a rupee amount input (existing rupee input pattern). Show the unallocated party amount. Empty/zero amounts are not sent.
- [x] Client checks before save: per-ledger sum <= party line amount, per-bill amount <= outstanding. Show a clear message on failure. Backend still validates.
- [x] When altering a receipt/payment, prefill amounts from `voucher.bill_allocations`. Remove the field for journal/contra/sales/purchase/return vouchers.
- [x] Reload open bills when the entry ledger or type changes. Keep keyboard flow: no new required keys inside the form.
- [x] Check: `npm run build`.

### Task 4: Invoice Print View and Ledger Address

**Files:**
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`), `models.rs`, `core.rs`
- Modify: `src/api.ts`, `src/screens/Masters.tsx`, `src/screens/DayBook.tsx`, `src/theme.css`
- Create: `src/screens/InvoiceView.tsx`, `src/amountInWords.ts`

**Interfaces:**
- `MIGRATIONS` adds `("ledgers", "address", "TEXT NOT NULL DEFAULT ''")`.
- `Ledger` adds `address: String`; `LedgerInput` adds `#[serde(default)] pub address: Option<String>`. `create_ledger` and `update_ledger` store the trimmed address; `list_ledgers` selects it.
- `src/amountInWords.ts`: `export function amountInWords(paise: number): string`. Examples: `7046500` -> `"Rupees Seventy Thousand Four Hundred Sixty Five Only"`; `0` -> `"Rupees Zero Only"`; `123450` -> `"Rupees One Thousand Two Hundred Thirty Four and Paise Fifty Only"`. No hyphens, no commas.
- `InvoiceView` props: `{ voucher: VoucherDetail; company: Company; onBack: () => void }`. It loads the party ledger via `api.listLedgers(company.id)` to show the party address.

- [x] Add the `address` column via `MIGRATIONS`; old databases keep all rows. Add the Address field to the Ledger form in `Masters.tsx` and the TS `Ledger`/`LedgerInput` types. Test that create and update ledger save and return the address, and old DBs open with empty address.
- [x] Build `InvoiceView.tsx`: document title map: `sales` -> `Tax Invoice`, `purchase` -> `Purchase Voucher`, `sales_return` -> `Credit Note`, `purchase_return` -> `Debit Note`. Shows company name, address, state, GSTIN; document title, number and date; for returns `Against <Sales/Purchase> #<n>`; party name, address, state, GSTIN; place of supply = party state; item table (Item, HSN, Qty, Unit, Rate, Taxable, CGST, SGST, IGST); totals (Taxable, CGST, SGST, IGST, Grand Total); amount in words from `amountInWords(voucher.total)`; narration; `For <company name>` signature line. Blank fields render as empty, never `null`/`undefined`.
- [x] Print button calls `window.print()`. Add print CSS in `theme.css`: hide everything except `.invoice-print` under `@media print`, black text on white, A4 margins. Esc calls `onBack`.
- [x] In `DayBook.tsx` voucher detail, key `P` opens `InvoiceView` for `sales`, `purchase`, `sales_return`, `purchase_return` vouchers. Add hint `P Print` for those types only. Esc returns to the Day Book detail.
- [x] Check: `cargo test`, `npm run build`.

### Task 5: Lock Books (Posting Lock Date)

**Files:**
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`), `models.rs`, `core.rs`, `commands.rs`, `lib.rs`
- Modify: `src/api.ts`, `src/screens/Gateway.tsx`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `MIGRATIONS` adds `("companies", "lock_date", "TEXT NOT NULL DEFAULT ''")`. `Company` adds `lock_date: String`.
- `core::set_lock_date(conn: &mut Connection, company_id: i64, lock_date: &str) -> Result<Company, String>`.
- Command: `set_lock_date(state, company_id: i64, lock_date: String) -> Result<Company, String>`.
- `core::company_lock_date(conn: &Connection, company_id: i64) -> Result<String, String>` (internal helper, returns `""` when unset).
- TS: `api.setLockDate(companyId, lockDate)`; Gateway item `L` **Lock Books**.

- [x] `set_lock_date`: empty string clears the lock. Otherwise `valid_date` must pass (`"Enter a valid lock date (YYYY-MM-DD)."`) and `lock_date >= books_from` (`"Lock date cannot be before the books beginning date."`). Save and write an `audit_log` row (entity `"lock_date"`, detail `"<old or 'none'> -> <new or 'none'>"`). Return the updated company.
- [x] Enforce in `create_voucher`: after the books-from check, if lock is set and `input.date <= lock_date`, return `"Books are locked up to {lock_date}. Change the lock date first."`
- [x] Enforce in `update_voucher`: reject if the stored voucher date OR the new input date is on or before the lock date (same message). `delete_voucher`: reject if the stored date is on or before the lock date. Returns, payments, receipts and invoices all go through these functions.
- [x] Gateway in `Gateway.tsx`: add item `L` "Lock Books" with a small modal showing the current lock date (from company), a date input (empty clears), Save and Cancel, plus success/error text. Refresh the company after save. Key `L` opens it; Esc closes it.
- [x] Tests:
  - Set lock date `2026-03-31`: voucher dated `2026-03-31` and `2026-02-01` rejected; `2026-04-01` saves.
  - Edit a pre-lock voucher rejected; delete a pre-lock voucher rejected. Edit and delete of post-lock vouchers allowed.
  - Credit note dated on the lock date rejected the same way.
  - Clearing the lock date allows the blocked voucher again; audit rows exist for set and clear.
  - Invalid date rejected; date before `books_from` rejected.
- [x] Check: `cargo test`, `npm run build`.

### Task 6: CSV Export for Reports

**Files:**
- Modify: `src-tauri/src/core.rs`, `commands.rs`, `lib.rs`
- Modify: `src/api.ts`, `src/screens/Reports.tsx`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `core::export_csv(conn: &Connection, exports_dir: &Path, file_stem: &str, header: &[String], rows: &[Vec<String>]) -> Result<String, String>`.
- File name: `<stem>-YYYYMMDD-HHMMSS.csv` (local time from SQLite `strftime`), inside `exports_dir`. Returns the full path.
- Command: `export_csv(app: AppHandle, state: State<AppState>, file_stem: String, header: Vec<String>, rows: Vec<Vec<String>>) -> Result<String, String>`; uses `app_data_dir()/exports` and creates the folder if needed.
- TS: `api.exportCsv(fileStem, header, rows)`.

- [x] Validate `file_stem`: non-empty, <= 80 chars, only ASCII letters, digits, `-`, `_`. Otherwise `"Invalid file name."` Never accept a path from the frontend.
- [x] CSV format: header line then one line per row; fields separated by `,`; lines end with `\r\n`; quote a field with `"` when it contains `,`, `"`, `\r` or `\n`, and double inner quotes. Empty header -> `"CSV header is empty."` Rows with field count different from header -> `"CSV row has the wrong number of columns."`
- [x] Reports UI: add an `X Export CSV` key and hint on these screens: Day Book, Ledger, Trial Balance, Profit & Loss, Balance Sheet, Stock Summary, GST Summary, GST Sales Register, GST Purchase Register, GST Credit Note Register, GST Debit Note Register, HSN Summary, Receivables, Payables. Amounts are written in rupees with 2 decimals (`123.45`), dates as `YYYY-MM-DD`, empty optionals as empty text. Use file stems like `day-book`, `ledger-<name>`, `trial-balance`. After export show `CSV saved: <path>` or the error.
- [x] Tests:
  - Fields `A,B`, `he said "hi"`, and `line1\nline2` come back unchanged when the file is read back with a simple CSV parser.
  - Header plus two rows has three `\r\n` lines; header/rows count mismatch rejected.
  - `file_stem` values `../x`, `a/b`, `a\\b`, empty, and 81 chars are rejected with `"Invalid file name."`
  - File appears in the given directory with a `.csv` suffix and the returned path exists.
- [x] Check: `cargo test`, `npm run build`.

### Task 7: Release 1.1.0, Docs and Final Verification

**Files:**
- Modify: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`
- Modify: `README.md`, `docs/superpowers/specs/2026-12-28-zledgercraft-design.md`, `scripts/independent_check.sh`
- Create: `docs/RELEASE_NOTES_1.1.0.md`
- Output: `ZledgerCraft_1.1.0_amd64.AppImage`

- [x] Set version `1.1.0` in `package.json`, `package-lock.json` (root and app entries), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (app package entry), and `src-tauri/tauri.conf.json`. Keep the 1.0.0 CSP.
- [x] README: add bill settlement, Receivables/Payables reports, print view (P), Lock Books (L), CSV export (X), new keys table rows, known limits (no due dates, no partial-bill adjustment beyond amount, print goes through webview print dialog, CSV exports go to the app data `exports/` folder, no import). Design doc: add a `## 1.1 Phase 2 (added)` section with the same rules. Create release notes `docs/RELEASE_NOTES_1.1.0.md`.
- [x] Update `scripts/independent_check.sh` to expect `ZledgerCraft_1.1.0_amd64.AppImage` and document its sha256.
- [x] Run full `cargo test`, `npm run build`, and `npm run tauri build -- --bundles appimage`. Copy the AppImage to `ZledgerCraft/ZledgerCraft_1.1.0_amd64.AppImage`. Print sha256.
- [x] Run `./scripts/independent_check.sh`; must exit 0.
- [x] UI smoke on the extracted AppImage (display `:1`): load the demo company; make a receipt with a **Settle Bills** amount against the demo sale; open Receivables (`R`) and confirm the bill shows the reduced outstanding; open the Day Book detail and press `P` to view the invoice print layout; open **Lock Books** (`L`), set a lock date, and confirm a voucher dated on or before it is rejected; export one report CSV (`X`) and confirm the file exists in app data `exports/`; confirm Backup & Data still opens. Record exactly what was and was not viewed. Kill the app and remove the test app data folder after the smoke test.
- [x] Verify every checkbox above is `[x]` and all commands exit 0.
