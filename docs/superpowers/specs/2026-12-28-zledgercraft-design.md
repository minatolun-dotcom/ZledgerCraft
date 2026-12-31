# ZledgerCraft v1 — Design

Date: 2026-12-28

## Intent

Build a desktop accounting and inventory app for Linux x86_64 that works like
TallyPrime: fast keyboard entry, a Gateway of Tally style menu, double-entry
books, stock records, and classic reports. The app is for real small-business
bookkeeping. A Windows build can come later from the same source.

TallyPrime is proprietary. This is a clean-room build: our own code, data model
and assets. The installed TallyPrime files were only used to learn workflows,
shortcut keys and file layout. No TallyPrime code, data or artwork is copied or
bundled.

## Decisions (chosen by the user)

| Topic | Choice |
|-------|--------|
| v1 scope | Core accounting + inventory |
| Stack | Tauri 2 + React + TypeScript + SQLite (Rust backend, `rusqlite` bundled) |
| UI | Bazaar Bold (locked in 1.8.0): cream paper, peacock teal, marigold, vermilion, chunky ink borders, offset shadows, block-print strip and folder tabs. Keyboard-first gateway menu, F4-F9 vouchers and bottom key bar stay. The v1 navy Tally-like theme is retired. See `docs/UI_DESIGN_BAZAAR_BOLD.md`. |
| GST | Not in v1 |
| Purpose | Real business bookkeeping: correct double-entry, audit trail, backups |
| Packaging | Linux AppImage (`ZledgerCraft_1.0.0_amd64.AppImage`) |

## What v1 includes

- Companies: create, select, delete, sample company. Books-from date and FY end
  (Indian FY, April-March).
- Ledger groups: primary groups seeded per company; user groups under a primary.
- Ledgers: name, group, opening balance (Dr/Cr).
- Stock groups, units, stock items with opening quantity and rate.
- Vouchers: Payment, Receipt, Contra, Journal, Sales, Purchase.
  - Numbered per type, per company.
  - Journal/accounting vouchers must balance (sum of debits = sum of credits).
  - Sales/purchase vouchers carry stock item lines and auto-post party and
    sales/purchase ledgers.
  - Edit and delete with confirmation; every write goes to an audit log.
- Inventory: FIFO valuation for closing stock and cost of goods sold.
- Reports: Day Book, Ledger, Trial Balance, Profit & Loss A/c, Balance Sheet,
  Stock Summary, Audit Log. Date ranges; print through the webview.
- Backup: one click copies the database to the app data `backups/` folder.
- Keyboard-first UI: arrow + Enter menus, hotkeys, F4 Contra, F5 Payment,
  F6 Receipt, F7 Journal, F8 Sales, F9 Purchase, Ctrl+S save, Esc back.

## Data and accounting rules

- All money is stored as integer paise (`INTEGER`), qty as `REAL`.
- Ledger postings are signed paise: positive = debit, negative = credit.
- Opening balances: positive = Dr, negative = Cr.
- Sales: Dr party, Cr sales ledger, for the item total. Stock moves out.
- Purchase: Dr purchase ledger, Cr party, for the item total. Stock moves in.
- Payment: at least one cash/bank line must be credited. Receipt: at least one
  cash/bank line must be debited. Contra: only cash/bank ledgers.
- FIFO: opening stock is a layer; purchases add layers; sales consume oldest
  layers. COGS = opening stock + purchases - closing stock.
- Trial Balance includes closing stock (debit). An opening mismatch is shown as
  "Difference in Opening Balances" so the statement balances.
- Profit & Loss: trading account (opening stock, purchases, direct
  expenses/income, closing stock -> gross profit) then P&L (indirect
  expenses/income -> net profit). Presented as equal debit/credit sides.
- Balance Sheet: ledgers grouped by primary group; current-period profit added to
  Capital Account; closing stock shown under Stock-in-Hand; opening mismatch
  plug on the needed side so both sides agree.

## Architecture

