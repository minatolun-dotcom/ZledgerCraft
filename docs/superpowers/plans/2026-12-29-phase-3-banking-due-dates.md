# ZledgerCraft Phase 3 Plan: Banking and Bill Due Dates

> **For agentic workers:** Follow the tasks in order. Do not start a task until the previous task passes its checks and the fresh verification pass. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Release ZledgerCraft 1.2.0 with the two 1.1.0 known-limit gaps closed: bank vouchers get instrument details and bank reconciliation, and bills get credit days, a stored due date and overdue ageing.

**Architecture:** Keep Tauri 2 + React 18 + TypeScript + Rust `rusqlite` (bundled SQLite). No new tables. Add columns to `ledgers` and `vouchers` and `voucher_entries` through `MIGRATIONS`, and backfill old bill due dates in `db::init`. All money stays integer paise. All voucher writes stay in one transaction.

**Tech Stack:** Tauri 2, React 18, TypeScript, Vite, Rust, rusqlite, SQLite.

**Spec:** `docs/superpowers/specs/2026-12-28-zledgercraft-design.md` (base rules); this plan adds the 1.2.0 rules. Roadmap: `docs/superpowers/plans/2026-12-29-roadmap.md` (Phase 3).

## Global Constraints

- Clean-room: own code and assets only. Never copy TallyPrime code, data or images.
- Money is integer paise. Ledger amounts are signed: positive = debit, negative = credit.
- Every voucher must balance. Every write, including a reconciliation toggle, is logged in `audit_log`.
- Existing databases migrate in place without losing data.
- Keep the Tally-style navy UI, menu keys, `Esc` back, `Ctrl+S` save.
- Write all user-facing text in short, simple English.
- Keep version `1.2.0` for the final build. AppImage output: `ZledgerCraft_1.2.0_amd64.AppImage`.
- 1.1.0 behavior must not regress: returns, FIFO, GST netting, bill allocations, lock date, CSV export, invoice print, backup/restore, data guards.

## Out of Scope for 1.2.0

Bank statement file import, cheque printing, interest calculation, auto bank feeds, party statement print, receivables print, voucher prefixes/numbering, CSV import, line discounts, freight, batches, cost centres, payroll, GST portal filing, Tally XML import, multi-user login, Windows build. These stay in later phases of the roadmap.

## Files Touched

- Modify: `src-tauri/src/db.rs`, `models.rs`, `core.rs`, `reports.rs`, `commands.rs`, `lib.rs`, `tests.rs`
- Modify: `src/api.ts`, `src/screens/Masters.tsx`, `Vouchers.tsx`, `DayBook.tsx`, `Reports.tsx`, `src/theme.css`
- Create in Task 7: `docs/RELEASE_NOTES_1.2.0.md`
- Modify in Task 7: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `README.md`, design doc, `scripts/independent_check.sh`

## Review Focus

- Old 1.1.0 database opened by 1.2.0: all old sales and purchase bills get `due_date` equal to their bill date, old ledgers get credit days 0 and empty bank details, old entries are unreconciled, and no data is lost.
- Changing a party's credit days later does not change saved bills. Editing a bill recomputes its due date from the new bill date and the party's current credit days.
- Ageing bucket stays on bill age (`days`). Overdue days start on the day after the due date. A bill due today is not overdue.
- Instrument rules: details only on Payment, Receipt and Contra; Cheque/NEFT/RTGS/UPI/Card/Other need a number and a valid date; Cash takes no number or date; unknown type rejected.
- Bank reconciliation: `book_balance` equals the ledger report closing balance for the same ledger and as-on date. A cleared entry counts only when its `cleared_date <= as_on`. Toggle updates `audit_log` and never changes voucher entries or balances.
- Existing 1.1.0 reports and CSV export keep working; Receivables/Payables only add two columns.

## Verification Rule

After each task: run that task's checks, then run an independent fresh verification pass against the plan text only. If the Freebuff subagent runner is available, dispatch a new read-only tester subagent for the task; otherwise write and run a fresh standalone verifier against a temporary database and record that fallback. Fix every failure before moving to the next task.

---

### Task 1: Credit Days and Bill Due Dates (Backend)

