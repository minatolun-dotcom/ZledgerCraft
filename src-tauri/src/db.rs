use rusqlite::{params, Connection};
use std::path::Path;

/// (system_key, display name, nature, sort order)
pub const PRIMARY_GROUPS: &[(&str, &str, &str, i64)] = &[
    ("capital_account", "Capital Account", "equity", 10),
    ("loans", "Loans (Liability)", "liability", 20),
    ("current_liabilities", "Current Liabilities", "liability", 30),
    ("duties_taxes", "Duties & Taxes", "liability", 35),
    ("sundry_creditors", "Sundry Creditors", "liability", 40),
    ("suspense", "Suspense Account", "liability", 50),
    ("fixed_assets", "Fixed Assets", "asset", 60),
    ("investments", "Investments", "asset", 70),
    ("current_assets", "Current Assets", "asset", 80),
    ("sundry_debtors", "Sundry Debtors", "asset", 90),
    ("cash", "Cash-in-Hand", "asset", 100),
    ("bank", "Bank Accounts", "asset", 110),
    ("stock_in_hand", "Stock-in-Hand", "asset", 120),
    ("misc_expenses", "Misc. Expenses (ASSET)", "asset", 130),
    ("sales_accounts", "Sales Accounts", "income", 200),
    ("purchase_accounts", "Purchase Accounts", "expense", 210),
    ("direct_incomes", "Direct Incomes", "income", 220),
    ("direct_expenses", "Direct Expenses", "expense", 230),
    ("indirect_incomes", "Indirect Incomes", "income", 240),
    ("indirect_expenses", "Indirect Expenses", "expense", 250),
];

const VOUCHERS_TABLE_SQL: &str = r#"CREATE TABLE IF NOT EXISTS vouchers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    voucher_type TEXT NOT NULL CHECK(voucher_type IN ('payment','receipt','contra','journal','sales','purchase','sales_return','purchase_return','stock_journal','sales_order','purchase_order','delivery_note','receipt_note','manufacturing_journal','payroll')),
    voucher_no INTEGER NOT NULL,
    date TEXT NOT NULL,
    narration TEXT NOT NULL DEFAULT '',
    party_ledger_id INTEGER NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    item_ledger_id INTEGER NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    ref_voucher_id INTEGER NULL REFERENCES vouchers(id) ON DELETE RESTRICT,
    taxable_value INTEGER NOT NULL DEFAULT 0,
    cgst_amount INTEGER NOT NULL DEFAULT 0,
    sgst_amount INTEGER NOT NULL DEFAULT 0,
    igst_amount INTEGER NOT NULL DEFAULT 0,
    is_interstate INTEGER NOT NULL DEFAULT 0,
    due_date TEXT NOT NULL DEFAULT '',
    instrument_type TEXT NOT NULL DEFAULT '',
    instrument_no TEXT NOT NULL DEFAULT '',
    instrument_date TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, voucher_type, voucher_no)
)"#;

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS companies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL COLLATE NOCASE,
    books_from TEXT NOT NULL,
    address TEXT NOT NULL DEFAULT '',
    currency TEXT NOT NULL DEFAULT '₹',
    state TEXT NOT NULL DEFAULT '',
    gstin TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(name)
);