```
ZledgerCraft/
  src/                 React + TS frontend (screens, api, styles)
  src-tauri/           Rust backend: SQLite schema, business rules, Tauri commands
    src/db.rs          connection + schema
    src/models.rs      DTOs
    src/core.rs        companies, masters, vouchers, audit
    src/reports.rs     day book, ledger, TB, P&L, BS, stock summary, FIFO
    src/commands.rs    Tauri command wrappers
  docs/                design + plan
```

Storage: `~/.local/share/com.zledgercraft.app/zledgercraft.db` (Tauri app data
dir). Backups: `.../backups/ZledgerCraft-backup-YYYYMMDD-HHMMSS.db`.

## Out of scope for v1 (phase 2+)

GST and tax invoices, sales/purchase returns, credit/debit notes, payroll,
banking/e-invoice, multi-currency, TDL-style scripting, Tally XML import,
multi-user/gateway server, Windows installer (source is cross-platform; only
the bundle target changes).

## Checks

- Rust unit/integration tests for double-entry validation, FIFO valuation,
  trial balance, P&L, balance sheet, and stock summary.
- TypeScript typecheck and Vite production build.
- Tauri release build + AppImage; launch smoke test (no display here, so the
  AppImage is checked for structure and the backend tests run headless).

## GST phase (added)

- Company: optional `state` and `gstin`.
- Ledger: optional `gstin`, `state`, and `gst_type` (`cgst`/`sgst`/`igst`).
  `gst_type` is valid only when the ledger's effective primary group (one
  custom-group level allowed) is `duties_taxes`; at most one ledger per type
  per company. GSTIN is 15 characters (2 digits, 5 letters, 4 digits, letter,
  alphanumeric, `Z`, alphanumeric) when given.
- Stock item: `hsn` (max 20 chars) and `gst_rate` (0..=100, default 0).
- Vouchers (sales/purchase): interstate when company state and party state are
  both non-empty and differ (case-insensitive). Intra-state: per line
  `cgst = sgst = round(taxable * rate / 200)`. Inter-state:
  `igst = round(taxable * rate / 100)`. Tax is summed per component and posted
  only when > 0, to the ledger with matching `gst_type`.
  - Sales entries: Dr party (taxable + tax), Cr item ledger (taxable), Cr tax
    ledgers.
  - Purchase entries: Dr item ledger (taxable), Dr tax ledgers, Cr party
    (taxable + tax).
  - Snapshot on voucher: `taxable_value`, `cgst_amount`, `sgst_amount`,
    `igst_amount`, `is_interstate`. Per item line: `hsn`, `gst_rate`, and the
    three tax amounts.
  - Missing tax ledger error names the component (CGST/SGST/IGST).
- Reports: `gst_summary` (outward/inward brackets, rate-wise rows, net tax),
  `gst_register` (sales or purchase, with party GSTIN, place of supply,
  interstate flag, totals), `hsn_summary` (sales or purchase by HSN, rate, unit).
- Migration: existing databases get the new columns via `ALTER TABLE` on open.
- Demo company: Maharashtra (GSTIN 27ABCDE1234F1Z5), tax ledgers CGST/SGST/IGST,
  local customer Ramesh Traders and Gujarat supplier Sharma Suppliers, all
  items HSN 8471/8544 at 18%.

## 1.0 Production readiness (added)

### Returns (Credit Note / Debit Note)

- New voucher types: `sales_return` (Credit Note) and `purchase_return`
  (Debit Note).
- `vouchers.ref_voucher_id` links to the original invoice; each
  `voucher_items.ref_item_id` links to the original invoice line.
- A return must use the same company, original type, party and item ledger.
  Each line needs a `ref_item_id` from that original; duplicate line references
  are rejected.
- Quantity must be > 0 and <= original quantity minus earlier returns
  (excluding the voucher being edited). Return date >= original invoice date.
- Original rate, HSN, GST rate and inter-state flag are forced from the
  original invoice. Entries reverse the invoice direction:
  - Credit Note: Dr Sales + Dr tax, Cr Party. Stock returns at the original
    FIFO cost.
  - Debit Note: Dr Party, Cr Purchase + Cr tax. Stock leaves at the original
    cost.