**Files:**
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`, `init`), `models.rs`, `core.rs`, `reports.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `MIGRATIONS` adds `("ledgers", "credit_days", "INTEGER NOT NULL DEFAULT 0")` and `("vouchers", "due_date", "TEXT NOT NULL DEFAULT ''")`.
- `db::init`: after migrations run `UPDATE vouchers SET due_date = date WHERE due_date = '' AND voucher_type IN ('sales','purchase')`. Idempotent.
- `Ledger` adds `credit_days: i64`. `LedgerInput` adds `#[serde(default)] pub credit_days: Option<i64>`.
- `LedgerInput` helpers in tests set `credit_days: None` (and the Task 3 bank fields `None`).
- `core::bill_due_date(conn: &Connection, date: &str, party_ledger_id: i64) -> Result<String, String>`: reads the party ledger `credit_days` and returns `add_days(conn, date, credit_days.unwrap_or(0))`.
- `VoucherDetail` adds `due_date: String`; `VoucherInput` adds `#[serde(default)] pub instrument_type/instrument_no/instrument_date` in Task 2, not here.
- `OutstandingRow` adds `due_date: String`, `overdue_days: i64`.

- [x] Add the `credit_days` and `due_date` columns via `MIGRATIONS` and the backfill SQL in `db::init`. Update the `Ledger` select/map, `create_ledger`, `update_ledger` so `credit_days` is validated, stored and returned.
- [x] Validate `credit_days = input.credit_days.unwrap_or(0)`: must be `0..=365`. Error: `"Credit days must be between 0 and 365."`
- [x] In `create_voucher`: for `sales` and `purchase`, compute `due_date = bill_due_date(&tx, &input.date, built.party.unwrap())?` and insert it. All other types store `''`. Include `due_date` in the audit detail only if it changes nothing (keep the existing detail format).
- [x] In `update_voucher`: recompute `due_date` the same way for `sales`/`purchase`; write it in the `UPDATE`. Other types store `''`.
- [x] `get_voucher` selects and returns `due_date`. All other voucher detail builders keep returning the stored value.
- [x] `reports::outstanding`: select `v.due_date`; use `bill_date` when stored `due_date` is empty. Compute `overdue_days` = calendar days from `due_date` to `as_on`, clamped at 0 (SQL `julianday` difference, negative becomes 0). Keep `days` and `bucket` exactly as in 1.1.0 (bill age). Return `due_date` and `overdue_days` in each row.
- [x] Tests:
  - Old database without the new columns opens: `due_date` of an old sales bill equals its date, `credit_days` is 0.
  - Ledger with credit days 30 saves and returns 30. Negative or 366 rejected with the exact error.
  - Sale on 2026-01-01 with party credit days 30: `get_voucher().due_date == "2026-01-31"`. Credit days 0: due date equals bill date.
  - Purchase bill with party credit days 15: due date is bill date + 15.
  - Change the party credit days to 45, then read the saved bill: due date is still `2026-01-31`. Edit the bill's date to 2026-01-10: due date becomes `2026-02-09`.
  - Outstanding report: bill dated 2026-01-01, due 2026-01-31, as on 2026-01-31: `overdue_days == 0`, `days == 30`, bucket `"0-30"`. As on 2026-02-10: `overdue_days == 10`, `days == 40`, bucket `"31-60"`.
  - Bad date and bad kind still return the 1.1.0 exact errors.
- [x] Check: `cd ZledgerCraft/src-tauri && cargo test`.

### Task 2: Instrument Details on Vouchers (Backend)

**Files:**
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`), `models.rs`, `core.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `MIGRATIONS` adds `("vouchers", "instrument_type", "TEXT NOT NULL DEFAULT ''")`, `("vouchers", "instrument_no", "TEXT NOT NULL DEFAULT ''")`, `("vouchers", "instrument_date", "TEXT NOT NULL DEFAULT ''")`.
- `VoucherInput` adds `#[serde(default)] pub instrument_type: Option<String>`, `instrument_no: Option<String>`, `instrument_date: Option<String>`.
- `VoucherDetail` adds `instrument_type: String`, `instrument_no: String`, `instrument_date: String`.
- Internal helper `normalize_instrument(vtype: &str, input: &VoucherInput) -> Result<(String, String, String), String>`.
- Allowed types (stored lowercase): `cash`, `cheque`, `neft`, `rtgs`, `upi`, `card`, `other`, or empty = none.