CREATE TABLE IF NOT EXISTS groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    primary_id INTEGER NULL REFERENCES groups(id) ON DELETE RESTRICT,
    nature TEXT NOT NULL CHECK(nature IN ('asset','liability','equity','income','expense')),
    is_primary INTEGER NOT NULL DEFAULT 0,
    system_key TEXT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS ledgers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE RESTRICT,
    opening_balance INTEGER NOT NULL DEFAULT 0,
    gstin TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT '',
    gst_type TEXT NULL CHECK(gst_type IS NULL OR gst_type IN ('cgst','sgst','igst')),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS stock_groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    is_primary INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS units (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    decimals INTEGER NOT NULL DEFAULT 0 CHECK(decimals BETWEEN 0 AND 4),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS stock_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    stock_group_id INTEGER NOT NULL REFERENCES stock_groups(id) ON DELETE RESTRICT,
    unit_id INTEGER NOT NULL REFERENCES units(id) ON DELETE RESTRICT,
    opening_qty REAL NOT NULL DEFAULT 0,
    opening_rate INTEGER NOT NULL DEFAULT 0,
    hsn TEXT NOT NULL DEFAULT '',
    gst_rate REAL NOT NULL DEFAULT 0,
    track_batches INTEGER NOT NULL DEFAULT 0,
    reorder_level REAL NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS godowns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    is_primary INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

__VOUCHERS_TABLE__;

CREATE TABLE IF NOT EXISTS voucher_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE,
    ledger_id INTEGER NOT NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount <> 0),
    position INTEGER NOT NULL DEFAULT 0,
    cost_centre_id INTEGER NULL REFERENCES cost_centres(id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS voucher_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE,
    item_id INTEGER NOT NULL REFERENCES stock_items(id) ON DELETE RESTRICT,
    qty REAL NOT NULL,
    rate INTEGER NOT NULL,
    amount INTEGER NOT NULL,
    hsn TEXT NOT NULL DEFAULT '',
    gst_rate REAL NOT NULL DEFAULT 0,
    cgst_amount INTEGER NOT NULL DEFAULT 0,
    sgst_amount INTEGER NOT NULL DEFAULT 0,
    igst_amount INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL DEFAULT 0,
    ref_item_id INTEGER NULL REFERENCES voucher_items(id) ON DELETE RESTRICT,
    gross_amount INTEGER NOT NULL DEFAULT 0,
    discount_amount INTEGER NOT NULL DEFAULT 0,
    batch_no TEXT NOT NULL DEFAULT '',
    expiry_date TEXT NOT NULL DEFAULT '',
    godown_id INTEGER NULL REFERENCES godowns(id) ON DELETE RESTRICT,
    to_godown_id INTEGER NULL REFERENCES godowns(id) ON DELETE RESTRICT,
    item_role TEXT NOT NULL DEFAULT '',
    to_item_id INTEGER NULL REFERENCES stock_items(id) ON DELETE RESTRICT,
    to_batch_no TEXT NOT NULL DEFAULT '',
    to_expiry_date TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS voucher_charges (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE,
    ledger_id INTEGER NOT NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount > 0),
    position INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL,
    ts TEXT NOT NULL DEFAULT (datetime('now')),
    action TEXT NOT NULL,
    entity TEXT NOT NULL,
    entity_id INTEGER NULL,
    detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS bill_allocations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE,
    bill_voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE RESTRICT,
    ledger_id INTEGER NOT NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount > 0),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS voucher_prefixes (
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    voucher_type TEXT NOT NULL,
    prefix TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (company_id, voucher_type)
);

CREATE TABLE IF NOT EXISTS cost_categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS cost_centres (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    category_id INTEGER NULL REFERENCES cost_categories(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS bom_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    parent_item_id INTEGER NOT NULL REFERENCES stock_items(id) ON DELETE RESTRICT,
    component_item_id INTEGER NOT NULL REFERENCES stock_items(id) ON DELETE RESTRICT,
    qty REAL NOT NULL,
    UNIQUE(company_id, parent_item_id, component_item_id)
);

CREATE INDEX IF NOT EXISTS idx_vouchers_company_date ON vouchers(company_id, date);
CREATE INDEX IF NOT EXISTS idx_entries_ledger ON voucher_entries(ledger_id);
CREATE INDEX IF NOT EXISTS idx_entries_voucher ON voucher_entries(voucher_id);
CREATE INDEX IF NOT EXISTS idx_items_item ON voucher_items(item_id);
CREATE INDEX IF NOT EXISTS idx_items_voucher ON voucher_items(voucher_id);
CREATE INDEX IF NOT EXISTS idx_charges_voucher ON voucher_charges(voucher_id);
CREATE INDEX IF NOT EXISTS idx_bill_alloc_voucher ON bill_allocations(voucher_id);
CREATE INDEX IF NOT EXISTS idx_bill_alloc_bill ON bill_allocations(bill_voucher_id);
CREATE INDEX IF NOT EXISTS idx_entries_cost_centre ON voucher_entries(cost_centre_id);
CREATE INDEX IF NOT EXISTS idx_bom_parent ON bom_lines(parent_item_id);

CREATE TABLE IF NOT EXISTS year_closes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    fy_start TEXT NOT NULL,
    fy_end TEXT NOT NULL,
    next_books_from TEXT NOT NULL,
    closed_at TEXT NOT NULL DEFAULT (datetime('now')),
    backup_path TEXT NOT NULL DEFAULT '',
    ledger_count INTEGER NOT NULL DEFAULT 0,
    stock_item_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS year_close_ledger_balances (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    year_close_id INTEGER NOT NULL REFERENCES year_closes(id) ON DELETE CASCADE,
    ledger_id INTEGER NOT NULL,
    ledger_name TEXT NOT NULL,
    closing_balance INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS year_close_stock_balances (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    year_close_id INTEGER NOT NULL REFERENCES year_closes(id) ON DELETE CASCADE,
    stock_item_id INTEGER NOT NULL,
    item_name TEXT NOT NULL,
    closing_qty REAL NOT NULL,
    closing_value INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_year_closes_company ON year_closes(company_id, fy_end);

CREATE TABLE IF NOT EXISTS pay_heads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    kind TEXT NOT NULL CHECK(kind IN ('earning','deduction')),
    statutory TEXT NOT NULL DEFAULT 'none' CHECK(statutory IN ('none','pf','esi','tds')),
    employer_paid INTEGER NOT NULL DEFAULT 0,
    calc_type TEXT NOT NULL CHECK(calc_type IN ('fixed','percent')),
    amount INTEGER NOT NULL DEFAULT 0,
    percent REAL NOT NULL DEFAULT 0,
    percent_of TEXT NOT NULL DEFAULT 'basic' CHECK(percent_of IN ('basic','gross')),
    ledger_id INTEGER NULL REFERENCES ledgers(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, name)
);

CREATE TABLE IF NOT EXISTS employees (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    code TEXT NOT NULL COLLATE NOCASE,
    name TEXT NOT NULL COLLATE NOCASE,
    department TEXT NOT NULL DEFAULT '',
    designation TEXT NOT NULL DEFAULT '',
    doj TEXT NOT NULL DEFAULT '',
    basic_pay INTEGER NOT NULL DEFAULT 0,
    pan TEXT NOT NULL DEFAULT '',
    uan TEXT NOT NULL DEFAULT '',
    esi_no TEXT NOT NULL DEFAULT '',
    bank_name TEXT NOT NULL DEFAULT '',
    bank_account TEXT NOT NULL DEFAULT '',
    bank_ifsc TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, code)
);

CREATE TABLE IF NOT EXISTS attendance (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    month TEXT NOT NULL,
    paid_days REAL NOT NULL DEFAULT 0,
    leave_days REAL NOT NULL DEFAULT 0,
    UNIQUE(employee_id, month)
);

CREATE TABLE IF NOT EXISTS payroll_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    month TEXT NOT NULL,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, month)
);