- An invoice with returns cannot be edited or deleted. The reference invoice of
  an existing return cannot be changed. Editing or deleting a return frees the
  quantity again.
- Old databases migrate in place: `ref_voucher_id` and `ref_item_id` are added
  with `ALTER TABLE`; the `vouchers` table CHECK constraint is rebuilt only
  when the old schema lacks the return types, preserving all rows.
- FIFO: sale lines record their cost chunks; a credit note restores the
  remaining chunks (LIFO of chunks). A purchase return consumes its original
  purchase layer first, else FIFO, else a short layer at the original purchase
  rate. Negative stock is valued at the last purchase rate as a negative layer.
- Reports: GST Summary adds `outward_returns` and `inward_returns`; outward and
  inward brackets and rate rows are net of returns. Net tax uses the net
  brackets. GST registers accept `credit_note` and `debit_note`. HSN Summary
  nets returns in sales and purchase totals. P&L, Trial Balance and Balance
  Sheet include return postings.
- UI: `Alt+F8` Credit Note and `Alt+F9` Debit Note on the Gateway and Vouchers
  menu; return entry picks the original invoice, shows returnable lines, and
  uses fixed rate/GST. Day Book detail shows `Against Sales #n` or Purchase.
  Reports menu adds GST Credit Note Register and GST Debit Note Register.

### Data safety

- SQLite opens with a 5 second busy timeout, `PRAGMA foreign_keys = ON`, and an
  integrity check helper (`PRAGMA integrity_check` plus foreign-key check).
- `valid_date` checks real calendar days, including leap years.
- Invoice item rate and amount above `1_000_000_000_000` paise are rejected
  with a clear "too large" message.
- Backup: `VACUUM INTO` writes a timestamped copy to
  `app_data/backups/`. List shows newest first.
- Restore: checks the backup file (integrity and required tables), writes a
  safety copy `ZledgerCraft-pre-restore-*.db`, copies the backup into the live
  connection with `rusqlite::backup::Backup`, then checks again. The frontend
  sends only a backup file name; path separators are rejected.
- Verify Database returns `ok`, detail, company count and voucher count.
- Gateway: `B` opens Backup & Data with Backup Now, Verify Database, backup
  list and Restore after confirmation.

### Release

- Version `1.0.0` in `package.json`, `src-tauri/Cargo.toml` and
  `src-tauri/tauri.conf.json`.
- Production CSP: `default-src 'self'; style-src 'self' 'unsafe-inline';
  img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`.
- Output: `ZledgerCraft_1.0.0_amd64.AppImage`. Windows steps are documented in
  `docs/WINDOWS_BUILD.md` but not built or tested.
- Out of scope for 1.0.0: payroll, banking, GST portal filing, e-invoice /
  e-way bill, multi-currency, TDL scripting, multi-user server, Tally XML
  import/export, Windows installer build.

## 1.1 Phase 2 (added)

### Bill-wise settlements

- New table `bill_allocations (company_id, voucher_id, bill_voucher_id, ledger_id, amount, created_at)`
  links a Receipt or Payment voucher to a Sales or Purchase bill. It is created
  on open for old databases.
- Receipt can settle only Sales bills; Payment can settle only Purchase bills.
  Bill must be in the same company and have a party ledger.
- Each allocation amount must be > 0 and <= `1_000_000_000_000` paise. A bill
  can appear only once in one voucher. The total per party ledger cannot exceed
  the posted amount for that ledger on the voucher (receipt: party credit;
  payment: party debit). Per bill, allocation cannot exceed the open balance.
- Open balance = bill party amount - linked returns (Credit/Debit Notes via
  `ref_voucher_id`) - allocations. On update, the voucher's own old allocations
  are excluded from the check.
- Editing a Receipt/Payment replaces its allocations; deleting it removes
  them. Editing or deleting an invoice/purchase bill with allocations is
  rejected. A sales or purchase return that would make allocated total exceed
  the new net bill total is rejected.