- [x] `normalize_instrument`: trim all three; `type` lowercased. If all empty -> `("", "", "")`. If any is non-empty and `vtype` is not `payment`/`receipt`/`contra` -> `"Instrument details are allowed only on Payment, Receipt and Contra vouchers."` If `type` is not empty or in the allowed list -> `"Select a valid instrument type."`
- [x] If `type` is `cash`: number and date must be empty, else `"Cash does not take an instrument number or date."`
- [x] If `type` is non-empty and not `cash`: number must be non-empty (`"Enter the instrument number."`) and at most 60 characters (`"Instrument number is too long (max 60 characters)."`); date must pass `valid_date` (`"Enter a valid instrument date (YYYY-MM-DD)."`).
- [x] If `type` is empty but number or date is given -> `"Select an instrument type."`
- [x] Call `normalize_instrument` in `create_voucher` and `update_voucher` before opening the transaction (after lock checks). Insert and update the three columns. Keep the audit detail format unchanged.
- [x] `get_voucher` selects and returns the three fields.
- [x] Tests:
  - Payment with cheque `123456` dated `2026-01-05` saves; `get_voucher` returns type `cheque`, number, date.
  - Receipt with UPI `UPI-REF-1` saves. Contra with NEFT saves.
  - Payment with cheque and missing number, missing date, bad date each rejected with the exact error.
  - Instrument on a sales voucher rejected with the exact error.
  - Type `cash` with a number rejected; type `"bitcoin"` rejected; number without type rejected.
  - Edit a saved payment to change the cheque number: new value returned. Edit to cash clears number and date.
  - Old vouchers open with three empty strings.
- [x] Check: `cargo test`.

### Task 3: Bank Ledger Details and Bank Reconciliation (Backend)

**Files:**
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`), `models.rs`, `core.rs`, `reports.rs`, `commands.rs`, `lib.rs`
- Test: `src-tauri/src/tests.rs`

**Interfaces:**
- `MIGRATIONS` adds `("ledgers", "bank_name", "TEXT NOT NULL DEFAULT ''")`, `("ledgers", "bank_account", "TEXT NOT NULL DEFAULT ''")`, `("ledgers", "bank_ifsc", "TEXT NOT NULL DEFAULT ''")`, `("ledgers", "bank_branch", "TEXT NOT NULL DEFAULT ''")`, `("voucher_entries", "reconciled", "INTEGER NOT NULL DEFAULT 0")`, `("voucher_entries", "cleared_date", "TEXT NOT NULL DEFAULT ''")`.
- `Ledger` adds `bank_name`, `bank_account`, `bank_ifsc`, `bank_branch` (all `String`). `LedgerInput` adds `#[serde(default)]` `Option<String>` fields `bank_name`, `bank_account`, `bank_ifsc`, `bank_branch`.
- `BankReconRow { entry_id: i64, voucher_id: i64, voucher_type: String, voucher_no: i64, date: String, particulars: String, narration: String, amount: i64, reconciled: bool, cleared_date: String }`
- `BankReconReport { ledger_id: i64, ledger_name: String, as_on: String, opening_balance: i64, book_balance: i64, cleared_balance: i64, uncleared_total: i64, rows: Vec<BankReconRow> }`
- `reports::bank_reconciliation(conn: &Connection, company_id: i64, ledger_id: i64, as_on: &str) -> Result<BankReconReport, String>`
- `core::set_bank_reconciled(conn: &mut Connection, entry_id: i64, reconciled: bool, cleared_date: &str) -> Result<(), String>`
- Commands: `bank_reconciliation(state, company_id: i64, ledger_id: i64, as_on: String) -> Result<BankReconReport, String>`; `set_bank_reconciled(state, entry_id: i64, reconciled: bool, cleared_date: String) -> Result<(), String>`. Add both to `generate_handler!`.

- [x] Store the four bank fields on ledgers: trim each. Limits and errors: bank name <= 100 chars (`"Bank name is too long (max 100 characters)."`), account <= 40 (`"Account number is too long (max 40 characters)."`), branch <= 100 (`"Branch name is too long (max 100 characters)."`), IFSC uppercased and when non-empty 11 chars: 4 letters, `0`, 6 letters/digits (`"IFSC must be 11 characters, like SBIN0001234."`). Return all four in `Ledger`.
- [x] `reports::bank_reconciliation`:
  - Validate: ledger exists in this company (`"Ledger not found in this company."`), is a bank ledger (`"Select a bank ledger."`), `as_on` is a valid date (`"Enter a valid date (YYYY-MM-DD)."`).
  - `opening_balance` = ledger `opening_balance`.
  - Rows: all `voucher_entries` for this ledger from vouchers with `date <= as_on`, ordered by voucher date, voucher id, entry position. `particulars` = the other ledger names in that voucher (all entries except this ledger) joined by `", "`; empty string if none. `reconciled` is the stored flag as bool.
  - `book_balance = opening_balance + SUM(all entry amounts up to as_on)`.
  - `cleared_balance = opening_balance + SUM(entry amounts up to as_on WHERE reconciled = 1 AND cleared_date <> '' AND cleared_date <= as_on)`.
  - `uncleared_total = book_balance - cleared_balance`.