CREATE TABLE IF NOT EXISTS payroll_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    payroll_run_id INTEGER NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE RESTRICT,
    paid_days REAL NOT NULL,
    leave_days REAL NOT NULL DEFAULT 0,
    basic_pay INTEGER NOT NULL DEFAULT 0,
    gross_earnings INTEGER NOT NULL DEFAULT 0,
    total_deductions INTEGER NOT NULL DEFAULT 0,
    net_pay INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS payroll_line_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    payroll_line_id INTEGER NOT NULL REFERENCES payroll_lines(id) ON DELETE CASCADE,
    pay_head_id INTEGER NOT NULL REFERENCES pay_heads(id) ON DELETE RESTRICT,
    pay_head_name TEXT NOT NULL,
    kind TEXT NOT NULL,
    statutory TEXT NOT NULL DEFAULT 'none',
    amount INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pay_heads_company ON pay_heads(company_id);
CREATE INDEX IF NOT EXISTS idx_employees_company ON employees(company_id);
CREATE INDEX IF NOT EXISTS idx_attendance_month ON attendance(company_id, month);
CREATE INDEX IF NOT EXISTS idx_payroll_runs_company ON payroll_runs(company_id, month);
CREATE INDEX IF NOT EXISTS idx_payroll_lines_run ON payroll_lines(payroll_run_id);
CREATE INDEX IF NOT EXISTS idx_payroll_lines_emp ON payroll_lines(employee_id);
CREATE INDEX IF NOT EXISTS idx_payroll_items_line ON payroll_line_items(payroll_line_id);

CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    role TEXT NOT NULL CHECK(role IN ('owner','operator','viewer')),
    password_hash TEXT NOT NULL,
    password_salt TEXT NOT NULL,
    recovery_hash TEXT NOT NULL DEFAULT '',
    recovery_salt TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS bank_statement_applied (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    ledger_id INTEGER NOT NULL,
    file_name TEXT NOT NULL,
    row_number INTEGER NOT NULL,
    matched_entry_id INTEGER NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(company_id, ledger_id, file_name, row_number)
);
"#;