- `open_bills` lists bills with open balance > 0 for a party ledger.

### Outstanding and ageing

- `outstanding(company_id, as_on, kind)` with kind `receivable` or `payable`.
- Receivable rows: sales bills with `date <= as_on`; returns and receipt
  allocations with date `<= as_on` are netted. Payable rows mirror this with
  purchases, purchase returns and payments.
- Rows with outstanding > 0 only, ordered by party name, bill date, bill no.
- `days` = calendar days from bill date to `as_on`; buckets `0-30`, `31-60`,
  `61-90`, `>90`.
- Reports menu keys `R` Receivables and `Y` Payables.

### Invoice print view

- `ledgers.address` added via migration; ledger form has an optional Address.
- In Day Book detail, `P` opens the print view for `sales`, `purchase`,
  `sales_return` and `purchase_return`. Titles: Tax Invoice, Purchase Voucher,
  Credit Note, Debit Note. Returns show `Against Sales #n` or `Purchase #n`.
- Shows company and party details, GSTIN, place of supply, item lines with HSN
  and GST split, totals, amount in words in Indian numbering, narration and
  signature line. Print uses `window.print()` and A4 print CSS.

### Lock Books

- `companies.lock_date` added via migration (empty = no lock).
- `set_lock_date(company_id, lock_date)` validates the date and requires it to
  be on or after `books_from`. Empty clears the lock. Audit entity `lock_date`
  records `<old> -> <new>`.
- Create, edit and delete of any voucher fail when its date is on or before
  the lock date. On edit, both the stored date and the new date are checked.
  Message: `Books are locked up to <date>. Change the lock date first.`
- Gateway item `L` opens a Lock Books modal.

### CSV export

- `export_csv(conn, exports_dir, file_stem, header, rows)` writes
  `<stem>-YYYYMMDD-HHMMSS.csv` under the app data `exports/` folder.
- `file_stem` may use only ASCII letters, digits, `-`, `_`; max 80 chars.
  Empty header and rows with wrong column count are rejected.
- Fields with comma, quote, CR or LF are quoted; inner quotes are doubled;
  lines end with CRLF.
- Report screens and Day Book have `X Export CSV`.

### Release

- Version `1.1.0` in `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`.
- Output: `ZledgerCraft_1.1.0_amd64.AppImage`.
- Still out of scope: payroll, bank reconciliation, GST filing, e-invoice /
  e-way bill, multi-currency, cost centres, batches, manufacturing, import,
  multi-user security, TDL, Windows installer build.

## 1.2 Phase 3 (added)

### Credit days and due dates

- `ledgers.credit_days` (0..=365, default 0) added via migration.
  `Ledger` has `credit_days`; `LedgerInput` has optional `credit_days`.
  Error: `Credit days must be between 0 and 365.`
- `vouchers.due_date` added via migration. On create and update of `sales` and
  `purchase`, due date = bill date + party ledger credit days
  (`core::bill_due_date`). Other voucher types store `''`.
- `db::init` backfills old sales/purchase bills with `due_date = date`.
- Changing credit days later does not change saved bills. Editing a bill
  recomputes its due date from the new bill date and current credit days.
- `outstanding` also returns `due_date` and `overdue_days` (days from due date
  to `as_on`, clamped at 0). `days` and `bucket` stay on bill age.
- Receivables/Payables UI shows Due Date and Overdue Days columns, marks
  overdue rows red (`tr.overdue`), and CSV export adds both columns.

### Bank ledger details

- `ledgers.bank_name`, `bank_account`, `bank_ifsc`, `bank_branch` added via
  migration. Limits: name 100, account 40, branch 100 chars; IFSC non-empty
  must be 11 characters (4 letters, `0`, 6 letters/digits), stored uppercase.
- Ledger form shows Credit Days and, for bank groups, a Bank Details block.

### Instrument details