- [x] `core::set_bank_reconciled`: load the entry and its ledger group key with the voucher's company/type/no/date. Errors: `"Voucher entry not found."`; not a bank ledger -> `"Only bank ledger entries can be reconciled."`; when `reconciled` is true, `cleared_date` trimmed must pass `valid_date` (`"Enter a valid cleared date (YYYY-MM-DD)."`).
  - True: store `reconciled = 1, cleared_date = date`. False: store `reconciled = 0, cleared_date = ''`.
  - Audit: action `"reconcile"` or `"unreconcile"`, entity `"voucher_entry"`, detail `"<Title> #<no> on <date> cleared on <cleared_date>"` or `"<Title> #<no> on <date> marked uncleared"`.
- [x] Tests:
  - Ledger bank fields save and return; bad IFSC and too-long fields rejected.
  - Bank ledger opening 1,000.00, receipt 500.00, payment 200.00 dated in January; as on 2026-01-31: `book_balance == 130_000`, `cleared_balance == 100_000`, `uncleared_total == 30_000`, 2 rows with particulars of the other ledger. `book_balance` equals `reports::ledger_report` closing balance for the same ledger and range.
  - Mark receipt cleared on 2026-01-20: as on 2026-01-31 `cleared_balance == 150_000`, `uncleared_total == -20_000`. As on 2026-01-10 the cleared receipt is not counted (cleared date after as on).
  - Unclear the receipt: cleared balance returns to opening, cleared_date clears.
  - Clearing a non-bank entry rejected; clearing with bad or empty date rejected; missing entry id rejected; reconciliation on a non-bank ledger rejected.
  - Audit rows exist for reconcile and unreconcile.
  - Old vouchers open unreconciled.
- [x] Check: `cargo test`.

### Task 4: Masters UI for Credit Days and Bank Details

**Files:**
- Modify: `src/api.ts`, `src/screens/Masters.tsx`

**Interfaces:**
- TS `Ledger` adds `credit_days: number`, `bank_name: string`, `bank_account: string`, `bank_ifsc: string`, `bank_branch: string`. Create/update input types add optional `credit_days`, `bank_name`, `bank_account`, `bank_ifsc`, `bank_branch`.
- TS `Ledger`/ledger input unchanged otherwise.

- [x] Add **Credit Days** field to the ledger form: numeric input, default `0`, hint `"Days added to bill date for due date. 0 = due on bill date."`. Save as a number; prefill from `l.credit_days` on edit; reset to 0 on new.
- [x] Add a **Bank Details** block that shows only when the selected group's effective key is `bank`: Bank Name, Account Number, IFSC (uppercase input), Branch. Hint `"Shown on the ledger and used for bank reconciliation."` Prefill on edit; clear on new. Send the fields on save.
- [x] Client check before save: credit days must be a whole number 0 to 365 (`"Credit days must be between 0 and 365."`). Backend still validates.
- [x] Check: `npm run build`.

### Task 5: Voucher Instrument UI and Day Book Detail

**Files:**
- Modify: `src/api.ts`, `src/screens/Vouchers.tsx`, `src/screens/DayBook.tsx`

**Interfaces:**
- TS `VoucherDetail` adds `due_date: string`, `instrument_type: string`, `instrument_no: string`, `instrument_date: string`.
- TS `VoucherInput` adds optional `instrument_type?: string | null`, `instrument_no?: string | null`, `instrument_date?: string | null`.

- [x] In `Vouchers.tsx`, show an **Instrument** block only for `payment`, `receipt` and `contra`. Fields: Type select (`None`, Cash, Cheque, NEFT, RTGS, UPI, Card, Other), Number, Date. When Type is `cash` or `None`, hide and clear Number and Date.
- [x] Prefill from `initial` on alter. Client checks before save: non-cash type needs a number (max 60 chars) and a valid date. Show a clear message on failure. Send `instrument_type`, `instrument_no`, `instrument_date` in `VoucherInput`; omit them for other voucher types.
- [x] Keep keyboard flow: no new required keys inside the form.
- [x] In `DayBook.tsx` voucher detail modal, when `detail.instrument_type` is non-empty, show a line like `Instrument: Cheque #123456 dated 2026-01-05` (type word capitalized; Cash shows `Instrument: Cash`). Blank fields render as empty, never `null`/`undefined`.
- [x] Check: `npm run build`.

