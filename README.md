# ZledgerCraft

A keyboard-first accounting and inventory desktop app for Linux. Tauri 2 +
React + TypeScript + SQLite. Double-entry books, FIFO stock valuation, audit
trail, GST, sales/purchase returns, payroll, users and roles, backup and
reports. The UI uses the
locked **Bazaar Bold** design: cream paper, peacock teal, marigold, vermilion,
ink borders and folder tabs. See `docs/UI_DESIGN_BAZAAR_BOLD.md`.

Version 2.28.0. Clean-room build: own code and assets; no TallyPrime code, data
or images are used or bundled. License: MIT (see `LICENSE`).

## Download

Built files (Linux x64 AppImage and Windows x64 installer) are on the
[Releases page](https://github.com/minatolun-dotcom/ZledgerCraft/releases).

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- Committers and reviewers: [minatolun-dotcom](https://github.com/minatolun-dotcom)
- Approvers: [minatolun-dotcom](https://github.com/minatolun-dotcom)
- Privacy: This program will not transfer any information to other networked
  systems unless specifically requested by the user or the person installing or
  operating it. The app makes no internet calls. When the owner turns on
  **Share books on the local network**, the app listens on the local network
  (port 48120) so other computers in the same network can open it in a
  browser. Check for Updates reads the latest release list from GitHub
  (`api.github.com`). The same check runs once after sign-in when **Check for
  updates at start** is on (default). The update file is downloaded from
  GitHub Releases only when the owner presses Download and Install Update.
  These calls send no personal data.

The Windows installer is not signed yet. The free SignPath Foundation signing
setup is in progress; see `docs/CODE_SIGNING.md`.

## Run

Built AppImage (Linux x86_64):

```bash
chmod +x ZledgerCraft_2.28.0_amd64.AppImage
./ZledgerCraft_2.28.0_amd64.AppImage
```

If FUSE is not available on your machine, run:

```bash
./ZledgerCraft_2.28.0_amd64.AppImage --appimage-extract-and-run
```

Data is stored in `~/.local/share/com.zledgercraft.app/zledgercraft.db`.
Backups go to `~/.local/share/com.zledgercraft.app/backups/`, CSV exports to
`.../exports/` and CSV/Excel imports are read from `.../imports/`.

## Quick start

1. On the Company Creation screen, click **Load Sample Company** (or press `S` on
   the company list) to load `ZledgerCraft Demo`. Use **Save Company** to create
   your own company.
2. Use `M` Masters to add groups, ledgers, stock groups, units, stock items.
3. Use `F4`–`F9` (or `T` Transactions) to enter vouchers. Use `Alt+F8` for a
   Credit Note, `Alt+F9` for a Debit Note and `F10` for a Stock Journal (godown
   transfer). On a Receipt or Payment, enter
   amounts in the **Settle Bills** table to link them to open invoices.
4. Use `R` Reports for Day Book, Ledger, Trial Balance, Profit & Loss, Balance
   Sheet, Stock Summary, GST Summary, GST Sales/Purchase/Credit Note/Debit Note
   Registers, HSN Summary, Receivables, Payables, Bank Reconciliation (`K`),
   Batch Summary (`E`), Stock Reorder (`Q`) and Audit Log. Press `X` on a
   report to export CSV.
5. On the Gateway screen press `B` for **Backup & Data** and `L` for
   **Lock Books**. In the Day Book detail view press `P` to see the print view
   for a Sales, Purchase, Credit Note, Debit Note, Payment, Receipt or Contra
   voucher.
6. In Masters, press `V` for **Voucher Numbering** to set a prefix per voucher
   type, and press `W` for **Godowns**. Press `I` in Ledgers or Stock Items to
   import a CSV from the app data `imports/` folder.

## Keys

| Key | Action |
|-----|--------|
| `↑` `↓` | Move in lists and menus |
| `Enter` | Select / alter |
| `Esc` | Back / cancel / close |
| `N` | New master in a master list |
| `D` | Delete in a list (asks to confirm) |
| `E` | Edit a voucher in Day Book |
| `F4` | Contra voucher |
| `F5` | Payment voucher |
| `F6` | Receipt voucher |
| `F7` | Journal voucher |
| `F8` | Sales voucher |
| `F9` | Purchase voucher |
| `Alt+F8` | Credit Note (sales return) |
| `Alt+F9` | Debit Note (purchase return) |
| `F10` | Stock Journal (godown transfer) |
| `Ctrl+S` / `Ctrl+A` | Save the current form or voucher |
| `B` | Backup & Data (on Gateway) |
| `L` | Lock Books (on Gateway) |
| `P` | Print view in Day Book detail (invoices, returns, Payment, Receipt, Contra) |
| `X` | Export CSV on a report |
| `K` | Bank Reconciliation (on Reports) |
| `J` | Post Interest (on Receivables/Payables) |
| `I` | Import CSV in Ledgers or Stock Items (Masters) |
| `S` | Party Statement in Ledger report; Summary in Receivables/Payables |
| `S` `P` `C` `D` | Sales, Purchases, Credit Notes, Debit Notes in HSN Summary |
| `V` | Voucher Numbering (in Masters) |
| `W` | Godowns (in Masters) |
| `E` | Batch Summary (on Reports) |
| `Q` | Stock Reorder (on Reports) |
| `T` | Mark cleared / uncleared in Bank Reconciliation |
| `C` | Change company (on Gateway) |
| `Q` | Quit (on Select Company) |

## What works

- Companies with Indian financial year (books-from date; FY ends 31 March),
  optional state and GSTIN.
- GST on sales and purchase vouchers:
  - Company and party ledgers carry state and GSTIN.
  - Stock items carry HSN/SAC and GST rate (0, 0.25, 3, 5, 12, 18, 28).
  - Same state (or one state empty): CGST + SGST, half the rate each.
  - Different states: IGST at the full rate.
  - Tax ledgers live under **Duties & Taxes** and are tagged CGST, SGST or
    IGST (one ledger per type per company).
- Primary ledger groups seeded per company; custom groups under a primary.
- Ledgers with opening balances (Dr/Cr).
- Stock groups, units, stock items with opening quantity and rate.
- Vouchers: Payment, Receipt, Contra, Journal, Sales, Purchase.
  - Voucher numbering per type: auto number (highest saved number + 1) by
    default, or type a manual whole number on create. Duplicate numbers are
    rejected. Editing never changes the number.
  - Optional prefix per company and voucher type (Masters > Voucher Numbering,
    up to 10 characters: letters, digits, `-`, `_`, `/`). The prefix is shown
    before the number, for example `SI/12`, and never changes the stored
    number.
  - Backend enforces balanced journals (debits = credits).
  - Payment must credit a cash/bank ledger; receipt must debit one; contra
    uses only cash/bank ledgers.
  - Sales: Dr party (taxable + tax), Cr sales ledger (taxable), Cr tax
    ledgers; stock moves out.
  - Purchase: Dr purchase ledger (taxable), Dr tax ledgers, Cr party
    (taxable + tax); stock moves in.
  - Tax amounts are saved on the voucher and its item lines, so old invoices
    keep the rate used on that day.
  - Edit and delete with confirmation. Every write is logged.
- Sales and purchase returns:
  - Credit Note (`sales_return`): Dr Sales + Dr tax, Cr Party. Stock returns at
    the original FIFO cost.
  - Debit Note (`purchase_return`): Dr Party, Cr Purchase + Cr tax. Stock leaves
    at its original cost.
  - Each return references the original invoice and line. Quantity cannot
    exceed the invoice quantity minus earlier returns. The return date cannot
    be before the invoice date.
  - Party, ledger, rate, HSN, GST rate and inter-state flag come from the
    original invoice.
  - Invoices with returns cannot be edited or deleted. Editing or deleting a
    return frees the quantity again.
  - Day Book detail shows `Against Sales #n` (or Purchase) for returns.
- Line discounts and Other Charges on Sales, Purchase, Credit Note and Debit
  Note:
  - Each item line has a Discount box: `10%` for a percent or `50` for an
    amount in rupees. GST is charged on gross - discount. Discount must be
    less than the line gross amount.
  - Other Charges table: add a ledger and amount. No GST on charges. The
    ledger cannot be the party, Sales/Purchase, a GST tax ledger, cash/bank,
    Debtors or Creditors. Charges post to their own ledger and are part of
    the party total.
  - Returns copy the original line discount and pro-rate it by returned qty.
- Batches and expiry:
  - Stock items marked **Batch-wise stock** need a batch number (and optional
    expiry) on purchases. A sale can name a batch or leave it empty to take
    the earliest expiry first (FEFO); a line spanning batches is split per
    batch. Shortages are errors.
  - **Expired batch warning:** saving a Sale that takes a batch with expiry
    before the sale date asks for confirmation first (`This sale sells expired
    batch stock: ... Save anyway?`). A batch that expires on the sale date is
    not expired. A line with no batch number checks the batches FEFO would
    take; only the expired part of a split line is listed. Editing a sale
    leaves out that sale's own lines. Cancel stops the save; OK saves.
  - **Purchase and Delivery Note warnings:** saving a Purchase with a
    batch-wise line whose expiry date is before the purchase date asks for
    confirmation (`This purchase receives expired batch stock: ... Save
    anyway?`). Saving a Delivery Note that takes expired batch stock asks in
    the same way as a Sale. Cancel stops the save; OK saves.
  - **Return and Receipt Note warnings:** saving a Receipt Note with a
    batch-wise line whose expiry date is before the note date asks for
    confirmation (`This receipt note receives expired batch stock: ... Save
    anyway?`). Saving a Credit Note or Debit Note whose original invoice
    line has a batch that expires before the return date asks for
    confirmation (`This credit note returns expired batch stock: ...` or
    `This debit note returns expired batch stock: ...`). Cancel stops the
    save; OK saves.
  - **Batch-wise switch is protected:** after a stock item has opening
    stock or any voucher line, you cannot turn **Batch-wise stock** on or
    off. The save stops with: `Cannot change Batch-wise stock for 'NAME':
    the item already has opening stock or vouchers.` An unused item can
    still switch it on or off. Other edits work as before.
  - **Unit change is protected:** after a stock item has opening stock or
    any voucher line, you cannot change its **Unit**. The save stops with:
    `Cannot change unit for 'NAME': the item already has opening stock or
    vouchers.` A CSV import update row that changes the unit of an item in
    use is a row error and nothing is imported. An unused item can still
    change unit, in the form and through CSV import.
  - **Opening stock is protected:** after a stock item has any voucher
    line, you cannot change its **Opening Qty** or **Opening Rate**. The save
    stops with: `Cannot change opening quantity for 'NAME': the item is used
    in vouchers.` or `Cannot change opening rate for 'NAME': the item is used
    in vouchers.` A CSV import update row that changes them on an item in use
    is a row error and nothing is imported. An item with no voucher lines can
    still change them, even when it has opening stock.
  - **Stock Journal and Manufacturing Journal warnings:** saving a Stock
    Journal with a batch-wise line whose expiry date is before the journal
    date asks for confirmation (`This stock journal moves expired batch
    stock: ... Save anyway?`). Saving a Manufacturing Journal that consumes
    an expired batch (named or in FEFO order) or produces a batch with
    expiry before the journal date asks for confirmation (`This
    manufacturing journal has expired batch stock: ... Save anyway?`).
    Cancel stops the save; OK saves.
- Godowns and Stock Journal (`F10`):
  - Every company has a primary godown `Main`. Masters > Godowns (`W`) adds
    or deletes godowns (primary and used godowns cannot be deleted).
  - Each item line can pick a godown. Stock Journal moves stock between two
    godowns for the same item and batch with no ledger entry.
- Reorder levels: set a reorder level on a stock item; Reports > Stock
  Reorder (`Q`) lists items at or below it with shortage.
- Batch Summary (`E` on Reports): opening, in, out, closing qty and value per
  item, batch and expiry; marks expired stock.
- Negative stock warning: saving a Sales voucher that takes stock below zero
  asks for confirmation.
- FIFO stock valuation with exact cost layers. Closing stock and COGS
  (opening + purchases − closing). Batch-wise items value per batch/expiry.
  Sales returns restore cost; purchase returns remove the original layer
  first.
- Bill-wise settlements:
  - Receipt and Payment vouchers can settle open Sales and Purchase bills.
    The voucher form shows a **Settle Bills** table for each party ledger with
    open bills, the open balance and an amount field.
  - A receipt can settle only sales bills; a payment can settle only purchase
    bills. The total per ledger cannot exceed the posted party line. A bill can
    appear only once in one voucher and cannot receive more than its open
    balance.
  - Editing a receipt or payment replaces its allocations. Deleting it frees
    the amount again. Invoices and purchase bills with allocations cannot be
    edited or deleted. A return that would cut a bill below its allocated total
    is rejected with a clear message.
- Credit days and due dates:
  - Ledgers carry **Credit Days** (0 to 365). New Sales and Purchase bills
    store a Due Date = bill date + credit days (0 = due on bill date).
  - Changing credit days later does not change saved bills. Editing a bill
    recomputes its due date from the new bill date and the party's current
    credit days. Old 1.1.0 bills get due date = bill date on open.
- Outstanding and ageing reports:
  - **Receivables** (`R`) and **Payables** (`Y`) list each open bill with
    party, bill, date, due date, total, returns, adjusted amount, outstanding,
    days since the bill date, ageing bucket (`0-30`, `31-60`, `61-90`, `>90`),
    overdue days, interest rate and interest. Overdue rows are marked in red.
    The bucket stays on bill age.
  - Only receipts, payments and returns dated on or before the report date are
    counted. Paid bills are left out.
- Overdue interest (2.3.0, grace days in 2.4.0, posting in 2.5.0):
  - Party ledgers carry **Interest % p.a.** (0 to 100, up to 2 decimals;
    0 = no interest). It is saved as whole basis points (1 = 0.01% a year).
  - Party ledgers also carry **Grace Days** (0 to 365, whole days; 0 =
    interest starts on the due date). Interest starts after the grace days.
  - Each overdue bill shows its rate and simple interest on the outstanding
    amount from the due date to the report date, 365-day year, rounded to the
    nearest paise. A bill not yet due has 0 interest. Returns and receipts
    lower the outstanding amount and so the interest.
  - The report total row, the Summary view and print, and the CSV export
    include interest.
  - **Post Interest (`J`)** writes the interest to the books: one Journal
    voucher per party with interest, dated the report date, narration
    `Interest up to YYYY-MM-DD`. Receivables: Dr party, Cr `Interest Income`.
    Payables: Dr `Interest Expense`, Cr party. The interest ledger is matched
    by name (any case) or created under Indirect Incomes / Indirect Expenses.
    A party already posted for the same date is skipped, so a repeat run adds
    nothing. The report still shows accrued interest from open bills and does
    not change after posting.
- Bank ledger details and instruments:
  - Bank ledgers carry Bank Name, Account Number, IFSC and Branch. IFSC is
    checked (11 characters, like `SBIN0001234`).
  - Payment, Receipt and Contra vouchers store an instrument: type (Cash,
    Cheque, NEFT, RTGS, UPI, Card, Other), number and date. Cheque and other
    non-cash types need a number and a valid date. Day Book detail shows the
    instrument line.
- Bank Reconciliation (`K` on Reports):
  - Pick a bank ledger and an As on date. Shows opening balance, book balance,
    cleared balance, uncleared total and every entry up to that date.
  - Book balance equals the ledger report closing balance. An entry counts as
    cleared only when marked cleared and its cleared date is on or before the
    As on date. Uncleared total = book balance minus cleared balance.
  - Press `T` to mark an entry cleared (with a cleared date) or uncleared.
    Toggles are written to the audit log. Export CSV with `X`.
- Invoice print view:
  - In the Day Book detail view press `P` for Sales, Purchase, Credit Note or
    Debit Note vouchers. The view shows company and party details, GSTIN, place
    of supply, item lines with HSN and GST split, totals and amount in words
    (Indian numbering). A return shows `Against Sales #n` or `Purchase #n`.
  - Print / PDF uses the webview print dialog with A4 print styles. Ledgers
    have an optional address field that prints on the invoice.
- Voucher print for Payment, Receipt and Contra:
  - In the Day Book detail view press `P`. The view shows the voucher number
    with prefix, date, the instrument line (for example
    `Cheque #123456 dated 29-Dec-2026`), debit/credit lines, total, amount in
    words and narration.
- Party Statement print:
  - In Reports > Ledger press `S` (or click **Statement (S)**). Shows company
    and party details (address, GSTIN, state, group), opening balance, dated
    rows with particulars, debit, credit and running balance, closing balance
    and the closing balance in words with Dr/Cr.
  - Opening + rows + closing equal the Ledger report for the same dates.
- Receivables / Payables summary print:
  - Press `S` for the summary view: one line per party with bill count, total
    outstanding and overdue amount, plus totals and total in words. Press `S`
    again or `Esc` to return to the bill list.
- CSV import for ledgers and stock items:
  - Put a `.csv` or `.xlsx` file in the app data `imports/` folder. The file
    name must use only letters, digits, `-` and `_` (max 80) plus `.csv` or
    `.xlsx`. For `.xlsx` the app reads the first sheet only.
  - In Masters > Ledgers or Stock Items press `I` (or **Import CSV**). Pick a
    file to see a preview table with one row per CSV row, its Action (New,
    Update or Error) and its errors.
  - **Update existing masters** checkbox (off by default). When on, a row whose
    name matches an existing ledger or stock item in the same company (ignoring
    case) updates that record. The stored name is kept; all other CSV columns
    replace the values. A stock item update keeps its Batch-wise stock flag and
    Reorder level, and cannot change the unit of an item that has opening stock
    or vouchers, or the opening quantity or opening rate of an item with
    voucher lines. When off, an existing name is an error.
  - **Import All** is enabled only when every row is valid. The import is
    all-or-nothing inside one transaction; a failed row writes nothing. Every
    new master gets a `create` audit row and every updated master gets an
    `update` audit row. The import audit row shows `(X new, Y updated)` when a
    row updated.
  - Ledger columns: `Name, Group, Opening Balance, GSTIN, State, GST Tax Type,
    Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch,
    Interest Rate %, Grace Days`. Group is matched by name. Opening balance is
    signed rupees (`1500.50` Dr, `-500` Cr). Credit days empty = 0. Interest
    rate is percent 0 to 100 with up to 2 decimals (empty = 0). Grace days is
    a whole number 0 to 365 (empty = 0). The old 12-column header without the
    last two columns is still accepted and gives rate 0 and grace days 0.
  - Stock item columns: `Name, Stock Group, Unit, Opening Qty, Opening Rate,
    HSN, GST Rate`. Group and unit are matched by name.
  - Quoted fields may hold commas. The header row must match the columns above.
- Lock Books:
  - Gateway key `L` sets a lock date per company (empty clears it). A voucher
    dated on or before the lock date cannot be created, edited or deleted,
    including receipts, payments and returns. Attempts fail with
    `Books are locked up to <date>. Change the lock date first.`
  - Lock changes and clears are written to the audit log.
- CSV export:
  - Press `X` (or click **Export CSV**) on Day Book, Ledger, Trial Balance,
    Profit & Loss, Balance Sheet, Stock Summary, GST Summary, GST Sales,
    Purchase, Credit Note and Debit Note Registers, HSN Summary, Receivables,
    Payables and Bank Reconciliation.
  - Files go to the app data `exports/` folder with a safe file stem and a
    timestamp. Amounts are written in rupees with two decimals. Commas, quotes
    and newlines in text are quoted correctly.
- Reports: Day Book, Ledger, Trial Balance, Profit & Loss A/c (trading + P&L
  T-accounts), Balance Sheet, Stock Summary, GST Summary (outward/inward net of
  returns, return rows, net CGST/SGST/IGST, rate-wise), GST Sales Register, GST
  Purchase Register, GST Credit Note Register, GST Debit Note Register, HSN
  Summary (Sales and Purchases net of returns, plus separate Credit Note and
  Debit Note views), Receivables, Payables, Bank Reconciliation, Audit Log.
  Print / PDF via the webview print dialog.
- Stock Summary marks negative closing stock in red with a `Negative` label,
  shows the count of negative items, and adds a `Negative` column to CSV.
- Backup & Data:
  - Backup Now uses SQLite `VACUUM INTO`.
  - Verify Database checks SQLite integrity and foreign keys.
  - Restore checks the backup, writes a pre-restore safety copy, then replaces
    the live database. Restore replaces all companies and books.
- Data guards: real calendar dates; item rate and amount limits; busy timeout
  and foreign keys on every open.

## Accounting notes

- Money is stored in integer paise. Quantities are floats. Ledger postings are
  signed (positive = debit, negative = credit).
- Opening stock is not posted to a ledger. The Trial Balance shows a
  "Difference in Opening Balances" row equal to the opening stock value (plus
  any other opening mismatch). Balance Sheet and Profit & Loss handle it
  correctly.
- Profit & Loss: trading account (opening stock, purchases, direct expenses vs
  sales, direct income, closing stock → gross profit) then P&L (indirect
  expenses/income → net profit). Both sides are shown as equal T-accounts.
- Balance Sheet: current-period profit goes to Capital Account; closing stock
  under Stock-in-Hand; a plug row is added only if the sheet would not tally.
- Negative stock is allowed (sales can exceed stock); excess is valued at the
  last purchase rate. Stock Summary marks negative rows in red.
- Opening balances on income/expense ledgers are included in the first
  financial year's P&L.
- GST: tax is computed per item line (rounded to the nearest paise), then
  summed. A voucher that needs a tax ledger (CGST/SGST/IGST) fails with a clear
  message if that ledger is missing. P&L and Balance Sheet treat tax ledgers as
  balance-sheet items, never income or expense.
- Returns use the original line's HSN, GST rate and inter-state flag. HSN
  Summary nets returns in Sales and Purchases; Credit Notes and Debit Notes
  have their own views with positive figures.
- Old databases migrate in place on open. Existing vouchers, entries and stock
  items are kept.

## Scope and known limits

Out of scope for 2.28.0: live bank feeds, cheque printing,
interest invoices, compounding, penal rates, scheduled interest posting,
reversing posted interest, auto bank
feeds, Tally XML import, `.xls` (old Excel) import, a custom print format editor,
GST portal filing, e-invoice / e-way bill portal, income tax slab engine,
gratuity, bonus act rules, employer PF/ESI contributions, payroll portal
filing, multi-currency, job work, compound units, rate revision history, GST
on charges, TDL scripting, cloud sync, multi-user over the internet, mobile
app, email or remote password reset, and signing keys.

- Linux AppImage is the only built and tested package. Windows build steps are
  in `docs/WINDOWS_BUILD.md` but are not tested.
- Backup restore replaces all companies and books. There is no merge.
- Returns (Credit/Debit Notes) carry no due date.
- Overdue interest can be posted as Journal vouchers (Dr party / Cr Interest
  Income, or Dr Interest Expense / Cr party). The app does not create an
  interest invoice, reverse posted interest, or allocate posted interest to
  bills.
- Saving a Sale, Delivery Note or Debit Note with expired batch stock, a
  Purchase or Receipt Note with an already expired batch, a Credit Note that
  returns expired batch stock, or a Stock Journal or Manufacturing Journal
  that moves, consumes or makes expired batch stock asks for confirmation
  first, then allows the save. Batch Summary marks expired batches. Expired
  batches are not blocked in the picker or written off automatically.
- Charges are not split per item line and carry no GST.
- Stock Journal moves stock between godowns for the same item, or changes one
  item into another with **To Item**. A reclassified line moves the FIFO cost
  of the source item to the destination item; the destination can be
  batch-wise with its own batch and expiry. It does not post a ledger entry.
- Instruments are free text plus a fixed type list. There is no cheque print
  format.
- Bank reconciliation supports CSV statement import with simple auto-match
  (same amount, direction and date within 7 days) and a manual **Match** picker
  per statement row. A manual pick needs the same amount and direction and wins
  over the automatic match. Statement import reads `.csv` or `.xlsx` (first
  sheet) files. There is no OFX/QIF import or fuzzy narration match.
- CSV, JSON and PDF export ask for a folder in the desktop app. A LAN browser
  client writes to the host app data `exports/` folder.
- After 5 wrong passwords for one user name, sign-in for that name is locked
  for 5 minutes. The count is in memory and clears on app restart.
- CSV and Excel (`.xlsx`) import reads only from the app data `imports/`
  folder. It creates new masters, or updates existing ones by name when
  **Update existing masters** is ticked. It does not delete or rename masters
  from a file and does not import Tally XML files. Excel import reads the first
  sheet only and does not convert formulas or date serial numbers.
- Auto backup runs on exit, and also every saved number of hours while the app
  stays open (0 = off). A backup can be restored only from the app. Password
  recovery uses a one-time code made in Users & Settings for your own account;
  there is no email reset.
- The invoice and report screens have **Save PDF**, which writes a plain text
  PDF built in the app. Print / PDF still opens the webview print dialog.
  There is no PDF template, fancy invoice layout or custom print format editor.
- The lock date applies to vouchers only. Masters and company details are not
  locked.
- Opening quantity and opening rate on a stock item are fixed once the item
  has voucher lines. An item with only opening stock (no vouchers) can still
  change them.
- Update checks read GitHub Releases only (`minatolun-dotcom/ZledgerCraft`).
  With **Check for updates at start** on, the check runs once after sign-in.
  With **Include beta (pre-release) updates** on, pre-releases are offered
  too. There is no timed background check, no silent install and no delta
  download. Roll back puts the previous Linux AppImage back in place; on
  Windows, download an older installer from the release page. The Windows
  installer step was not tested on this machine. A LAN browser client cannot
  install or roll back the update. For local tests, `ZC_UPDATE_API_URL` can
  point the check to a loopback address; all other update addresses must be
  `https://`.
- LAN sharing is for one local network only. It uses plain HTTP (no
  encryption), one host computer that must stay on, and a fixed port (48120).
  There is no list of signed-in clients, no remote sign-out, no internet
  sharing and no database file on a network share. Web clients have no F-key
  rows of their own; the keyboard keys work the same in the browser.

## Develop and build

Prerequisites on Arch Linux: `rust`, `nodejs`, `npm`, `webkit2gtk-4.1`, `gtk3`,
`libsoup3`, `base-devel`, `patchelf` (for bundling).

```bash
npm install
npm run dev            # Vite dev server only
npm run tauri dev      # run the desktop app in dev mode
npm run build          # typecheck + frontend build
npm run tauri build -- --bundles appimage
```

Backend tests (business rules, FIFO, reports, returns, backup/restore):

```bash
cd src-tauri && cargo test
```

Fresh release check (tests, frontend build, AppImage and sha256):

```bash
./scripts/independent_check.sh
```

Release: push a tag `v*` (for example `v2.28.0`). The GitHub workflow builds
both bundles and a `release` job creates the GitHub Release with the AppImage,
the Windows installer and a `SHA256SUMS` file. The update check in the app
reads that release.

Local update test: start a test server on `127.0.0.1` that answers
`/releases/latest` with a GitHub-style release JSON, then start the app with
`ZC_UPDATE_API_URL=http://127.0.0.1:PORT/releases/latest`. Only loopback
addresses and `https://` are accepted.

## Layout

```
src/                     React/TS frontend (screens, api, gst helpers, theme)
src-tauri/src/db.rs      SQLite schema + migrations + seed data
src-tauri/src/lan.rs     LAN web server (static app + JSON API, port 48120)
src-tauri/src/updater.rs GitHub Releases update check, download and install
src-tauri/src/pdf.rs     built-in plain PDF writer
src-tauri/src/lan_dispatch.rs  Generated command routes for the LAN API
src-tauri/src/models.rs  DTOs
src-tauri/src/core.rs    companies, masters, vouchers, returns, backup, audit
src-tauri/src/reports.rs FIFO, day book, ledger, TB, P&L, BS, stock, GST reports
src-tauri/src/commands.rs Tauri commands
src-tauri/src/tests.rs   integration tests
docs/                    design doc, plan, release notes, Windows build steps
scripts/                 independent release check
```

## Orders, manufacturing and cost centres (1.5.0)

- **Sales Order** (`O`) and **Purchase Order** (`U`): item lines with quantity
  and rate, no ledger entry and no stock move. They can be edited or deleted
  until a note or invoice uses them.
- **Delivery Note** (`L`) and **Receipt Note** (`R`): pick an open order, load
  pending lines and enter quantities up to the pending quantity. Delivery
  takes stock out (FIFO/batch); receipt adds stock at the order rate. Both
  have no ledger entry and no GST.
- **Make Invoice**: open a delivery or receipt note in Day Book and press `I`
  (or click **Make Invoice**). Quantities are fixed to the note; add rates,
  discount, charges or GST normally. Stock is not moved a second time. Delete
  the invoice to unlock the note.
- **Bill of Material**: Masters > **Bills of Material** (`B`). Pick the
  finished item and its component quantities.
- **Manufacturing Journal** (`M`): one Produce line and one or more Consume
  lines; **Load BOM** fills the consume lines from the finished item's BOM.
  Components leave stock FIFO/batch; finished stock comes in at the consumed
  cost. No ledger entry.
- **Cost Centres**: Masters > **Cost Centres** (`C`). Enable them for the
  company, add categories and cost centres, then pick a cost centre on a
  voucher. Reports > **Cost Centre Summary** (`J`) and **Cost Centre
  Allocation** (`Z`). Reports > **Order Book** (`M`) shows order status and
  pending value.
- **Future date warning**: voucher forms warn when the date is after today;
  saving is allowed.


## Year-end close and GST filing files (1.6.0)

- **Close Financial Year**: Gateway > **Close Financial Year** (`Y`). It saves a
  safety backup first, records closing ledger and stock balances, sets the new
  books-from date to the day after the year end, locks the old year and writes
  an audit row. The Gateway shows a "Year closed" banner. Old year vouchers are
  read-only; the lock cannot be cleared while a year is closed.
- **Fiscal Year selector** in Reports: choose the current year or any closed
  year. Reports open with that year's dates.
- **GSTR-1 working file** (`F`): B2B invoices, B2C supplies by rate, credit
  and debit notes, HSN summary. Export JSON or CSV. Totals match GST Summary.
- **GSTR-3B Summary** (`U`): outward and inward taxable/tax, net tax per head
  and net payable, with CSV export.
- **e-Invoice / e-Way Bill working file** (`W`): pick a sales invoice and see
  clear missing-field errors or a JSON preview; export JSON. No portal login
  and no IRN.
- **Exception Report** (`V`): negative stock, missing party GSTIN, missing
  HSN, and tax ledger mismatch against GST Summary, with CSV export.


## Overdue interest (2.3.0, grace days and import in 2.4.0, posting in 2.5.0)

- **Ledger form** in Masters has an **Interest % p.a.** box (0 to 100, up to
  2 decimals; empty or 0 = no interest) and a **Grace Days** box (0 to 365,
  whole days; 0 = interest starts on the due date).
- **Receivables** (`R`) and **Payables** (`Y`) show two new columns: `Rate %`
  and `Interest`. Interest is simple interest = outstanding x rate% x
  interest days / 365, rounded to the nearest paise, where interest days =
  max(0, overdue days - grace days). It is 0 until the due date and inside
  the grace days. Overdue Days still shows the full days past the due date.
- The total row shows total interest. The Summary view and print add an
  **Interest** column and total interest. The CSV export adds `Interest Rate %`
  and `Interest` columns.
- **Ledger CSV import** has two new columns at the end: `Interest Rate %` and
  `Grace Days`. The old 12-column header is still accepted (rate 0, grace
days 0).
- Part payments and returns lower the outstanding amount, so they lower the
  interest too. Changing the rate later changes the report for all open bills
  of that party, because the rate is read from the ledger.

## Bank statement import (2.2.0)

- **Reports -> Bank Reconciliation -> I Import Statement** reads a `.csv` or
  `.xlsx` (first sheet) file from the app data `imports/` folder. Columns: Date, Description,
  Reference, Withdrawal, Deposit. Dates: YYYY-MM-DD, DD/MM/YYYY or
  DD-MM-YYYY.
- Preview shows each row as Match (voucher) or No match. Deposit matches a
  debit to the bank ledger; withdrawal matches a credit. Same amount, entry
  not cleared, voucher date within 7 days; closest date wins.
- **Match & Mark Cleared** is all-or-nothing. Errors block the whole file.
  Matched entries get Cleared Date = statement date; one audit row records
  the file and counts. Applied rows are remembered per file and bank ledger:
  running the same file again shows them as Already applied.

## Excel import (2.18.0)

- Ledger import, stock item import and bank statement import read `.xlsx`
  files as well as `.csv`. The app reads the first sheet; the first row is
  the header. Shared strings, inline text, plain text, numbers and XML
  escapes are read. Each row is checked with the same rules as CSV.
- A file that is not a valid `.xlsx` file shows
  `Not a valid Excel (.xlsx) file.`

## Updates from GitHub Releases (2.21.0)

- **Check for Updates** in Users & Settings reads the latest release of
  `minatolun-dotcom/ZledgerCraft` on GitHub (`api.github.com`). It shows the
  current version, the latest release on GitHub and a message: a newer
  version is available, or you are up to date. The old blank **Update Page**
  field is removed. The check runs only when you press the button; it sends
  no personal data.
- **Download and Install Update** (owner) asks to confirm, downloads the
  release file for this computer from GitHub Releases over HTTPS, checks the
  file size and the release SHA-256 checksum, and installs it:
  - Linux AppImage: copies the new file next to the running AppImage
    (`$APPIMAGE`), sets it to 755 and renames it over the old file. Then
    **Restart Now** restarts the app.
  - Windows: downloads the installer to the app data `updates/` folder and
    starts it.
  - A release without a checksum, or with a wrong checksum, is refused.
    When the app does not run from an AppImage, the file stays in `updates/`
    and the message shows the path.
- **Open Release Page** opens the latest release page on GitHub in the
  browser.
- LAN browser clients can run the check, but the install works only in the
  host desktop window.

## GST on charges, payroll extras, backup merge (2.28.0)

- **Other charges** take a GST rate on sales, purchase, credit note and
  debit note vouchers. The GST posts to CGST/SGST/IGST and shows on the
  invoice print view.
- **Employer PF and ESI** pay heads post salary expense and a payable
  without reducing net pay. They are listed on the payslip.
- **Merge** on Backup & Data adds companies from a `.db` backup that are
  not in the books yet. A safety backup is saved first.

## OFX/QIF import and cheque printing (2.27.0)

- Bank reconciliation **Import Statement** reads `.ofx`, `.qfx` and
  `.qif` bank files as well as `.csv` and `.xlsx`. The preview, matching
  and apply steps are the same.
- A payment voucher with instrument type **Cheque** has a **Cheque Print**
  button on its print screen. It shows a simple cheque sheet with date,
  payee, amount in words, amount box, bank name, cheque number and
  signatory.

## LAN clients and remote sign-out (2.26.0)

- When LAN sharing is on, Users & Settings shows a **Signed-in clients**
  table: user, role, client computer address, last active time, and a
  **Sign out** button for every other client. The desktop screen is marked
  "(this screen)". Turning sharing off signs out all LAN clients. The owner
  or an admin only can see the list and sign clients out.

## Saved PDF (2.25.0)

- **Save PDF** on the invoice print view and on the report screens with
  Export CSV. It asks for a folder and saves `<name>-<time>.pdf`. The PDF is
  plain text and tables: title, short lines, tables, page breaks and page
  numbers. Rupee marks show as `Rs.`.

## Export folder and sign-in limit (2.24.0)

- **Choose export folder.** In the desktop app, CSV and JSON exports show a
  folder dialog first. Cancel stops the export. The LAN browser client keeps
  using the host `exports/` folder.
- **Sign-in limit.** After 5 wrong passwords for the same user name, that
  name is locked for 5 minutes. The message shows the minutes left. A good
  sign in clears the count. Works for desktop and LAN clients.

## Update extras (2.23.0)

- **One-click update notice.** The top notice has a **Download and Install**
  button. It asks for confirm, downloads the file, checks the SHA-256 value
  and then shows **Restart Now** in the notice.
- **Beta channel.** App Settings has a new tick box **Include beta
  (pre-release) updates**, off by default. When on, Check for Updates reads
  the GitHub release list and offers pre-release builds too.
- **Roll back.** The old Linux AppImage is kept as a hidden `.old` file.
  **Roll Back to Previous Version** in Check for Updates puts it back and
  asks for a restart.
- **SHA256SUMS file.** Each GitHub Release now includes `SHA256SUMS` with
  the checksums of the AppImage and the Windows installer.

## Update improvements (2.22.0)

- **Check for updates at start.** App Settings has a new tick box, on by
  default. After sign-in the app reads the latest GitHub release. When a
  newer version exists, a notice shows at the top of the screen. A failed
  check stays quiet. Turn the tick box off to stop the check.
- **More update details.** When an update is offered, the Check for Updates
  panel shows the file name and size. After a download, it shows the SHA-256
  value that was checked.
- **Release on tag push.** A `v*` tag push runs the GitHub workflow and
  creates a GitHub Release with the AppImage and the Windows installer. The
  app reads the files and their `sha256:` digests from that release.
- **Local test address.** `ZC_UPDATE_API_URL` can point the update check to a
  loopback address so a test server can act as GitHub.

## Local network (LAN) sharing (2.20.0)

- **Share the books on your local network.** Users & Settings (owner) has a
  new checkbox **Share books on the local network**, off by default. When it
  is on, this computer is the host and runs a small web server on port 48120.
  The page shows the address to open on the other computers, for example
  `http://192.168.1.5:48120/`. The setting is saved; the server starts again
  on the next launch.
- **Use the app from a browser.** On another computer in the same local
  network, open that address in a normal browser. The same screens open.
  Each person signs in with their own user. Lock (Ctrl+L), the idle lock and
  roles work for each client. The audit log records the user of each session.
- **One database on the host.** The books stay in the host's app data
  folder. Every client writes through the same rules and the same database
  lock. The host must stay on with the app open. The desktop app on the host
  keeps its normal window.
- **Host files stay on the host.** Imports are read from the host's
  `imports/` folder. Exports, backups and restore use the host's folders.
- **Warning:** the connection is plain HTTP and is not encrypted. Use only a
  trusted local network.

## Scheduled backup and recovery code (2.19.0)

- **App Settings** has **Scheduled Backup (hours)**: 0 is off (backup on exit
  only), 1 to 24 writes an auto backup when the newest auto backup is older
  than that many hours. The app checks every minute while signed in.
- **Users & Settings -> Create Recovery Code** makes a one-time code for your
  own account and shows it once. Use **Forgot Password?** on the Sign In
  screen with that code to set a new password. The code is cleared after use.

## Settings, role menus and polish (2.1.0)

- **App Settings** in Users & Settings (owner): Idle Lock minutes (5 to
  120, default 15) and Auto-Backup Copies Kept (1 to 20, default 5). The
  session check, lock timer and exit backup use the saved values.
- **Role-aware Gateway:** operator and viewer do not see Backup & Data, Lock
  Books, Close Financial Year or Users & Settings.
- **Ctrl+L** locks the screen from any signed-in screen.
- **Sign In** remembers the last user name (never the password).
- Fix: after sign-in, Select Company opens in list mode when companies
  already exist.

## Users, roles and security (2.0.0)

- **First run:** when no user exists, the app shows *Create Owner Account*.
  Old 1.x databases get one owner account on first open and keep all data.
- **Sign in** comes before company select. Passwords have at least 4
  characters and are stored as a salted SHA-256 hash (20,000 rounds). The
  plain password is never stored.
- **Roles:**
  - Owner: everything, including Backup, Restore, Lock Books, Close
    Financial Year and Users & Settings.
  - Operator: creates and edits masters and vouchers, exports files, reads
    reports. No backup, restore, lock date, year close or user management.
  - Viewer: reads reports and lists only. Every write is refused with a
    clear message.
- **Idle lock:** after 15 minutes with no activity the screen locks and asks
  for the password again. The header shows the signed-in user, role and a
  Lock button.
- **Audit log:** every write records the user name. The Audit Log report
  has user and date filters and a User column. Backup, restore, exports and
  imports also write audit rows. Old rows have no user name.
- **Users & Settings** (owner, Gateway key `U`): add, edit, switch off and
  delete users; change your own password; Check for Updates (reads GitHub
  Releases; owner can download and install the update, 2.21.0).
- **Auto-backup on exit:** when a company exists, the app writes a backup
  on exit and keeps the last 5 auto backups. Manual backups and safety
  copies are never deleted. Restore verifies the database after copying.
- **Bazaar Bold:** the new screens use the same shell, tokens and form
  panels as the rest of the app.

## UI design: Bazaar Bold (1.8.0)

- The whole app uses the locked **Bazaar Bold** theme. The old navy theme is
  retired for every old and future screen. Tokens and rules are in
  `docs/UI_DESIGN_BAZAAR_BOLD.md`; the chosen mockup is
  `design-samples/04-bazaar-bold.html`.
- Top shell: block-print strip, Z brand tile, company chip, date and financial
  year, then marigold folder tabs for Gateway, Vouchers, Reports, Payroll and
  Masters, plus Change company.
- Panels, menus, tables, forms, modals, banners and report print views use the
  same paper, ink border, offset shadow and marigold selection language.
- Motion is short and physical: screen, modal, banner and lookup entrances plus
  button and tab press feedback. Only transform and opacity animate, and
  reduced-motion is respected.
- **Confirm dialogs** (2.9.1) use the same modal style, titled **Please Confirm**, with Cancel (Esc) and OK (Enter). The app does not use the webview's `JavaScript` confirm box.
- No accounting or database rules changed in 1.8.0.

## Payroll and statutory working files (1.7.0)

- **Payroll screen** from Gateway (`P`): Employees, Pay Heads, Attendance &
  Payroll Run, and Payroll Reports.
- **Employees**: code, name, department, designation, date of joining, monthly
  basic pay, PAN, UAN, ESI number, bank details, active flag.
- **Pay Heads**: earning or deduction, optional PF/ESI/TDS tag, fixed monthly
  amount or percent (of basic pay, or gross pay for deductions). **Add Default
  Pay Heads** creates Basic 100% of basic, HRA 40% of basic, PF 12% of basic,
  ESI 0.75% of gross and TDS 10% of gross.
- **Attendance & Payroll Run**: pick a month, enter paid and leave days (paid
  days prorate basic and fixed earnings), save, then run payroll. One balanced
  payroll voucher is posted per month with salary expense debits and deduction
  and `Salary Payable` credits. Posted months are read-only.
- **Payslip**: print view with earnings, deductions, net pay in words and
  year-to-date totals.
- **Reports**: Salary Register, Pay Head Break-up, Employee Ledger and
  PF / ESI / TDS working files per month with employee rows and CSV export.