- `vouchers.instrument_type`, `instrument_no`, `instrument_date` added via
  migration. Allowed only on `payment`, `receipt`, `contra`; any non-empty
  value on another type is rejected.
- Types: `cash`, `cheque`, `neft`, `rtgs`, `upi`, `card`, `other`, or empty.
  Cash and empty store no number or date. Non-cash needs a number (max 60) and
  a valid date.
- Voucher form shows an Instrument block for Payment, Receipt and Contra.
  Day Book detail shows `Instrument: <Type> #<no> dated <date>`.

### Bank reconciliation

- `voucher_entries.reconciled` (0/1) and `cleared_date` added via migration.
- `reports::bank_reconciliation(company_id, ledger_id, as_on)`: ledger must be
  a bank ledger of the company; `as_on` a valid date.
  - Rows: all entries of that bank ledger from vouchers with `date <= as_on`,
    ordered by date, voucher id, position. `particulars` = other ledger names
    in the voucher joined by `", "`.
  - `book_balance` = opening + all entries up to `as_on`.
  - `cleared_balance` = opening + entries up to `as_on` with reconciled = 1 and
    `cleared_date` on or before `as_on`.
  - `uncleared_total = book_balance - cleared_balance`.
- `core::set_bank_reconciled(entry_id, reconciled, cleared_date)`: entry must
  be a bank ledger entry. Clearing needs a valid cleared date. Updates the
  entry and writes `audit_log` (`reconcile` / `unreconcile`, entity
  `voucher_entry`).
- Reports menu key `K` opens Bank Reconciliation: ledger picker, As on date,
  table, summary chips, `T` toggle with cleared-date modal, `X` CSV export.

### Release

- Version `1.2.0` in `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`.
- Output: `ZledgerCraft_1.2.0_amd64.AppImage`.
- Still out of scope: bank statement import, cheque print, interest, auto bank
  feeds, party statement print, voucher numbering, CSV import, discounts,
  freight, batches, cost centres, payroll, GST filing, e-invoice / e-way bill,
  multi-user security, Windows installer build.

## 1.3 Phase 4 (added)

### Voucher numbering

- New table `voucher_prefixes (company_id, voucher_type, prefix)` in `SCHEMA`;
  old databases get it on open. Prefix is trimmed, max 10 characters, ASCII
  letters, digits, `-`, `_`, `/` only; empty clears. Stored as display only.
- `VoucherDetail.voucher_prefix` returns the prefix for the voucher type.
  `VoucherInput.voucher_no` (optional) sets a manual number on create.
- Manual number must be 1..=1_000_000_000 and unique per company and voucher
  type. Error: `Voucher number <n> already exists for <Title>. Enter another
  number.` Auto stays highest saved number + 1. `update_voucher` never changes
  the number.
- `list_voucher_prefixes` returns all 8 types with title and prefix.
  `set_voucher_prefix` validates and audits (`update`, `voucher_prefix`,
  detail `<Title> prefix '<prefix>'` or `<Title> prefix cleared`).
- Masters > Voucher Numbering (`V`) edits prefixes. Voucher entry shows the
  prefix and an editable whole number on create (empty = auto). Day Book and
  prints show `prefix + number`.

### Party statement

- `reports::party_statement(company_id, ledger_id, from, to)` returns party
  address, GSTIN, state, group, opening balance, rows (date, voucher id/type/
  no, particulars = other ledger names in the voucher joined by `, `, amount,
  running balance) and closing balance. Opening = ledger opening + entries
  before From. Same date and ledger validation as `ledger_report`. Opening +
  rows + closing equal the Ledger report for the same period.
- Ledger report key `S` opens the printable Party Statement (invoice print
  style) with closing balance in words and Dr/Cr.

### Receivables / payables summary

- `reports::outstanding_summary(company_id, as_on, kind)` groups the
  `outstanding` rows by party: bills count, total outstanding, overdue amount
  (sum of outstanding where `overdue_days > 0`). Totals across parties.
- Receivables/Payables key `S` toggles a printable summary with one line per
  party, totals and total in words.