### Task 6: Receivables/Payables Due Dates and Bank Reconciliation UI

**Files:**
- Modify: `src/api.ts`, `src/screens/Reports.tsx`, `src/theme.css`

**Interfaces:**
- TS `OutstandingRow` adds `due_date: string`, `overdue_days: number`.
- TS `BankReconRow`, `BankReconReport` match the Rust structs.
- `api.bankReconciliation(company_id, ledger_id, as_on)` and `api.setBankReconciled(entry_id, reconciled, cleared_date)`.
- Reports menu adds `{ key: "K", label: "Bank Reconciliation", kind: "bank_recon" }` and a `BankReconView` screen.

- [x] `OutstandingView`: add columns **Due Date** and **Overdue Days**. Table order: Party, Bill, Date, Due Date, Total, Returns, Adjusted, Outstanding, Days, Bucket, Overdue Days. Mark rows with `overdue_days > 0` with class `overdue` (add `tr.overdue td { color: var(--red); }` in `theme.css`). Update the total row colspans. Add `"Due Date"` and `"Overdue Days"` to the CSV header and rows.
- [x] `BankReconView`:
  - Show a bank ledger picker (ledgers with `is_bank`) and an **As on** date (default today). If the company has no bank ledger, show `"No bank ledgers. Create a ledger under Bank Accounts first."`
  - Load `api.bankReconciliation` when both are set. Show summary chips: Book Balance, Cleared Balance, Uncleared Total, Entries.
  - Table: Date, Voucher, Particulars, Debit, Credit, Status (`Cleared <date>` or `Uncleared`). Row selection with ↑↓ and click; `Esc` back; `X` exports CSV (file stem `bank-recon-<ledger name>-<as_on>`) with the same columns.
  - `T` or a per-row button toggles the selected entry. Uncleared -> small modal with cleared date (prefilled with `as_on`), Save and Cancel. Cleared -> clear immediately. Reload the report after each toggle and show errors with the existing error text.
  - Add key hint rows on the screen. Pick no voucher keys already in use.
- [x] Check: `npm run build`.

### Task 7: Release 1.2.0, Docs and Final Verification

**Files:**
- Modify: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`
- Modify: `README.md`, `docs/superpowers/specs/2026-12-28-zledgercraft-design.md`, `scripts/independent_check.sh`
- Create: `docs/RELEASE_NOTES_1.2.0.md`
- Output: `ZledgerCraft_1.2.0_amd64.AppImage`

- [x] Set version `1.2.0` in `package.json`, `package-lock.json` (root and app entries), `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (app package entry), and `src-tauri/tauri.conf.json`. Keep the 1.0.0 CSP.
- [x] README: add credit days and due dates, bank ledger details, instrument details, Bank Reconciliation (`K`), new keys table rows, known limits (no bank statement import, no cheque print, no interest calculation, no auto bank feeds, no party statement print, no CSV import). Design doc: add a `## 1.2 Phase 3 (added)` section with the same rules. Create release notes `docs/RELEASE_NOTES_1.2.0.md`.
- [x] Update `scripts/independent_check.sh` to expect `ZledgerCraft_1.2.0_amd64.AppImage` and document its sha256.
- [x] Run full `cargo test`, `npm run build`, and `npm run tauri build -- --bundles appimage`. Copy the AppImage to `ZledgerCraft/ZledgerCraft_1.2.0_amd64.AppImage`. Print sha256.
- [x] Run `./scripts/independent_check.sh`; must exit 0.
- [x] UI smoke on the extracted AppImage (display `:1`): load the demo company; create or edit a party ledger with credit days 30 and a bank ledger with bank name, account, IFSC and branch; make a sale and confirm Receivables (`R`) shows its due date and an overdue mark (use an older bill or earlier as-on date); make a payment with Cheque number and date and confirm the Day Book detail shows the instrument line; open Bank Reconciliation (`K`), pick the bank ledger, mark the payment cleared with a cleared date, and confirm book balance, cleared balance and uncleared total update; clear it again and confirm the totals return. Confirm Backup & Data still opens. Record exactly what was and was not viewed. Kill the app and remove the test app data folder after the smoke test.
- [x] Verify every checkbox above is `[x]` and all commands exit 0.