/// Columns added after v0.1.0 (GST phase). Applied to existing databases.
const MIGRATIONS: &[(&str, &str, &str)] = &[
    ("users", "recovery_hash", "TEXT NOT NULL DEFAULT ''"),
    ("users", "recovery_salt", "TEXT NOT NULL DEFAULT ''"),
    ("companies", "state", "TEXT NOT NULL DEFAULT ''"),
    ("companies", "gstin", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "gstin", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "state", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "gst_type", "TEXT NULL"),
    ("stock_items", "hsn", "TEXT NOT NULL DEFAULT ''"),
    ("stock_items", "gst_rate", "REAL NOT NULL DEFAULT 0"),
    ("vouchers", "taxable_value", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "cgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "sgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "igst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "is_interstate", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "hsn", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_items", "gst_rate", "REAL NOT NULL DEFAULT 0"),
    ("voucher_items", "cgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "sgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "igst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_charges", "gst_rate", "REAL NOT NULL DEFAULT 0"),
    ("voucher_charges", "cgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_charges", "sgst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_charges", "igst_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("pay_heads", "employer_paid", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "ref_voucher_id", "INTEGER NULL"),
    ("voucher_items", "ref_item_id", "INTEGER NULL"),
    ("ledgers", "address", "TEXT NOT NULL DEFAULT ''"),
    ("companies", "lock_date", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "credit_days", "INTEGER NOT NULL DEFAULT 0"),
    ("vouchers", "due_date", "TEXT NOT NULL DEFAULT ''"),
    ("vouchers", "instrument_type", "TEXT NOT NULL DEFAULT ''"),
    ("vouchers", "instrument_no", "TEXT NOT NULL DEFAULT ''"),
    ("vouchers", "instrument_date", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "bank_name", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "bank_account", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "bank_ifsc", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "bank_branch", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_entries", "reconciled", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_entries", "cleared_date", "TEXT NOT NULL DEFAULT ''"),
    ("stock_items", "track_batches", "INTEGER NOT NULL DEFAULT 0"),
    ("stock_items", "reorder_level", "REAL NOT NULL DEFAULT 0"),
    ("voucher_items", "gross_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "discount_amount", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "batch_no", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_items", "expiry_date", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_items", "godown_id", "INTEGER NULL"),
    ("voucher_items", "to_godown_id", "INTEGER NULL"),
    ("companies", "cost_centres_enabled", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "item_role", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_entries", "cost_centre_id", "INTEGER NULL"),
    ("companies", "year_closed_until", "TEXT NOT NULL DEFAULT ''"),
    ("audit_log", "user_name", "TEXT NOT NULL DEFAULT ''"),
    ("ledgers", "interest_rate", "INTEGER NOT NULL DEFAULT 0"),
    ("ledgers", "interest_grace_days", "INTEGER NOT NULL DEFAULT 0"),
    ("voucher_items", "to_item_id", "INTEGER NULL"),
    ("voucher_items", "to_batch_no", "TEXT NOT NULL DEFAULT ''"),
    ("voucher_items", "to_expiry_date", "TEXT NOT NULL DEFAULT ''"),
];

fn table_columns(conn: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({})", table))?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn ensure_column(conn: &Connection, table: &str, column: &str, def: &str) -> rusqlite::Result<()> {
    let cols = table_columns(conn, table)?;
    if !cols.iter().any(|c| c == column) {
        conn.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} {}", table, column, def))?;
    }
    Ok(())
}

/// Make a folder private to the current user (mode 700 on Unix).
pub fn secure_dir(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Make a file private to the current user (mode 600 on Unix).
pub fn secure_file(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.exists() {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    init(&mut conn)?;
    secure_file(path);
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    secure_file(&std::path::PathBuf::from(wal));
    let mut shm = path.as_os_str().to_os_string();
    shm.push("-shm");
    secure_file(&std::path::PathBuf::from(shm));
    Ok(conn)
}

pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    init(&mut conn)?;
    Ok(conn)
}

/// Run SQLite integrity and foreign-key checks on the live database.
pub fn integrity_check(conn: &Connection) -> Result<(), String> {
    let result: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if result != "ok" {
        return Err(format!("Database integrity check failed: {}", result));
    }
    let mut stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|e| e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    if rows.next().map_err(|e| e.to_string())?.is_some() {
        return Err("Database foreign-key check failed. Some records point to missing rows.".into());
    }
    Ok(())
}

pub fn init(conn: &mut Connection) -> rusqlite::Result<()> {
    let schema = SCHEMA.replace("__VOUCHERS_TABLE__", VOUCHERS_TABLE_SQL);
    conn.execute_batch(&schema)?;
    for (table, column, def) in MIGRATIONS {
        ensure_column(conn, table, column, def)?;
    }
    migrate_voucher_types(conn)?;
    let _ = conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_vouchers_ref ON vouchers(ref_voucher_id);",
    );
    // Old sales and purchase bills have no due date yet. Bill date is the default.
    conn.execute(
        "UPDATE vouchers SET due_date = date WHERE due_date = '' AND voucher_type IN ('sales','purchase')",
        [],
    )?;
    migrate_inventory(conn)?;
    let _ = conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_audit_company_user ON audit_log(company_id, user_name);",
    );
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(())
}

/// Add a Main godown for every company that has none. Old stock lines move to it.
fn migrate_inventory(conn: &Connection) -> rusqlite::Result<()> {
    let companies: Vec<i64> = {
        let mut stmt = conn.prepare("SELECT id FROM companies")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out
    };
    for cid in companies {
        let has: i64 = conn.query_row(
            "SELECT COUNT(*) FROM godowns WHERE company_id = ?1",
            params![cid],
            |r| r.get(0),
        )?;
        if has == 0 {
            conn.execute(
                "INSERT OR IGNORE INTO godowns (company_id, name, is_primary) VALUES (?1, 'Main', 1)",
                params![cid],
            )?;
        }
        let main_id: Option<i64> = {
            use rusqlite::OptionalExtension;
            conn.query_row(
                "SELECT id FROM godowns WHERE company_id = ?1 ORDER BY is_primary DESC, id ASC LIMIT 1",
                params![cid],
                |r| r.get(0),
            )
            .optional()?
        };
        if let Some(gid) = main_id {
            conn.execute(
                "UPDATE voucher_items SET godown_id = ?1
                 WHERE godown_id IS NULL AND voucher_id IN (SELECT id FROM vouchers WHERE company_id = ?2)",
                params![gid, cid],
            )?;
            conn.execute(
                "UPDATE voucher_items SET gross_amount = amount
                 WHERE gross_amount = 0 AND amount <> 0 AND voucher_id IN (SELECT id FROM vouchers WHERE company_id = ?1)",
                params![cid],
            )?;
        }
    }
    Ok(())
}

/// Older databases have a CHECK on vouchers.voucher_type without return types.
/// SQLite cannot alter a CHECK constraint, so rebuild the table once and copy all rows.
fn migrate_voucher_types(conn: &mut Connection) -> rusqlite::Result<()> {
    let sql: Option<String> = {
        use rusqlite::OptionalExtension;
        conn.query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'vouchers'",
            [],
            |r| r.get(0),
        )
        .optional()?
    };
    let needs_rebuild = match sql {
        Some(s) => {
            !s.contains("sales_return") || !s.contains("stock_journal") || !s.contains("manufacturing_journal") || !s.contains("'payroll'")
        }
        None => false,
    };
    if !needs_rebuild {
        return Ok(());
    }
    conn.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA legacy_alter_table = ON;")?;
    let result = (|| -> rusqlite::Result<()> {
        let tx = conn.transaction()?;
        tx.execute_batch("ALTER TABLE vouchers RENAME TO vouchers_old;")?;
        tx.execute_batch(VOUCHERS_TABLE_SQL)?;
        tx.execute_batch(
            "INSERT INTO vouchers (id, company_id, voucher_type, voucher_no, date, narration,
                party_ledger_id, item_ledger_id, ref_voucher_id, taxable_value, cgst_amount,
                sgst_amount, igst_amount, is_interstate, due_date, instrument_type,
                instrument_no, instrument_date, created_at, updated_at)
             SELECT id, company_id, voucher_type, voucher_no, date, narration,
                party_ledger_id, item_ledger_id, ref_voucher_id, taxable_value, cgst_amount,
                sgst_amount, igst_amount, is_interstate, due_date, instrument_type,
                instrument_no, instrument_date, created_at, updated_at
             FROM vouchers_old;",
        )?;
        tx.execute_batch("DROP TABLE vouchers_old;")?;
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_vouchers_company_date ON vouchers(company_id, date);",
        )?;
        tx.commit()
    })();
    conn.execute_batch("PRAGMA legacy_alter_table = OFF; PRAGMA foreign_keys = ON;")?;
    result
}

/// Seed the primary groups, a primary stock group and a default unit for a new company.
pub fn seed_company(conn: &Connection, company_id: i64) -> rusqlite::Result<()> {
    for (key, name, nature, sort_order) in PRIMARY_GROUPS {
        conn.execute(
            "INSERT INTO groups (company_id, name, nature, is_primary, system_key, sort_order)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)",
            params![company_id, name, nature, key, sort_order],
        )?;
    }
    conn.execute(
        "INSERT INTO stock_groups (company_id, name, is_primary) VALUES (?1, 'Primary', 1)",
        params![company_id],
    )?;
    conn.execute(
        "INSERT INTO units (company_id, name, decimals) VALUES (?1, 'Nos', 0)",
        params![company_id],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO godowns (company_id, name, is_primary) VALUES (?1, 'Main', 1)",
        params![company_id],
    )?;
    Ok(())
}