### Voucher print

- Day Book key `P` works for `payment`, `receipt` and `contra` too: company
  header, title (`Payment Voucher`, etc.), number with prefix, date, instrument
  line, entry lines with debit/credit and total, amount in words, narration,
  signature line. Uses the `printing-invoice` print style.

### CSV import

- Files come from app data `imports/`. File name must be `<stem>.csv` with the
  `export_csv` safe-stem rules. Max 2 MB, UTF-8, optional BOM, quoted fields,
  doubled quotes, CRLF/LF, blank lines skipped.
- Ledger header: `Name, Group, Opening Balance, GSTIN, State, GST Tax Type,
  Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch`.
  Stock item header: `Name, Stock Group, Unit, Opening Qty, Opening Rate, HSN,
  GST Rate`. Header compare is trimmed and case-insensitive. Wrong header:
  `Header row does not match. Expected columns: ....` No data rows: `The import
  file has no data rows.`
- `preview_import` returns header, rows (row number, padded values, errors),
  valid_count, error_count; writes nothing. `import_masters` validates all rows
  the same way first; any row error returns `Import has <n> row error(s).
  Nothing was imported.` Otherwise inserts every master in one transaction using
  the same validation as normal create, with one audit row per master.
- Row errors: wrong column count (`Expected <n> columns, found <m>.`), unknown
  group/stock group/unit, invalid balance/rate/qty/GST rate/credit days,
  GSTIN/IFSC/bank limits, existing name (`A ledger named '<name>' already
  exists.`), duplicate name in file (`Duplicate ledger name '<name>' in this
  file.`).
- Masters > Ledgers and Stock Items key `I` opens the import modal with file
  list, preview table and row errors. Import All is disabled while errors
  exist.

### Report gaps

- `hsn_summary` accepts `credit_note` and `debit_note`: return vouchers only,
  positive values. `sales`/`purchase` stay net of returns.
- `StockSummaryRow.negative = closing_qty < -0.0000001`. Stock Summary marks
  negative rows red, labels them `Negative`, counts negative items and adds a
  `Negative` CSV column.

### Release

- Version `1.3.0` in `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`.
- Output: `ZledgerCraft_1.3.0_amd64.AppImage`.
- Still out of scope: Tally XML import, Excel import, custom print format
  editor, cheque printing, bank statement import, discounts, freight, batches,
  cost centres, payroll, GST filing, e-invoice / e-way bill, multi-user
  security, Windows installer build.


## 1.4 Phase 5 (added)

### Schema and migration

- `godowns (id, company_id, name, is_primary, created_at, UNIQUE(company_id,
  name))`. Every company gets a primary godown `Main` on seed, and old
  databases get it on open.
- `voucher_charges (id, voucher_id, ledger_id, amount, position)` with index on
  `voucher_id`.
- `stock_items` adds `track_batches INTEGER NOT NULL DEFAULT 0` and
  `reorder_level REAL NOT NULL DEFAULT 0`.
- `voucher_items` adds `gross_amount`, `discount_amount`, `batch_no`,
  `expiry_date`, `godown_id`, `to_godown_id`. Old rows get `gross_amount =
  amount` where 0 and `godown_id` = Main where NULL.
- `migrate_voucher_types` rebuilds the CHECK constraint when `stock_journal`
  is missing. `VOUCHER_TYPES` has 9 types; `stock_journal` is titled `Stock
  Journal`.

### Discounts and charges

- Each item line has `discount_percent` or `discount_amount` (not both). Gross =
  round(qty x rate); taxable = gross - discount; GST is on taxable. Discount
  must be less than gross.
- `charges: [{ledger_id, amount}]` on sales, purchase, sales_return and
  purchase_return only. Ledger must belong to the company, not be the party,
  item ledger, GST tax ledger, cash/bank, Debtors or Creditors; no duplicate
  ledgers; amount > 0. No GST on charges. Sales/credit note credit the charge
  ledger; purchase/debit note debit it. Party total includes charges.
- Returns copy the original line discount and pro-rate it:
  round(orig_discount x qty / sold_qty). Credit note restores original cost;
  debit note removes the original purchase batch layer first.

### Batches

- `track_batches` items need `batch_no` on purchase (max 40 chars); expiry
  optional (YYYY-MM-DD). Same batch with a different expiry is rejected.
- Sales may give a batch; empty batch auto-FEFO splits the line into per-batch
  lines (empty expiry last, then batch number, then receipt order). Shortages
  are errors. Batch layers keep exact cost. Opening stock goes to batch
  `Opening`.
- `batch_summary(company_id, as_on)` returns tracked items only, grouped by
  item, batch and expiry, with opening/in/out/closing qty, closing rate and
  value, expired flag (`expiry < as_on` with closing qty > 0).

### Godowns and Stock Journal

- `list_godowns`, `create_godown` (trim, max 50 chars, unique per company),
  `delete_godown` (primary and used godowns rejected). Audit each.
- `godown_id` on item lines defaults to the primary godown.
- `stock_journal`: no ledger entries, party, GST or charges. Lines need qty > 0,
  valid From and To godowns (different), and for batch items an existing batch
  with matching expiry. From godown must have enough stock up to the date.
  Same-item transfers do not change item totals.

### Reorder and negative stock

- `reorder_level` >= 0 on stock items.
- `stock_reorder(company_id, as_on)` lists items with level > 0 and closing qty
  <= level, with shortage and negative flag.
- Sales form warns with `window.confirm` when a line would take closing stock
  below zero at the voucher date; editing adds old qty back.

### Release

- Version `1.4.0` in `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`.
- Output: `ZledgerCraft_1.4.0_amd64.AppImage`.
- Still out of scope: manufacturing, job work, compound units, rate revision
  history, stock journal item reclassification, GST on charges, orders, cost
  centres, payroll, GST filing, e-invoice / e-way bill, multi-user security,
  Windows installer build.


## 1.5 Phase 6 (added)

### Orders and notes
- Sales Order and Purchase Order store party and item lines (qty, rate) with
  no ledger entries, no GST and no stock movement. Order Book shows ordered,
  delivered/received, invoiced, pending quantity, amount and status
  (open/partly/closed), with order value and pending value totals.
- Delivery Note and Receipt Note must reference an order and its lines via
  `ref_item_id`. Quantity per line cannot exceed the pending order quantity.
  Delivery moves stock out at FIFO/batch cost; Receipt moves stock in at the
  line rate. Neither creates ledger entries or GST.
- A Sales/Purchase invoice created from a note references the note and its
  lines. Quantities must equal the note quantity; stock movement is skipped
  because the note already moved stock. Deleting the invoice unlocks the note.

### Manufacturing and BOM
- `bom_lines` stores component quantities per finished item (unique
  component, self-component rejected).
- Manufacturing Journal has exactly one `produce` line and at least one
  `consume` line (`voucher_items.item_role`). Consume availability is checked
  at save time. Consume lines leave stock FIFO/batch; the produce line enters
  stock at the consumed layer cost (stored on the line), so stock value is
  conserved. No ledger entries.

### Cost centres
- `companies.cost_centres_enabled` is off by default. `cost_categories` and
  `cost_centres` are company-scoped masters. `voucher_entries.cost_centre_id`
  is optional; a voucher header cost centre applies to all ledger entries of
  that voucher, and manual entries can carry their own.
- Cost centres do not change any total. Cost Centre Summary and Cost Centre
  Allocation reports cover a date range and export CSV.

### Release
- Version 1.5.0, 40 Rust tests, frontend build, AppImage and
  `scripts/independent_check.sh` updated.


## 1.6 Phase 7 (added)

### Year-end close
- `companies.year_closed_until` and `year_closes` with ledger and stock
  closing-balance snapshot tables record each close.
- Close saves a `ZledgerCraft-pre-close-*.db` safety backup, then sets
  `books_from` to the day after the old year end, sets `lock_date` and
  `year_closed_until` to the old year end, and writes an audit row.
- Old vouchers stay and reports carry balances forward. The old year is
  read-only through the lock date. `set_lock_date` cannot move before the
  closed date.
- Gateway shows a "Year closed" banner. Reports has a fiscal year selector
  built from closed years plus the current year.

### GST filing preparation
- GSTR-1 working file: B2B invoices, B2C by supply place and rate, credit and
  debit notes with original invoice link, HSN net of returns. JSON and CSV.
- GSTR-3B summary: outward and inward net taxable/tax and net payable. CSV.
- e-Invoice and e-Way bill JSON working files for one sales invoice, with
  field validation. No IRN or portal calls.
- Exception report: negative stock, missing party GSTIN, missing HSN, tax
  ledger mismatch.

### Release
- Version 1.6.0, 43 Rust tests, frontend build, AppImage and
  `scripts/independent_check.sh` updated.


## 1.7 Phase 8 (added)

### Payroll masters
- `employees`: code, name, department, designation, joining date, monthly basic
  pay, PAN, UAN, ESI number, bank details, active flag.
- `pay_heads`: earning or deduction, statutory tag (none, PF, ESI, TDS),
  calculation fixed or percent, percent base basic or gross.
- `attendance`: paid days and leave days per employee per month.

### Payroll run
- One `payroll_runs` row per company per month links to a `payroll` voucher.
- Paid days prorate basic pay and fixed earnings. Percent earnings use basic
  pay. Percent deductions use basic or gross as set. Fixed deductions are full.
- Voucher date is the last day of the month. It is refused before books-from
  or on or before the lock date. `payroll_lines` and `payroll_line_items` keep
  employee and pay head snapshots.
- Ledgers auto-created on first use: `Salary - <head>` under Indirect
  Expenses; `<head> Payable` and `Salary Payable` under Current Liabilities.
- Payroll vouchers cannot be posted, edited or deleted through normal voucher
  entry. They stay in Day Book and reports.

### Payslips and reports
- Payslip print view with earnings, deductions, net in words and year-to-date
  totals from the books-from month.
- Salary Register, Pay Head Break-up, Employee Ledger and PF/ESI/TDS
  employee-wise working files per month, with CSV export.

### Release
- Version 1.7.0, 46 Rust tests, frontend build, AppImage and
  `scripts/independent_check.sh` updated.


## 1.8 Phase 8b (added): Bazaar Bold UI redesign

### Direction
- Bazaar Bold was chosen from five design directions and locked for every
  existing and future screen. Source mockup: `design-samples/04-bazaar-bold.html`.
- World: cream paper, peacock teal, marigold and vermilion, 2px ink borders,
  flat offset ink shadows, marigold folder tabs, peacock title panels with a
  marigold cut corner and a block-print strip at the top.
- Tokens, components, motion and a new-screen checklist live in
  `docs/UI_DESIGN_BAZAAR_BOLD.md`. All colours and type are in `src/theme.css`
  `:root` tokens.

### Shell and components
- `BrandHeader` shows the block-print strip, Z brand tile, wordmark, company
  chip (GSTIN or state), date and financial year.
- Folder tabs switch between Gateway, Vouchers, Reports, Payroll and Masters;
  Change company switches books. Tabs show on every company screen.
- `Screen` uses a peacock `.titlebar` with marigold cut corner, scrollable
  content and a paper `.hints` key bar.
- Shared classes restyle menus, panels, tables, forms, comboboxes, modals,
  banners, report T-accounts and all invoice, statement and payslip prints.
- Motion: screen rise, banner drop, modal rise, backdrop fade and lookup drop,
  plus button and tab press feedback. Only `transform` and `opacity` animate.
  `prefers-reduced-motion` collapses all motion.
- Print CSS hides the shell and keeps A4 output black on white.

### Release
- No accounting, payroll or database changes.
- Version 1.8.0, 46 Rust tests, frontend build, AppImage and
  `scripts/independent_check.sh` updated.
