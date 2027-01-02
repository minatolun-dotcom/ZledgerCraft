use crate::db;
use crate::models::*;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub fn db_err(e: rusqlite::Error) -> String {
    e.to_string()
}

pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y: u32 = s[0..4].parse().unwrap_or(0);
    let m: u32 = s[5..7].parse().unwrap_or(0);
    let d: u32 = s[8..10].parse().unwrap_or(0);
    if y == 0 || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => return false,
    };
    d <= days
}

pub fn fy_end_for(books_from: &str) -> String {
    let y: i32 = books_from
        .get(0..4)
        .and_then(|s| s.parse().ok())
        .unwrap_or(2026);
    let m: u32 = books_from
        .get(5..7)
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    if m >= 4 {
        format!("{:04}-03-31", y + 1)
    } else {
        format!("{:04}-03-31", y)
    }
}

pub fn prev_day(conn: &Connection, date: &str) -> String {
    conn.query_row("SELECT date(?1, '-1 day')", params![date], |r| {
        r.get::<_, Option<String>>(0)
    })
    .ok()
    .flatten()
    .unwrap_or_else(|| date.to_string())
}

pub fn add_days(conn: &Connection, date: &str, days: i64) -> String {
    conn.query_row(
        "SELECT date(?1, ?2)",
        params![date, format!("+{} days", days)],
        |r| r.get::<_, Option<String>>(0),
    )
    .ok()
    .flatten()
    .unwrap_or_else(|| date.to_string())
}

pub fn bill_due_date(conn: &Connection, date: &str, party_ledger_id: i64) -> Result<String, String> {
    let days: i64 = conn
        .query_row(
            "SELECT credit_days FROM ledgers WHERE id = ?1",
            params![party_ledger_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .unwrap_or(0);
    Ok(add_days(conn, date, days))
}

pub fn money(paise: i64) -> String {
    format!("{:.2}", paise as f64 / 100.0)
}

pub fn valid_gstin(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 15 {
        return false;
    }
    (0..2).all(|i| b[i].is_ascii_digit())
        && (2..7).all(|i| b[i].is_ascii_uppercase())
        && (7..11).all(|i| b[i].is_ascii_digit())
        && b[11].is_ascii_uppercase()
        && b[12].is_ascii_alphanumeric()
        && b[13] == b'Z'
        && b[14].is_ascii_alphanumeric()
}

pub fn normalize_gstin(input: &str) -> Result<String, String> {
    let g = input.trim().to_uppercase();
    if g.is_empty() {
        return Ok(g);
    }
    if g.len() > 15 {
        return Err("GSTIN must be 15 characters, like 27ABCDE1234F1Z5.".into());
    }
    if !valid_gstin(&g) {
        return Err("GSTIN must be 15 characters, like 27ABCDE1234F1Z5.".into());
    }
    Ok(g)
}

fn normalize_state(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.chars().count() > 60 {
        return Err("State name is too long.".into());
    }
    Ok(s.to_string())
}

fn normalize_gst_type(input: Option<&str>) -> Result<Option<String>, String> {
    let t = input.unwrap_or("").trim().to_lowercase();
    match t.as_str() {
        "" | "none" => Ok(None),
        "cgst" | "sgst" | "igst" => Ok(Some(t)),
        _ => Err("GST tax ledger type must be CGST, SGST or IGST.".into()),
    }
}

fn normalize_credit_days(input: Option<i64>) -> Result<i64, String> {
    let d = input.unwrap_or(0);
    if !(0..=365).contains(&d) {
        return Err("Credit days must be between 0 and 365.".into());
    }
    Ok(d)
}

fn normalize_interest_rate(input: Option<i64>) -> Result<i64, String> {
    let r = input.unwrap_or(0);
    if !(0..=10_000).contains(&r) {
        return Err("Interest rate must be between 0 and 100.".into());
    }
    Ok(r)
}

fn normalize_grace_days(input: Option<i64>) -> Result<i64, String> {
    let d = input.unwrap_or(0);
    if !(0..=365).contains(&d) {
        return Err("Grace days must be between 0 and 365.".into());
    }
    Ok(d)
}

fn valid_ifsc(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 11
        && (0..4).all(|i| b[i].is_ascii_uppercase())
        && b[4] == b'0'
        && (5..11).all(|i| b[i].is_ascii_uppercase() || b[i].is_ascii_digit())
}

fn normalize_bank_fields(input: &LedgerInput) -> Result<(String, String, String, String), String> {
    let name = input.bank_name.as_deref().unwrap_or("").trim().to_string();
    if name.chars().count() > 100 {
        return Err("Bank name is too long (max 100 characters).".into());
    }
    let account = input.bank_account.as_deref().unwrap_or("").trim().to_string();
    if account.chars().count() > 40 {
        return Err("Account number is too long (max 40 characters).".into());
    }
    let branch = input.bank_branch.as_deref().unwrap_or("").trim().to_string();
    if branch.chars().count() > 100 {
        return Err("Branch name is too long (max 100 characters).".into());
    }
    let ifsc = input.bank_ifsc.as_deref().unwrap_or("").trim().to_uppercase();
    if !ifsc.is_empty() && !valid_ifsc(&ifsc) {
        return Err("IFSC must be 11 characters, like SBIN0001234.".into());
    }
    Ok((name, account, ifsc, branch))
}

fn normalize_instrument(vtype: &str, input: &VoucherInput) -> Result<(String, String, String), String> {
    let itype = input.instrument_type.as_deref().unwrap_or("").trim().to_lowercase();
    let ino = input.instrument_no.as_deref().unwrap_or("").trim().to_string();
    let idate = input.instrument_date.as_deref().unwrap_or("").trim().to_string();
    if itype.is_empty() && ino.is_empty() && idate.is_empty() {
        return Ok((String::new(), String::new(), String::new()));
    }
    if !matches!(vtype, "payment" | "receipt" | "contra") {
        return Err("Instrument details are allowed only on Payment, Receipt and Contra vouchers.".into());
    }
    if itype.is_empty() {
        return Err("Select an instrument type.".into());
    }
    if !matches!(itype.as_str(), "cash" | "cheque" | "neft" | "rtgs" | "upi" | "card" | "other") {
        return Err("Select a valid instrument type.".into());
    }
    if itype == "cash" {
        if !ino.is_empty() || !idate.is_empty() {
            return Err("Cash does not take an instrument number or date.".into());
        }
        return Ok((itype, String::new(), String::new()));
    }
    if ino.is_empty() {
        return Err("Enter the instrument number.".into());
    }
    if ino.chars().count() > 60 {
        return Err("Instrument number is too long (max 60 characters).".into());
    }
    if !valid_date(&idate) {
        return Err("Enter a valid instrument date (YYYY-MM-DD).".into());
    }
    Ok((itype, ino, idate))
}

/// Split GST for a taxable amount. Intra-state: CGST + SGST (half each); inter-state: IGST.
pub fn gst_split(taxable: i64, rate: f64, interstate: bool) -> (i64, i64, i64) {
    if taxable == 0 || rate <= 0.0 {
        return (0, 0, 0);
    }
    if interstate {
        (0, 0, ((taxable as f64) * rate / 100.0).round() as i64)
    } else {
        let half = ((taxable as f64) * rate / 200.0).round() as i64;
        (half, half, 0)
    }
}

fn find_tax_ledger(conn: &Connection, company_id: i64, gst_type: &str) -> Result<i64, String> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM ledgers WHERE company_id = ?1 AND gst_type = ?2 ORDER BY id LIMIT 1",
            params![company_id, gst_type],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    id.ok_or_else(|| {
        let label = match gst_type {
            "cgst" => "CGST",
            "sgst" => "SGST",
            "igst" => "IGST",
            _ => "GST",
        };
        format!(
            "No {} tax ledger found. Create a ledger under Duties & Taxes and set its GST Tax Ledger type to {}.",
            label, label
        )
    })
}

fn clean_name(s: &str, what: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(format!("{} name is required.", what));
    }
    if t.chars().count() > 80 {
        return Err(format!("{} name is too long.", what));
    }
    Ok(t.to_string())
}

pub(crate) fn audit(
    conn: &Connection,
    company_id: i64,
    action: &str,
    entity: &str,
    entity_id: Option<i64>,
    detail: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO audit_log (company_id, user_name, action, entity, entity_id, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![company_id, crate::auth::current_user(), action, entity, entity_id, detail],
    )
    .map_err(db_err)?;
    Ok(())
}

// ---------------- Companies ----------------

fn map_company(row: &rusqlite::Row) -> rusqlite::Result<Company> {
    let books_from: String = row.get(2)?;
    let fy_end = fy_end_for(&books_from);
    Ok(Company {
        id: row.get(0)?,
        name: row.get(1)?,
        books_from,
        fy_end,
        address: row.get(3)?,
        currency: row.get(4)?,
        state: row.get(6)?,
        gstin: row.get(7)?,
        created_at: row.get(5)?,
        lock_date: row.get(8)?,
        cost_centres_enabled: row.get::<_, i64>(9)? != 0,
        year_closed_until: row.get(10)?,
    })
}

pub fn list_companies(conn: &Connection) -> Result<Vec<Company>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, books_from, address, currency, created_at, state, gstin, lock_date, cost_centres_enabled, year_closed_until FROM companies ORDER BY name COLLATE NOCASE")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| map_company(r))
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn get_company(conn: &Connection, company_id: i64) -> Result<Company, String> {
    conn.query_row(
        "SELECT id, name, books_from, address, currency, created_at, state, gstin, lock_date, cost_centres_enabled, year_closed_until FROM companies WHERE id = ?1",
        params![company_id],
        |r| map_company(r),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Company not found.".to_string())
}

pub fn company_books_from(conn: &Connection, company_id: i64) -> Result<String, String> {
    conn.query_row(
        "SELECT books_from FROM companies WHERE id = ?1",
        params![company_id],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Company not found.".to_string())
}

pub fn company_lock_date(conn: &Connection, company_id: i64) -> Result<String, String> {
    conn.query_row(
        "SELECT lock_date FROM companies WHERE id = ?1",
        params![company_id],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Company not found.".to_string())
}

fn locked_error(lock_date: &str) -> String {
    format!(
        "Books are locked up to {}. Change the lock date first.",
        lock_date
    )
}

pub fn set_lock_date(conn: &mut Connection, company_id: i64, lock_date: &str) -> Result<Company, String> {
    let company = get_company(conn, company_id)?;
    let new_lock = lock_date.trim().to_string();
    if !new_lock.is_empty() {
        if !valid_date(&new_lock) {
            return Err("Enter a valid lock date (YYYY-MM-DD).".into());
        }
        if new_lock < company.books_from {
            return Err("Lock date cannot be before the books beginning date.".into());
        }
    }
    if !company.year_closed_until.is_empty()
        && (new_lock.is_empty() || new_lock < company.year_closed_until)
    {
        return Err(format!(
            "Closed year is locked up to {}. The lock date cannot move before that date.",
            company.year_closed_until
        ));
    }
    let old_txt = if company.lock_date.is_empty() {
        "none".to_string()
    } else {
        company.lock_date.clone()
    };
    let new_txt = if new_lock.is_empty() {
        "none".to_string()
    } else {
        new_lock.clone()
    };
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE companies SET lock_date = ?1 WHERE id = ?2",
        params![new_lock, company_id],
    )
    .map_err(db_err)?;
    audit(
        &tx,
        company_id,
        "update",
        "lock_date",
        Some(company_id),
        &format!("{} -> {}", old_txt, new_txt),
    )?;
    tx.commit().map_err(db_err)?;
    get_company(conn, company_id)
}

pub fn create_company(conn: &mut Connection, input: &CompanyInput) -> Result<Company, String> {
    let name = clean_name(&input.name, "Company")?;
    if !valid_date(&input.books_from) {
        return Err("Enter a valid books beginning date (YYYY-MM-DD).".into());
    }
    let address = input.address.clone().unwrap_or_default().trim().to_string();
    let currency = input
        .currency
        .clone()
        .unwrap_or_else(|| "₹".to_string())
        .trim()
        .to_string();
    let currency = if currency.is_empty() { "₹".to_string() } else { currency };
    let state = normalize_state(input.state.as_deref().unwrap_or(""))?;
    let gstin = normalize_gstin(input.gstin.as_deref().unwrap_or(""))?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM companies WHERE name = ?1 COLLATE NOCASE",
            params![name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A company named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO companies (name, books_from, address, currency, state, gstin) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![name, input.books_from, address, currency, state, gstin],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    db::seed_company(&tx, id).map_err(db_err)?;
    audit(
        &tx,
        id,
        "create",
        "company",
        Some(id),
        &format!("Company '{}' created, books from {}", name, input.books_from),
    )?;
    tx.commit().map_err(db_err)?;
    get_company(conn, id)
}

pub fn delete_company(conn: &mut Connection, company_id: i64) -> Result<(), String> {
    let company = get_company(conn, company_id)?;
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "DELETE FROM voucher_items WHERE voucher_id IN (SELECT id FROM vouchers WHERE company_id = ?1)",
        params![company_id],
    )
    .map_err(db_err)?;
    tx.execute(
        "DELETE FROM voucher_entries WHERE voucher_id IN (SELECT id FROM vouchers WHERE company_id = ?1)",
        params![company_id],
    )
    .map_err(db_err)?;
    tx.execute("DELETE FROM vouchers WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM stock_items WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM ledgers WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM groups WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM stock_groups WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM units WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM audit_log WHERE company_id = ?1", params![company_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM companies WHERE id = ?1", params![company_id])
        .map_err(db_err)?;
    audit(&tx, 0, "delete", "company", Some(company_id), &format!("Company '{}'", company.name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Groups ----------------

pub fn list_groups(conn: &Connection, company_id: i64) -> Result<Vec<Group>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT g.id, g.company_id, g.name, g.primary_id, p.name, g.nature, g.is_primary, g.system_key
             FROM groups g LEFT JOIN groups p ON p.id = g.primary_id
             WHERE g.company_id = ?1
             ORDER BY g.is_primary DESC, g.sort_order ASC, g.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(Group {
                id: r.get(0)?,
                company_id: r.get(1)?,
                name: r.get(2)?,
                primary_id: r.get(3)?,
                primary_name: r.get(4)?,
                nature: r.get(5)?,
                is_primary: r.get::<_, i64>(6)? != 0,
                system_key: r.get(7)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_group(conn: &mut Connection, input: &GroupInput) -> Result<Group, String> {
    let name = clean_name(&input.name, "Group")?;
    let parent: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT company_id, nature, is_primary FROM groups WHERE id = ?1",
            params![input.primary_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (pc, nature, is_primary) = parent.ok_or_else(|| "Select a primary group.".to_string())?;
    if pc != input.company_id || is_primary == 0 {
        return Err("A custom group must be under a primary group of the same company.".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM groups WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A group named '{}' already exists.", name));
    }
    let sort_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 10 FROM groups WHERE company_id = ?1 AND is_primary = 0",
            params![input.company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let sort_order = 1000 + sort_order;
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO groups (company_id, name, primary_id, nature, is_primary, system_key, sort_order)
         VALUES (?1, ?2, ?3, ?4, 0, NULL, ?5)",
        params![input.company_id, name, input.primary_id, nature, sort_order],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "group", Some(id), &format!("Group '{}'", name))?;
    tx.commit().map_err(db_err)?;
    list_groups(conn, input.company_id)?
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| "Group not found after save.".to_string())
}

pub fn delete_group(conn: &mut Connection, group_id: i64) -> Result<(), String> {
    let row: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT company_id, name, is_primary FROM groups WHERE id = ?1",
            params![group_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, name, is_primary) = row.ok_or_else(|| "Group not found.".to_string())?;
    if is_primary != 0 {
        return Err("Primary groups cannot be deleted.".into());
    }
    let ledgers: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledgers WHERE group_id = ?1",
            params![group_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if ledgers > 0 {
        return Err(format!("Cannot delete '{}': it has ledgers. Move or delete them first.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM groups WHERE id = ?1", params![group_id])
        .map_err(db_err)?;
    audit(&tx, company_id, "delete", "group", Some(group_id), &format!("Group '{}'", name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Ledgers ----------------

const LEDGER_SELECT: &str = "SELECT l.id, l.company_id, l.name, l.group_id, g.name,
        CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END AS eff_key,
        g.nature, l.opening_balance, l.gstin, l.state, l.gst_type, l.address,
        l.credit_days, l.bank_name, l.bank_account, l.bank_ifsc, l.bank_branch, l.interest_rate, l.interest_grace_days
    FROM ledgers l
    JOIN groups g ON g.id = l.group_id
    LEFT JOIN groups pg ON pg.id = g.primary_id";

fn map_ledger(row: &rusqlite::Row) -> rusqlite::Result<Ledger> {
    let key: Option<String> = row.get(5)?;
    let is_cash = key.as_deref() == Some("cash");
    let is_bank = key.as_deref() == Some("bank");
    Ok(Ledger {
        id: row.get(0)?,
        company_id: row.get(1)?,
        name: row.get(2)?,
        group_id: row.get(3)?,
        group_name: row.get(4)?,
        group_key: key,
        nature: row.get(6)?,
        opening_balance: row.get(7)?,
        is_cash,
        is_bank,
        gstin: row.get(8)?,
        state: row.get(9)?,
        gst_type: row.get(10)?,
        address: row.get(11)?,
        credit_days: row.get(12)?,
        bank_name: row.get(13)?,
        bank_account: row.get(14)?,
        bank_ifsc: row.get(15)?,
        bank_branch: row.get(16)?,
        interest_rate: row.get(17)?,
        interest_grace_days: row.get(18)?,
    })
}

pub fn list_ledgers(conn: &Connection, company_id: i64) -> Result<Vec<Ledger>, String> {
    let sql = format!(
        "{} WHERE l.company_id = ?1 ORDER BY g.sort_order ASC, g.name COLLATE NOCASE, l.name COLLATE NOCASE",
        LEDGER_SELECT
    );
    let mut stmt = conn.prepare(&sql).map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| map_ledger(r))
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn get_ledger(conn: &Connection, ledger_id: i64) -> Result<Ledger, String> {
    let sql = format!("{} WHERE l.id = ?1", LEDGER_SELECT);
    conn.query_row(&sql, params![ledger_id], |r| map_ledger(r))
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| "Ledger not found.".to_string())
}

fn validate_ledger_group(conn: &Connection, company_id: i64, group_id: i64) -> Result<(Option<String>, String), String> {
    let row: Option<(i64, Option<String>, String)> = conn
        .query_row(
            "SELECT g.company_id, CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END, g.name
             FROM groups g LEFT JOIN groups pg ON pg.id = g.primary_id WHERE g.id = ?1",
            params![group_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (gc, key, gname) = row.ok_or_else(|| "Select a ledger group.".to_string())?;
    if gc != company_id {
        return Err("Ledger group must belong to the same company.".into());
    }
    if key.as_deref() == Some("stock_in_hand") {
        return Err(format!(
            "'{}' is maintained automatically. Pick another group.",
            gname
        ));
    }
    Ok((key, gname))
}

struct LedgerValues {
    company_id: i64,
    name: String,
    group_id: i64,
    opening_balance: i64,
    gstin: String,
    state: String,
    gst_type: Option<String>,
    address: String,
    credit_days: i64,
    bank_name: String,
    bank_account: String,
    bank_ifsc: String,
    bank_branch: String,
    interest_rate: i64,
    interest_grace_days: i64,
}

/// Validate a ledger input against the company and other ledgers.
fn prepare_ledger(
    conn: &Connection,
    input: &LedgerInput,
    exclude_id: Option<i64>,
) -> Result<LedgerValues, String> {
    let name = clean_name(&input.name, "Ledger")?;
    let (eff_key, _) = validate_ledger_group(conn, input.company_id, input.group_id)?;
    let gst_type = normalize_gst_type(input.gst_type.as_deref())?;
    if gst_type.is_some() && eff_key.as_deref() != Some("duties_taxes") {
        return Err("GST tax ledgers must be under Duties & Taxes. Pick another group or clear the GST tax ledger type.".into());
    }
    let gstin = normalize_gstin(input.gstin.as_deref().unwrap_or(""))?;
    let state = normalize_state(input.state.as_deref().unwrap_or(""))?;
    let address = input.address.as_deref().unwrap_or("").trim().to_string();
    let credit_days = normalize_credit_days(input.credit_days)?;
    let interest_rate = normalize_interest_rate(input.interest_rate)?;
    let interest_grace_days = normalize_grace_days(input.interest_grace_days)?;
    let (bank_name, bank_account, bank_ifsc, bank_branch) = normalize_bank_fields(input)?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledgers WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE AND id <> ?3",
            params![input.company_id, name, exclude_id.unwrap_or(-1)],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A ledger named '{}' already exists.", name));
    }
    if let Some(gt) = &gst_type {
        let dup: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM ledgers WHERE company_id = ?1 AND gst_type = ?2 AND id <> ?3",
                params![input.company_id, gt, exclude_id.unwrap_or(-1)],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if dup > 0 {
            return Err(format!("A {} tax ledger already exists in this company.", gt.to_uppercase()));
        }
    }
    Ok(LedgerValues {
        company_id: input.company_id,
        name,
        group_id: input.group_id,
        opening_balance: input.opening_balance,
        gstin,
        state,
        gst_type,
        address,
        credit_days,
        bank_name,
        bank_account,
        bank_ifsc,
        bank_branch,
        interest_rate,
        interest_grace_days,
    })
}

fn insert_ledger(conn: &Connection, v: &LedgerValues) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO ledgers (company_id, name, group_id, opening_balance, gstin, state, gst_type, address, credit_days, bank_name, bank_account, bank_ifsc, bank_branch, interest_rate, interest_grace_days) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![v.company_id, v.name, v.group_id, v.opening_balance, v.gstin, v.state, v.gst_type, v.address, v.credit_days, v.bank_name, v.bank_account, v.bank_ifsc, v.bank_branch, v.interest_rate, v.interest_grace_days],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    audit(conn, v.company_id, "create", "ledger", Some(id), &format!("Ledger '{}'", v.name))?;
    Ok(id)
}

pub fn create_ledger(conn: &mut Connection, input: &LedgerInput) -> Result<Ledger, String> {
    let tx = conn.transaction().map_err(db_err)?;
    let values = prepare_ledger(&tx, input, None)?;
    let id = insert_ledger(&tx, &values)?;
    audit(&tx, values.company_id, "create", "ledger", Some(id), &format!("Ledger '{}'", values.name))?;
    tx.commit().map_err(db_err)?;
    get_ledger(conn, id)
}

pub fn update_ledger(conn: &mut Connection, ledger_id: i64, input: &LedgerInput) -> Result<Ledger, String> {
    let existing = get_ledger(conn, ledger_id)?;
    if existing.company_id != input.company_id {
        return Err("Company does not match the ledger.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    let v = prepare_ledger(&tx, input, Some(ledger_id))?;
    tx.execute(
        "UPDATE ledgers SET name = ?1, group_id = ?2, opening_balance = ?3, gstin = ?4, state = ?5, gst_type = ?6, address = ?7, credit_days = ?8, bank_name = ?9, bank_account = ?10, bank_ifsc = ?11, bank_branch = ?12, interest_rate = ?13, interest_grace_days = ?14 WHERE id = ?15",
        params![v.name, v.group_id, v.opening_balance, v.gstin, v.state, v.gst_type, v.address, v.credit_days, v.bank_name, v.bank_account, v.bank_ifsc, v.bank_branch, v.interest_rate, v.interest_grace_days, ledger_id],
    )
    .map_err(db_err)?;
    audit(&tx, input.company_id, "update", "ledger", Some(ledger_id), &format!("Ledger '{}'", v.name))?;
    tx.commit().map_err(db_err)?;
    get_ledger(conn, ledger_id)
}

pub fn delete_ledger(conn: &mut Connection, ledger_id: i64) -> Result<(), String> {
    let ledger = get_ledger(conn, ledger_id)?;
    let used_entries: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM voucher_entries WHERE ledger_id = ?1",
            params![ledger_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let used_vouchers: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE party_ledger_id = ?1 OR item_ledger_id = ?1",
            params![ledger_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used_entries > 0 || used_vouchers > 0 {
        return Err(format!(
            "Cannot delete '{}': it is used in vouchers. Delete those vouchers first.",
            ledger.name
        ));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM ledgers WHERE id = ?1", params![ledger_id])
        .map_err(db_err)?;
    audit(&tx, ledger.company_id, "delete", "ledger", Some(ledger_id), &format!("Ledger '{}'", ledger.name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Stock groups ----------------

pub fn list_stock_groups(conn: &Connection, company_id: i64) -> Result<Vec<StockGroup>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, company_id, name, is_primary FROM stock_groups WHERE company_id = ?1
             ORDER BY is_primary DESC, name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(StockGroup {
                id: r.get(0)?,
                company_id: r.get(1)?,
                name: r.get(2)?,
                is_primary: r.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_stock_group(conn: &mut Connection, input: &StockGroupInput) -> Result<StockGroup, String> {
    let name = clean_name(&input.name, "Stock group")?;
    if name.eq_ignore_ascii_case("primary") {
        return Err("'Primary' is reserved.".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stock_groups WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A stock group named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO stock_groups (company_id, name, is_primary) VALUES (?1, ?2, 0)",
        params![input.company_id, name],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "stock_group", Some(id), &format!("Stock group '{}'", name))?;
    tx.commit().map_err(db_err)?;
    list_stock_groups(conn, input.company_id)?
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| "Stock group not found after save.".to_string())
}

pub fn delete_stock_group(conn: &mut Connection, group_id: i64) -> Result<(), String> {
    let row: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT company_id, name, is_primary FROM stock_groups WHERE id = ?1",
            params![group_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, name, is_primary) = row.ok_or_else(|| "Stock group not found.".to_string())?;
    if is_primary != 0 {
        return Err("The Primary stock group cannot be deleted.".into());
    }
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stock_items WHERE stock_group_id = ?1",
            params![group_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!("Cannot delete '{}': stock items use it.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM stock_groups WHERE id = ?1", params![group_id])
        .map_err(db_err)?;
    audit(&tx, company_id, "delete", "stock_group", Some(group_id), &format!("Stock group '{}'", name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Units ----------------

pub fn list_units(conn: &Connection, company_id: i64) -> Result<Vec<Unit>, String> {
    let mut stmt = conn
        .prepare("SELECT id, company_id, name, decimals FROM units WHERE company_id = ?1 ORDER BY name COLLATE NOCASE")
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(Unit {
                id: r.get(0)?,
                company_id: r.get(1)?,
                name: r.get(2)?,
                decimals: r.get(3)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_unit(conn: &mut Connection, input: &UnitInput) -> Result<Unit, String> {
    let name = clean_name(&input.name, "Unit")?;
    if !(0..=4).contains(&input.decimals) {
        return Err("Unit decimals must be between 0 and 4.".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM units WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A unit named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO units (company_id, name, decimals) VALUES (?1, ?2, ?3)",
        params![input.company_id, name, input.decimals],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "unit", Some(id), &format!("Unit '{}'", name))?;
    tx.commit().map_err(db_err)?;
    list_units(conn, input.company_id)?
        .into_iter()
        .find(|u| u.id == id)
        .ok_or_else(|| "Unit not found after save.".to_string())
}

pub fn delete_unit(conn: &mut Connection, unit_id: i64) -> Result<(), String> {
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT company_id, name FROM units WHERE id = ?1",
            params![unit_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, name) = row.ok_or_else(|| "Unit not found.".to_string())?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stock_items WHERE unit_id = ?1",
            params![unit_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!("Cannot delete '{}': stock items use it.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM units WHERE id = ?1", params![unit_id])
        .map_err(db_err)?;
    audit(&tx, company_id, "delete", "unit", Some(unit_id), &format!("Unit '{}'", name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Stock items ----------------

const STOCK_ITEM_SELECT: &str = "SELECT si.id, si.company_id, si.name, si.stock_group_id, sg.name, si.unit_id, u.name, u.decimals, si.opening_qty, si.opening_rate, si.hsn, si.gst_rate, si.track_batches, si.reorder_level
    FROM stock_items si
    JOIN stock_groups sg ON sg.id = si.stock_group_id
    JOIN units u ON u.id = si.unit_id";

fn map_stock_item(row: &rusqlite::Row) -> rusqlite::Result<StockItem> {
    let qty: f64 = row.get(8)?;
    let rate: i64 = row.get(9)?;
    Ok(StockItem {
        id: row.get(0)?,
        company_id: row.get(1)?,
        name: row.get(2)?,
        stock_group_id: row.get(3)?,
        stock_group_name: row.get(4)?,
        unit_id: row.get(5)?,
        unit_name: row.get(6)?,
        unit_decimals: row.get(7)?,
        opening_qty: qty,
        opening_rate: rate,
        opening_value: (qty * rate as f64).round() as i64,
        hsn: row.get(10)?,
        gst_rate: row.get(11)?,
        track_batches: row.get::<_, i64>(12)? != 0,
        reorder_level: row.get(13)?,
    })
}

pub fn list_stock_items(conn: &Connection, company_id: i64) -> Result<Vec<StockItem>, String> {
    let sql = format!(
        "{} WHERE si.company_id = ?1 ORDER BY si.name COLLATE NOCASE",
        STOCK_ITEM_SELECT
    );
    let mut stmt = conn.prepare(&sql).map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| map_stock_item(r))
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn get_stock_item(conn: &Connection, item_id: i64) -> Result<StockItem, String> {
    let sql = format!("{} WHERE si.id = ?1", STOCK_ITEM_SELECT);
    conn.query_row(&sql, params![item_id], |r| map_stock_item(r))
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| "Stock item not found.".to_string())
}

fn validate_stock_item(conn: &Connection, input: &StockItemInput) -> Result<(), String> {
    if !input.opening_qty.is_finite() || input.opening_qty < 0.0 {
        return Err("Opening quantity must be zero or more.".into());
    }
    if input.opening_qty > 1_000_000_000.0 {
        return Err("Opening quantity is too large.".into());
    }
    if input.opening_rate < 0 {
        return Err("Opening rate cannot be negative.".into());
    }
    let gst_rate = input.gst_rate.unwrap_or(0.0);
    if !gst_rate.is_finite() || !(0.0..=100.0).contains(&gst_rate) {
        return Err("GST rate must be between 0 and 100.".into());
    }
    if input.hsn.as_deref().unwrap_or("").trim().chars().count() > 20 {
        return Err("HSN/SAC code is too long (max 20 characters).".into());
    }
    let sg: Option<i64> = conn
        .query_row(
            "SELECT company_id FROM stock_groups WHERE id = ?1",
            params![input.stock_group_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    if sg != Some(input.company_id) {
        return Err("Select a stock group of the same company.".into());
    }
    let un: Option<i64> = conn
        .query_row(
            "SELECT company_id FROM units WHERE id = ?1",
            params![input.unit_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    if un != Some(input.company_id) {
        return Err("Select a unit of the same company.".into());
    }
    Ok(())
}

struct StockItemValues {
    company_id: i64,
    name: String,
    stock_group_id: i64,
    unit_id: i64,
    opening_qty: f64,
    opening_rate: i64,
    hsn: String,
    gst_rate: f64,
    track_batches: bool,
    reorder_level: f64,
}

fn prepare_stock_item(
    conn: &Connection,
    input: &StockItemInput,
    exclude_id: Option<i64>,
) -> Result<StockItemValues, String> {
    let name = clean_name(&input.name, "Stock item")?;
    validate_stock_item(conn, input)?;
    let reorder_level = input.reorder_level.unwrap_or(0.0);
    if !reorder_level.is_finite() || reorder_level < 0.0 {
        return Err("Reorder level must be zero or more.".into());
    }
    if reorder_level > 1_000_000_000.0 {
        return Err("Reorder level is too large.".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stock_items WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE AND id <> ?3",
            params![input.company_id, name, exclude_id.unwrap_or(-1)],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A stock item named '{}' already exists.", name));
    }
    Ok(StockItemValues {
        company_id: input.company_id,
        name,
        stock_group_id: input.stock_group_id,
        unit_id: input.unit_id,
        opening_qty: input.opening_qty,
        opening_rate: input.opening_rate,
        hsn: input.hsn.as_deref().unwrap_or("").trim().to_string(),
        gst_rate: input.gst_rate.unwrap_or(0.0),
        track_batches: input.track_batches.unwrap_or(false),
        reorder_level,
    })
}

fn insert_stock_item(conn: &Connection, v: &StockItemValues) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO stock_items (company_id, name, stock_group_id, unit_id, opening_qty, opening_rate, hsn, gst_rate, track_batches, reorder_level)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            v.company_id,
            v.name,
            v.stock_group_id,
            v.unit_id,
            v.opening_qty,
            v.opening_rate,
            v.hsn,
            v.gst_rate,
            if v.track_batches { 1 } else { 0 },
            v.reorder_level
        ],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    audit(conn, v.company_id, "create", "stock_item", Some(id), &format!("Stock item '{}'", v.name))?;
    Ok(id)
}

pub fn create_stock_item(conn: &mut Connection, input: &StockItemInput) -> Result<StockItem, String> {
    let tx = conn.transaction().map_err(db_err)?;
    let values = prepare_stock_item(&tx, input, None)?;
    let id = insert_stock_item(&tx, &values)?;
    audit(&tx, values.company_id, "create", "stock_item", Some(id), &format!("Stock item '{}'", values.name))?;
    tx.commit().map_err(db_err)?;
    get_stock_item(conn, id)
}

fn stock_item_has_vouchers(conn: &Connection, item_id: i64) -> Result<bool, String> {
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM voucher_items WHERE item_id = ?1 OR to_item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(used > 0)
}

fn stock_item_in_use(conn: &Connection, item_id: i64, opening_qty: f64) -> Result<bool, String> {
    if opening_qty > 0.0 {
        return Ok(true);
    }
    stock_item_has_vouchers(conn, item_id)
}

pub fn update_stock_item(conn: &mut Connection, item_id: i64, input: &StockItemInput) -> Result<StockItem, String> {
    let existing = get_stock_item(conn, item_id)?;
    if existing.company_id != input.company_id {
        return Err("Company does not match the stock item.".into());
    }
    let want_track = input.track_batches.unwrap_or(false);
    if want_track != existing.track_batches && stock_item_in_use(conn, item_id, existing.opening_qty)? {
        return Err(format!(
            "Cannot change Batch-wise stock for '{}': the item already has opening stock or vouchers.",
            existing.name
        ));
    }
    if input.unit_id != existing.unit_id && stock_item_in_use(conn, item_id, existing.opening_qty)? {
        return Err(format!(
            "Cannot change unit for '{}': the item already has opening stock or vouchers.",
            existing.name
        ));
    }
    if stock_item_has_vouchers(conn, item_id)? {
        if (input.opening_qty - existing.opening_qty).abs() > 1e-9 {
            return Err(format!(
                "Cannot change opening quantity for '{}': the item is used in vouchers.",
                existing.name
            ));
        }
        if input.opening_rate != existing.opening_rate {
            return Err(format!(
                "Cannot change opening rate for '{}': the item is used in vouchers.",
                existing.name
            ));
        }
    }
    let tx = conn.transaction().map_err(db_err)?;
    let v = prepare_stock_item(&tx, input, Some(item_id))?;
    tx.execute(
        "UPDATE stock_items SET name = ?1, stock_group_id = ?2, unit_id = ?3, opening_qty = ?4, opening_rate = ?5, hsn = ?6, gst_rate = ?7, track_batches = ?8, reorder_level = ?9 WHERE id = ?10",
        params![
            v.name,
            v.stock_group_id,
            v.unit_id,
            v.opening_qty,
            v.opening_rate,
            v.hsn,
            v.gst_rate,
            if v.track_batches { 1 } else { 0 },
            v.reorder_level,
            item_id
        ],
    )
    .map_err(db_err)?;
    audit(&tx, input.company_id, "update", "stock_item", Some(item_id), &format!("Stock item '{}'", v.name))?;
    tx.commit().map_err(db_err)?;
    get_stock_item(conn, item_id)
}

pub fn delete_stock_item(conn: &mut Connection, item_id: i64) -> Result<(), String> {
    let item = get_stock_item(conn, item_id)?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM voucher_items WHERE item_id = ?1 OR to_item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!(
            "Cannot delete '{}': it is used in vouchers. Delete those vouchers first.",
            item.name
        ));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM stock_items WHERE id = ?1", params![item_id])
        .map_err(db_err)?;
    audit(&tx, item.company_id, "delete", "stock_item", Some(item_id), &format!("Stock item '{}'", item.name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Godowns ----------------

pub fn list_godowns(conn: &Connection, company_id: i64) -> Result<Vec<Godown>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, company_id, name, is_primary FROM godowns
             WHERE company_id = ?1 ORDER BY is_primary DESC, name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(Godown {
                id: r.get(0)?,
                company_id: r.get(1)?,
                name: r.get(2)?,
                is_primary: r.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_godown(conn: &mut Connection, input: &GodownInput) -> Result<Godown, String> {
    let name = clean_name(&input.name, "Godown")?;
    if name.chars().count() > 50 {
        return Err("Godown name is too long (max 50 characters).".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM godowns WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A godown named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO godowns (company_id, name, is_primary) VALUES (?1, ?2, 0)",
        params![input.company_id, name],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "godown", Some(id), &format!("Godown '{}'", name))?;
    tx.commit().map_err(db_err)?;
    Ok(Godown {
        id,
        company_id: input.company_id,
        name,
        is_primary: false,
    })
}

pub fn delete_godown(conn: &mut Connection, godown_id: i64) -> Result<(), String> {
    let row: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT company_id, name, is_primary FROM godowns WHERE id = ?1",
            params![godown_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, name, is_primary) = row.ok_or_else(|| "Godown not found.".to_string())?;
    if is_primary != 0 {
        return Err("The primary godown cannot be deleted.".into());
    }
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM voucher_items WHERE godown_id = ?1 OR to_godown_id = ?1",
            params![godown_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!(
            "Cannot delete '{}': stock lines use it. Delete those vouchers first.",
            name
        ));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM godowns WHERE id = ?1", params![godown_id])
        .map_err(db_err)?;
    audit(&tx, company_id, "delete", "godown", Some(godown_id), &format!("Godown '{}'", name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

fn primary_godown(conn: &Connection, company_id: i64) -> Result<i64, String> {
    conn.query_row(
        "SELECT id FROM godowns WHERE company_id = ?1 ORDER BY is_primary DESC, id ASC LIMIT 1",
        params![company_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Select a valid godown.".to_string())
}

fn resolve_godown(conn: &Connection, company_id: i64, godown_id: Option<i64>) -> Result<i64, String> {
    match godown_id {
        None => primary_godown(conn, company_id),
        Some(gid) => {
            let c: Option<i64> = conn
                .query_row(
                    "SELECT company_id FROM godowns WHERE id = ?1",
                    params![gid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if c != Some(company_id) {
                return Err("Select a valid godown.".into());
            }
            Ok(gid)
        }
    }
}

fn godown_name(conn: &Connection, godown_id: i64) -> Result<String, String> {
    conn.query_row("SELECT name FROM godowns WHERE id = ?1", params![godown_id], |r| r.get(0))
        .optional()
        .map_err(db_err)
        .map(|o| o.unwrap_or_default())
}

fn clean_batch_no(input: &str) -> Result<String, String> {
    let b = input.trim();
    if b.chars().count() > 40 {
        return Err("Batch number is too long (max 40 characters).".into());
    }
    if b.chars().any(|c| c.is_control()) {
        return Err("Batch number has invalid characters.".into());
    }
    Ok(b.to_string())
}

fn check_expiry(input: &str) -> Result<String, String> {
    let e = input.trim();
    if e.is_empty() {
        return Ok(String::new());
    }
    if !valid_date(e) {
        return Err("Enter a valid expiry date (YYYY-MM-DD).".into());
    }
    Ok(e.to_string())
}

fn item_track_batches(conn: &Connection, item_id: i64) -> Result<bool, String> {
    let v: i64 = conn
        .query_row(
            "SELECT track_batches FROM stock_items WHERE id = ?1",
            params![item_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(v != 0)
}

/// Batch quantities available up to `as_on`, excluding one voucher (for edits).
/// Returns (batch_no, expiry_date, qty) in FEFO order: earliest expiry first, empty last.
fn batch_state(
    conn: &Connection,
    company_id: i64,
    item_id: i64,
    as_on: &str,
    exclude_voucher_id: Option<i64>,
) -> Result<Vec<(String, String, f64)>, String> {
    let opening: (f64,) = conn
        .query_row(
            "SELECT opening_qty FROM stock_items WHERE id = ?1 AND company_id = ?2",
            params![item_id, company_id],
            |r| Ok((r.get(0)?,)),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| "Select a stock item of this company.".to_string())?;
    let mut map: std::collections::HashMap<(String, String), f64> = std::collections::HashMap::new();
    if opening.0 > 1e-9 {
        map.insert(("Opening".to_string(), String::new()), opening.0);
    }
    let mut stmt = conn
        .prepare(
            "SELECT v.voucher_type, vi.qty, vi.batch_no, vi.expiry_date, vi.item_role,
                    COALESCE(rv.voucher_type, ''), vi.item_id, vi.to_item_id, vi.to_batch_no, vi.to_expiry_date
             FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
             LEFT JOIN voucher_items rvi ON rvi.id = vi.ref_item_id
             LEFT JOIN vouchers rv ON rv.id = rvi.voucher_id
             WHERE v.company_id = ?1 AND (vi.item_id = ?2 OR vi.to_item_id = ?2) AND v.date <= ?3
               AND (?4 IS NULL OR v.id <> ?4)
               AND v.voucher_type NOT IN ('sales_order','purchase_order')
             ORDER BY v.date ASC, v.id ASC, vi.position ASC, vi.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, item_id, as_on, exclude_voucher_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<i64>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
            ))
        })
        .map_err(db_err)?;
    for row in rows {
        let (vtype, qty, batch, expiry, role, ref_type, row_item, to_item, to_batch, to_expiry) =
            row.map_err(db_err)?;
        // A reclassified stock journal line adds quantity to the destination item and batch.
        if vtype == "stock_journal" {
            if to_item == Some(item_id) && row_item != item_id {
                let key = if item_track_batches(conn, item_id)? {
                    (to_batch.clone(), to_expiry.clone())
                } else {
                    (String::new(), String::new())
                };
                *map.entry(key).or_insert(0.0) += qty;
            }
            continue;
        }
        if matches!(vtype.as_str(), "sales" | "purchase")
            && matches!(ref_type.as_str(), "delivery_note" | "receipt_note")
        {
            continue;
        }
        let sign = match vtype.as_str() {
            "purchase" | "sales_return" | "receipt_note" => 1.0,
            "sales" | "purchase_return" | "delivery_note" => -1.0,
            "manufacturing_journal" => {
                if role == "produce" { 1.0 } else if role == "consume" { -1.0 } else { continue; }
            }
            _ => continue,
        };
        let batch = if batch.is_empty() && !item_track_batches(conn, item_id)? {
            String::new()
        } else {
            batch
        };
        *map.entry((batch, expiry)).or_insert(0.0) += sign * qty;
    }
    let mut out: Vec<(String, String, f64)> = map
        .into_iter()
        .filter(|(_, q)| *q > 1e-9)
        .map(|((b, e), q)| (b, e, q))
        .collect();
    out.sort_by(|a, b| {
        let ea = if a.1.is_empty() { "9999-12-31" } else { a.1.as_str() };
        let eb = if b.1.is_empty() { "9999-12-31" } else { b.1.as_str() };
        ea.cmp(eb)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    Ok(out)
}

fn godown_qty(
    conn: &Connection,
    company_id: i64,
    item_id: i64,
    godown_id: i64,
    batch_no: Option<&str>,
    as_on: &str,
    exclude_voucher_id: Option<i64>,
) -> Result<f64, String> {
    let primary = primary_godown(conn, company_id)?;
    let opening: (f64,) = conn
        .query_row(
            "SELECT opening_qty FROM stock_items WHERE id = ?1 AND company_id = ?2",
            params![item_id, company_id],
            |r| Ok((r.get(0)?,)),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| "Select a stock item of this company.".to_string())?;
    let mut qty = if godown_id == primary && batch_no.map(|b| b.is_empty() || b.eq_ignore_ascii_case("Opening")).unwrap_or(true) {
        opening.0
    } else {
        0.0
    };
    let mut stmt = conn
        .prepare(
            "SELECT v.voucher_type, vi.qty, vi.batch_no, vi.godown_id, vi.to_godown_id, vi.item_role,
                    COALESCE(rv.voucher_type, ''), vi.item_id, vi.to_item_id, vi.to_batch_no
             FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
             LEFT JOIN voucher_items rvi ON rvi.id = vi.ref_item_id
             LEFT JOIN vouchers rv ON rv.id = rvi.voucher_id
             WHERE v.company_id = ?1 AND (vi.item_id = ?2 OR vi.to_item_id = ?2) AND v.date <= ?3
               AND (?4 IS NULL OR v.id <> ?4)
               AND (vi.godown_id = ?5 OR vi.to_godown_id = ?5)
             ORDER BY v.date ASC, v.id ASC, vi.position ASC, vi.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, item_id, as_on, exclude_voucher_id, godown_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, String>(9)?,
            ))
        })
        .map_err(db_err)?;
    for row in rows {
        let (vtype, q, batch, from, to, role, ref_type, row_item, to_item, to_batch) =
            row.map_err(db_err)?;
        if matches!(vtype.as_str(), "sales" | "purchase")
            && matches!(ref_type.as_str(), "delivery_note" | "receipt_note")
        {
            continue;
        }
        let is_from = from == Some(godown_id);
        let is_to = to == Some(godown_id);
        let batch_ok = batch_no.map(|b| b.is_empty() || b.eq_ignore_ascii_case(&batch)).unwrap_or(true);
        match vtype.as_str() {
            "stock_journal" => {
                let same_item = to_item.is_none() || to_item == Some(row_item);
                if same_item {
                    if is_from && !is_to && batch_ok {
                        qty -= q;
                    } else if is_to && !is_from && batch_ok {
                        qty += q;
                    }
                } else if row_item == item_id && is_from && batch_ok {
                    qty -= q;
                } else if to_item == Some(item_id) && is_to {
                    let dest_batch_ok = batch_no
                        .map(|b| b.is_empty() || b.eq_ignore_ascii_case(&to_batch))
                        .unwrap_or(true);
                    if dest_batch_ok {
                        qty += q;
                    }
                }
            }
            "purchase" | "sales_return" | "receipt_note" if is_from && batch_ok => qty += q,
            "sales" | "purchase_return" | "delivery_note" if is_from && batch_ok => qty -= q,
            "manufacturing_journal" if batch_ok => {
                if role == "produce" && is_from {
                    qty += q;
                } else if role == "consume" && is_from {
                    qty -= q;
                }
            }
            _ => {}
        }
    }
    Ok(qty)
}

// ---------------- Vouchers ----------------

pub const VOUCHER_TYPES: &[&str] = &[
    "payment",
    "receipt",
    "contra",
    "journal",
    "sales",
    "purchase",
    "sales_return",
    "purchase_return",
    "stock_journal",
    "sales_order",
    "purchase_order",
    "delivery_note",
    "receipt_note",
    "manufacturing_journal",
    "payroll",
];

pub fn voucher_type_title(t: &str) -> &'static str {
    match t {
        "payment" => "Payment",
        "receipt" => "Receipt",
        "contra" => "Contra",
        "journal" => "Journal",
        "sales" => "Sales",
        "purchase" => "Purchase",
        "sales_return" => "Credit Note",
        "purchase_return" => "Debit Note",
        "stock_journal" => "Stock Journal",
        "sales_order" => "Sales Order",
        "purchase_order" => "Purchase Order",
        "delivery_note" => "Delivery Note",
        "receipt_note" => "Receipt Note",
        "manufacturing_journal" => "Manufacturing Journal",
        "payroll" => "Payroll",
        _ => "Voucher",
    }
}

fn is_return_type(vtype: &str) -> bool {
    matches!(vtype, "sales_return" | "purchase_return")
}

pub fn bill_party_amount(conn: &Connection, bill_voucher_id: i64) -> Result<i64, String> {
    let row: Option<(String, Option<i64>)> = conn
        .query_row(
            "SELECT voucher_type, party_ledger_id FROM vouchers WHERE id = ?1",
            params![bill_voucher_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (vtype, party) = row.ok_or_else(|| "Bill not found.".to_string())?;
    if vtype != "sales" && vtype != "purchase" {
        return Err("Only sales and purchase bills can be settled.".into());
    }
    let party = party.ok_or_else(|| "Bill has no party ledger.".to_string())?;
    let sum: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM voucher_entries WHERE voucher_id = ?1 AND ledger_id = ?2",
            params![bill_voucher_id, party],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(sum.abs())
}

pub fn bill_returns(
    conn: &Connection,
    bill_voucher_id: i64,
    exclude_voucher_id: Option<i64>,
    on_or_before: Option<&str>,
) -> Result<i64, String> {
    let party: Option<i64> = conn
        .query_row(
            "SELECT party_ledger_id FROM vouchers WHERE id = ?1",
            params![bill_voucher_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .flatten();
    let party = match party {
        Some(p) => p,
        None => return Ok(0),
    };
    conn.query_row(
        "SELECT COALESCE(SUM(ABS(e.amount)), 0) FROM vouchers v
         JOIN voucher_entries e ON e.voucher_id = v.id
         WHERE v.ref_voucher_id = ?1 AND e.ledger_id = ?2
           AND (?3 IS NULL OR v.id <> ?3) AND (?4 IS NULL OR v.date <= ?4)",
        params![bill_voucher_id, party, exclude_voucher_id, on_or_before],
        |r| r.get(0),
    )
    .map_err(db_err)
}

pub fn bill_allocated(
    conn: &Connection,
    bill_voucher_id: i64,
    exclude_voucher_id: Option<i64>,
    on_or_before: Option<&str>,
) -> Result<i64, String> {
    conn.query_row(
        "SELECT COALESCE(SUM(ba.amount), 0) FROM bill_allocations ba
         JOIN vouchers v ON v.id = ba.voucher_id
         WHERE ba.bill_voucher_id = ?1
           AND (?2 IS NULL OR ba.voucher_id <> ?2) AND (?3 IS NULL OR v.date <= ?3)",
        params![bill_voucher_id, exclude_voucher_id, on_or_before],
        |r| r.get(0),
    )
    .map_err(db_err)
}

pub fn bill_outstanding(
    conn: &Connection,
    bill_voucher_id: i64,
    exclude_voucher_id: Option<i64>,
) -> Result<i64, String> {
    let total = bill_party_amount(conn, bill_voucher_id)?;
    let returns = bill_returns(conn, bill_voucher_id, None, None)?;
    let allocated = bill_allocated(conn, bill_voucher_id, exclude_voucher_id, None)?;
    Ok(total - returns - allocated)
}

pub fn open_bills(
    conn: &Connection,
    company_id: i64,
    kind: &str,
    ledger_id: i64,
) -> Result<Vec<OpenBill>, String> {
    let bill_type = match kind {
        "receivable" => "sales",
        "payable" => "purchase",
        _ => return Err("Unknown outstanding kind.".into()),
    };
    let mut stmt = conn
        .prepare(
            "SELECT id, voucher_type, voucher_no, date FROM vouchers
             WHERE company_id = ?1 AND voucher_type = ?2 AND party_ledger_id = ?3
             ORDER BY date DESC, voucher_no DESC, id DESC",
        )
        .map_err(db_err)?;
    let bills = stmt
        .query_map(params![company_id, bill_type, ledger_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(db_err)?;
    let mut heads: Vec<(i64, String, i64, String)> = Vec::new();
    for b in bills {
        heads.push(b.map_err(db_err)?);
    }
    let mut out = Vec::new();
    for (id, vtype, no, date) in heads {
        let total = bill_party_amount(conn, id)?;
        let returns = bill_returns(conn, id, None, None)?;
        let allocated = bill_allocated(conn, id, None, None)?;
        let outstanding = total - returns - allocated;
        if outstanding > 0 {
            out.push(OpenBill {
                bill_voucher_id: id,
                bill_voucher_type: vtype,
                bill_voucher_no: no,
                bill_date: date,
                total,
                returns,
                allocated,
                outstanding,
            });
        }
    }
    Ok(out)
}

pub fn set_bank_reconciled(
    conn: &mut Connection,
    entry_id: i64,
    reconciled: bool,
    cleared_date: &str,
) -> Result<(), String> {
    let row: Option<(i64, String, Option<String>, i64, String)> = conn
        .query_row(
            "SELECT v.company_id, v.voucher_type,
                    CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END,
                    v.voucher_no, v.date
             FROM voucher_entries e
             JOIN vouchers v ON v.id = e.voucher_id
             JOIN ledgers l ON l.id = e.ledger_id
             JOIN groups g ON g.id = l.group_id
             LEFT JOIN groups pg ON pg.id = g.primary_id
             WHERE e.id = ?1",
            params![entry_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, vtype, key, voucher_no, date) =
        row.ok_or_else(|| "Voucher entry not found.".to_string())?;
    if key.as_deref() != Some("bank") {
        return Err("Only bank ledger entries can be reconciled.".into());
    }
    let cleared = cleared_date.trim().to_string();
    if reconciled && !valid_date(&cleared) {
        return Err("Enter a valid cleared date (YYYY-MM-DD).".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    if reconciled {
        tx.execute(
            "UPDATE voucher_entries SET reconciled = 1, cleared_date = ?1 WHERE id = ?2",
            params![cleared, entry_id],
        )
        .map_err(db_err)?;
    } else {
        tx.execute(
            "UPDATE voucher_entries SET reconciled = 0, cleared_date = '' WHERE id = ?1",
            params![entry_id],
        )
        .map_err(db_err)?;
    }
    let detail = if reconciled {
        format!(
            "{} #{} on {} cleared on {}",
            voucher_type_title(&vtype),
            voucher_no,
            date,
            cleared
        )
    } else {
        format!(
            "{} #{} on {} marked uncleared",
            voucher_type_title(&vtype),
            voucher_no,
            date
        )
    };
    audit(
        &tx,
        company_id,
        if reconciled { "reconcile" } else { "unreconcile" },
        "voucher_entry",
        Some(entry_id),
        &detail,
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

fn validate_allocations(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    entries: &[(i64, i64)],
    allocations: &[BillAllocationInput],
    exclude_voucher_id: Option<i64>,
) -> Result<Vec<(i64, i64, i64)>, String> {
    if allocations.is_empty() {
        return Ok(Vec::new());
    }
    let want_bill_type = match vtype {
        "receipt" => "sales",
        "payment" => "purchase",
        _ => {
            return Err(
                "Bill allocations are allowed only on Payment and Receipt vouchers.".into(),
            )
        }
    };
    let mut seen: HashSet<i64> = HashSet::new();
    let mut per_ledger: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for a in allocations {
        if a.amount <= 0 {
            return Err("Allocation amount must be more than zero.".into());
        }
        if a.amount > 1_000_000_000_000 {
            return Err("Allocation amount is too large.".into());
        }
        if !seen.insert(a.bill_voucher_id) {
            return Err("A bill can be allocated only once.".into());
        }
        let bill: Option<(i64, String, i64, Option<i64>)> = conn
            .query_row(
                "SELECT company_id, voucher_type, voucher_no, party_ledger_id FROM vouchers WHERE id = ?1",
                params![a.bill_voucher_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        let (_bc, btype, bno, bparty) = match bill {
            Some(v) if v.0 == company_id => v,
            _ => return Err("Bill not found in this company.".into()),
        };
        if btype != want_bill_type {
            return Err(if vtype == "receipt" {
                "Receipt can settle only Sales bills.".into()
            } else {
                "Payment can settle only Purchase bills.".into()
            });
        }
        let bparty = bparty.ok_or_else(|| "Bill not found in this company.".to_string())?;
        let posted: i64 = entries
            .iter()
            .find(|(l, _)| *l == bparty)
            .map(|(_, amt)| *amt)
            .unwrap_or(0);
        // Receipt credits the party (negative); payment debits the party (positive).
        let avail = if vtype == "receipt" {
            (-posted).max(0)
        } else {
            posted.max(0)
        };
        let used = per_ledger.get(&bparty).copied().unwrap_or(0);
        if used + a.amount > avail {
            let lname: String = conn
                .query_row(
                    "SELECT name FROM ledgers WHERE id = ?1",
                    params![bparty],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .unwrap_or_default();
            let what = if vtype == "receipt" { "Receipt" } else { "Payment" };
            return Err(format!(
                "Allocated amount is more than the {} amount for {}.",
                what, lname
            ));
        }
        let outstanding = bill_outstanding(conn, a.bill_voucher_id, exclude_voucher_id)?;
        if a.amount > outstanding {
            return Err(format!(
                "Allocated amount is more than the open balance of bill #{}.",
                bno
            ));
        }
        *per_ledger.entry(bparty).or_insert(0) += a.amount;
        out.push((a.bill_voucher_id, bparty, a.amount));
    }
    Ok(out)
}

fn insert_bill_allocations(
    tx: &rusqlite::Transaction,
    company_id: i64,
    voucher_id: i64,
    allocations: &[(i64, i64, i64)],
) -> Result<(), String> {
    for (bill_id, ledger_id, amount) in allocations {
        tx.execute(
            "INSERT INTO bill_allocations (company_id, voucher_id, bill_voucher_id, ledger_id, amount)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![company_id, voucher_id, bill_id, ledger_id, amount],
        )
        .map_err(db_err)?;
    }
    Ok(())
}

fn effective_group_key(conn: &Connection, ledger_id: i64) -> Result<(i64, String, Option<String>), String> {
    conn.query_row(
        "SELECT l.company_id, l.name,
            CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END
         FROM ledgers l
         JOIN groups g ON g.id = l.group_id
         LEFT JOIN groups pg ON pg.id = g.primary_id
         WHERE l.id = ?1",
        params![ledger_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Ledger not found.".to_string())
}

pub fn next_voucher_no(conn: &Connection, company_id: i64, voucher_type: &str) -> Result<i64, String> {
    if !VOUCHER_TYPES.contains(&voucher_type) {
        return Err("Unknown voucher type.".into());
    }
    conn.query_row(
        "SELECT COALESCE(MAX(voucher_no), 0) + 1 FROM vouchers WHERE company_id = ?1 AND voucher_type = ?2",
        params![company_id, voucher_type],
        |r| r.get::<_, i64>(0),
    )
    .map_err(db_err)
}

pub fn normalize_prefix(input: &str) -> Result<String, String> {
    let p = input.trim();
    if p.chars().count() > 10 {
        return Err("Prefix is too long (max 10 characters).".into());
    }
    if !p
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '/')
    {
        return Err("Prefix can use only letters, digits, - _ and /.".into());
    }
    Ok(p.to_string())
}

fn stored_prefix(conn: &Connection, company_id: i64, voucher_type: &str) -> String {
    conn.query_row(
        "SELECT prefix FROM voucher_prefixes WHERE company_id = ?1 AND voucher_type = ?2",
        params![company_id, voucher_type],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_default()
}

pub fn list_voucher_prefixes(conn: &Connection, company_id: i64) -> Result<Vec<VoucherPrefix>, String> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM companies WHERE id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists == 0 {
        return Err("Company not found.".into());
    }
    Ok(VOUCHER_TYPES
        .iter()
        .map(|t| VoucherPrefix {
            voucher_type: t.to_string(),
            title: voucher_type_title(t).to_string(),
            prefix: stored_prefix(conn, company_id, t),
        })
        .collect())
}

pub fn set_voucher_prefix(
    conn: &mut Connection,
    company_id: i64,
    voucher_type: &str,
    prefix: &str,
) -> Result<VoucherPrefix, String> {
    if !VOUCHER_TYPES.contains(&voucher_type) {
        return Err("Unknown voucher type.".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM companies WHERE id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists == 0 {
        return Err("Company not found.".into());
    }
    let p = normalize_prefix(prefix)?;
    let title = voucher_type_title(voucher_type);
    let tx = conn.transaction().map_err(db_err)?;
    if p.is_empty() {
        tx.execute(
            "DELETE FROM voucher_prefixes WHERE company_id = ?1 AND voucher_type = ?2",
            params![company_id, voucher_type],
        )
        .map_err(db_err)?;
    } else {
        tx.execute(
            "INSERT INTO voucher_prefixes (company_id, voucher_type, prefix) VALUES (?1, ?2, ?3)
             ON CONFLICT(company_id, voucher_type) DO UPDATE SET prefix = excluded.prefix",
            params![company_id, voucher_type, p],
        )
        .map_err(db_err)?;
    }
    let detail = if p.is_empty() {
        format!("{} prefix cleared", title)
    } else {
        format!("{} prefix '{}'", title, p)
    };
    audit(&tx, company_id, "update", "voucher_prefix", None, &detail)?;
    tx.commit().map_err(db_err)?;
    Ok(VoucherPrefix {
        voucher_type: voucher_type.to_string(),
        title: title.to_string(),
        prefix: p,
    })
}

struct BuiltItem {
    item_id: i64,
    qty: f64,
    rate: i64,
    amount: i64,
    hsn: String,
    gst_rate: f64,
    cgst: i64,
    sgst: i64,
    igst: i64,
    ref_item_id: Option<i64>,
    gross_amount: i64,
    discount_amount: i64,
    batch_no: String,
    expiry_date: String,
    godown_id: i64,
    to_godown_id: Option<i64>,
    item_role: String,
    to_item_id: Option<i64>,
    to_batch_no: String,
    to_expiry_date: String,
}

/// One validated charge line with its GST split.
struct BuiltCharge {
    ledger_id: i64,
    amount: i64,
    gst_rate: f64,
    cgst: i64,
    sgst: i64,
    igst: i64,
}

struct BuiltVoucher {
    entries: Vec<(i64, i64)>,
    cost_centres: Vec<Option<i64>>,
    items: Vec<BuiltItem>,
    charges: Vec<BuiltCharge>,
    party: Option<i64>,
    item_ledger: Option<i64>,
    ref_voucher: Option<i64>,
    taxable_value: i64,
    cgst_amount: i64,
    sgst_amount: i64,
    igst_amount: i64,
    is_interstate: bool,
}

/// Validate a line discount. Returns (discount paise, taxable paise).
fn line_discount(gross: i64, input: &ItemInput) -> Result<(i64, i64), String> {
    let pct_set = input.discount_percent.map(|p| p != 0.0).unwrap_or(false);
    let amt_set = input.discount_amount.map(|a| a != 0).unwrap_or(false);
    if pct_set && amt_set {
        return Err("Enter either a discount percent or a discount amount, not both.".into());
    }
    if let Some(p) = input.discount_percent {
        if !p.is_finite() || p < 0.0 || p > 100.0 {
            return Err("Discount percent must be between 0 and 100.".into());
        }
    }
    if let Some(a) = input.discount_amount {
        if a < 0 {
            return Err("Discount amount cannot be negative.".into());
        }
        if a > 1_000_000_000_000 {
            return Err("Discount amount is too large.".into());
        }
    }
    let discount = if pct_set {
        (gross as f64 * input.discount_percent.unwrap_or(0.0) / 100.0).round() as i64
    } else if amt_set {
        input.discount_amount.unwrap_or(0)
    } else {
        0
    };
    if gross > 0 && discount >= gross {
        return Err("Discount must be less than the line amount.".into());
    }
    Ok((discount, gross - discount))
}

/// Validate charge lines for an invoice or return. Returns each charge with
/// its GST split.
fn validate_charges(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    party: i64,
    item_ledger: i64,
    charges: &[ChargeInput],
    interstate: bool,
) -> Result<Vec<BuiltCharge>, String> {
    if charges.is_empty() {
        return Ok(Vec::new());
    }
    if !matches!(vtype, "sales" | "purchase" | "sales_return" | "purchase_return") {
        return Err("Other charges are allowed only on sales, purchase and return vouchers.".into());
    }
    let mut seen: HashSet<i64> = HashSet::new();
    let mut out = Vec::new();
    for c in charges {
        if c.amount <= 0 {
            return Err("Charge amount must be greater than zero.".into());
        }
        if c.amount > 1_000_000_000_000 {
            return Err("Charge amount is too large.".into());
        }
        let (cc, lname, key) = effective_group_key(conn, c.ledger_id)?;
        if cc != company_id {
            return Err(format!("Charge ledger '{}' does not belong to this company.", lname));
        }
        if c.ledger_id == party || c.ledger_id == item_ledger {
            return Err("Charge ledger cannot be the party or the sales/purchase ledger.".into());
        }
        if matches!(
            key.as_deref(),
            Some("duties_taxes") | Some("cash") | Some("bank") | Some("sundry_debtors") | Some("sundry_creditors") | Some("stock_in_hand")
        ) {
            return Err(format!(
                "'{}' cannot be used for other charges. Pick an income or expense ledger.",
                lname
            ));
        }
        if !seen.insert(c.ledger_id) {
            return Err(format!("Charge ledger '{}' appears more than once.", lname));
        }
        let gst_rate = c.gst_rate.unwrap_or(0.0);
        if !gst_rate.is_finite() || !(0.0..=100.0).contains(&gst_rate) {
            return Err(format!(
                "GST rate for charge '{}' must be between 0 and 100.",
                lname
            ));
        }
        let (cg, sg, ig) = gst_split(c.amount, gst_rate, interstate);
        out.push(BuiltCharge {
            ledger_id: c.ledger_id,
            amount: c.amount,
            gst_rate,
            cgst: cg,
            sgst: sg,
            igst: ig,
        });
    }
    Ok(out)
}


fn validate_cost_centre(conn: &Connection, company_id: i64, cc: Option<i64>) -> Result<Option<i64>, String> {
    let Some(id) = cc else { return Ok(None) };
    let enabled: i64 = conn
        .query_row(
            "SELECT cost_centres_enabled FROM companies WHERE id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .unwrap_or(0);
    if enabled == 0 {
        return Err("Enable cost centres first.".into());
    }
    let owner: Option<i64> = conn
        .query_row("SELECT company_id FROM cost_centres WHERE id = ?1", params![id], |r| r.get(0))
        .optional()
        .map_err(db_err)?;
    if owner != Some(company_id) {
        return Err("Select a valid cost centre.".into());
    }
    Ok(Some(id))
}

fn validate_order(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    entries_input: &Option<Vec<EntryInput>>,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    party_ledger_id: Option<i64>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
) -> Result<BuiltVoucher, String> {
    if !entries_input.clone().unwrap_or_default().is_empty() {
        return Err("Orders cannot have ledger entries.".into());
    }
    if item_ledger_id.is_some() {
        return Err("Orders cannot have a sales or purchase ledger.".into());
    }
    if ref_voucher_id.is_some() {
        return Err("Orders cannot reference another voucher.".into());
    }
    if !charges_input.unwrap_or(&[]).is_empty() {
        return Err("Other charges are only allowed on sales, purchase and return vouchers.".into());
    }
    let party = party_ledger_id.ok_or_else(|| "Select a party ledger.".to_string())?;
    let (pc, pname, pkey) = effective_group_key(conn, party)?;
    if pc != company_id {
        return Err(format!("Party ledger '{}' does not belong to this company.", pname));
    }
    let want = if vtype == "sales_order" { "sundry_debtors" } else { "sundry_creditors" };
    if pkey.as_deref() != Some(want) {
        return Err(format!(
            "Select a {} ledger for this order.",
            if vtype == "sales_order" { "Sundry Debtor" } else { "Sundry Creditor" }
        ));
    }
    let items = items_input.clone().unwrap_or_default();
    if items.is_empty() {
        return Err("Add at least one stock item.".into());
    }
    let mut out_items = Vec::new();
    for it in &items {
        if it.ref_item_id.is_some() {
            return Err("Orders cannot reference an invoice line.".into());
        }
        if !it.qty.is_finite() || it.qty <= 0.0 {
            return Err("Item quantity must be greater than zero.".into());
        }
        if it.qty > 1_000_000_000.0 {
            return Err("Item quantity is too large.".into());
        }
        if it.rate < 0 {
            return Err("Item rate cannot be negative.".into());
        }
        if it.rate > 1_000_000_000_000 {
            return Err("Item rate is too large.".into());
        }
        let found: Option<(i64, String, String, f64)> = conn
            .query_row(
                "SELECT company_id, name, hsn, gst_rate FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        let (_, item_name, hsn, _gst) = match found {
            Some(v) if v.0 == company_id => v,
            _ => return Err("Select a stock item of this company.".into()),
        };
        if it.batch_no.as_deref().map(|b| !b.trim().is_empty()).unwrap_or(false)
            || it.expiry_date.as_deref().map(|e| !e.trim().is_empty()).unwrap_or(false)
        {
            return Err("Orders cannot carry batch details.".into());
        }
        let amount_f = it.qty * it.rate as f64;
        if !amount_f.is_finite() || amount_f > 1_000_000_000_000.0 {
            return Err("Item amount is too large.".into());
        }
        let gross = amount_f.round() as i64;
        let godown_id = resolve_godown(conn, company_id, it.godown_id)?;
        let _ = item_name;
        out_items.push(BuiltItem {
            item_id: it.item_id,
            qty: it.qty,
            rate: it.rate,
            amount: gross,
            hsn,
            gst_rate: 0.0,
            cgst: 0,
            sgst: 0,
            igst: 0,
            ref_item_id: None,
            gross_amount: gross,
            discount_amount: 0,
            batch_no: String::new(),
            expiry_date: String::new(),
            godown_id,
            to_godown_id: None,
            item_role: String::new(),
            to_item_id: None,
            to_batch_no: String::new(),
            to_expiry_date: String::new(),
        });
    }
    Ok(BuiltVoucher {
        cost_centres: Vec::new(),
        entries: Vec::new(),
        items: out_items,
        charges: Vec::new(),
        party: Some(party),
        item_ledger: None,
        ref_voucher: None,
        taxable_value: 0,
        cgst_amount: 0,
        sgst_amount: 0,
        igst_amount: 0,
        is_interstate: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn validate_note(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    date: &str,
    entries_input: &Option<Vec<EntryInput>>,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
    exclude_voucher_id: Option<i64>,
) -> Result<BuiltVoucher, String> {
    let is_delivery = vtype == "delivery_note";
    let (order_type, word) = if is_delivery {
        ("sales_order", "Delivery")
    } else {
        ("purchase_order", "Receipt")
    };
    if !entries_input.clone().unwrap_or_default().is_empty() {
        return Err(format!("{} Note cannot have ledger entries.", word));
    }
    if item_ledger_id.is_some() {
        return Err(format!("{} Note cannot have a sales or purchase ledger.", word));
    }
    if !charges_input.unwrap_or(&[]).is_empty() {
        return Err("Other charges are only allowed on sales, purchase and return vouchers.".into());
    }
    let ref_id = ref_voucher_id.ok_or_else(|| format!("Select the {} Order.", word))?;
    let order: Option<(i64, String, Option<i64>)> = conn
        .query_row(
            "SELECT company_id, voucher_type, party_ledger_id FROM vouchers WHERE id = ?1",
            params![ref_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let order_party = match order {
        Some((c, t, Some(p))) if c == company_id && t == order_type => p,
        Some((c, t, _)) if c == company_id && t == order_type => return Err("The order has no party ledger.".into()),
        _ => return Err(format!("Select a valid {} Order.", word)),
    };
    let items = items_input.clone().unwrap_or_default();
    if items.is_empty() {
        return Err("Add at least one stock item.".into());
    }
    let mut out_items: Vec<BuiltItem> = Vec::new();
    let mut seen = HashSet::new();
    for it in &items {
        let ref_item = it.ref_item_id.ok_or_else(|| "Each line must come from the order.".to_string())?;
        if !seen.insert(ref_item) {
            return Err("An order line appears more than once.".into());
        }
        let ol: Option<(i64, i64, String, String, f64, i64, f64)> = conn
            .query_row(
                "SELECT vi.item_id, vi.id, si.name, si.hsn, si.gst_rate, si.track_batches, vi.qty
                 FROM voucher_items vi JOIN stock_items si ON si.id = vi.item_id
                 WHERE vi.id = ?1 AND vi.voucher_id = ?2",
                params![ref_item, ref_id],
                |r| {
                    Ok((
                        r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let (item_id, _line, item_name, hsn, _gst_rate, track, ordered_qty) = match ol {
            Some(v) => v,
            None => return Err("Select a valid order line.".into()),
        };
        if it.item_id != item_id {
            return Err(format!("Item does not match the order line for '{}'.", item_name));
        }
        if !it.qty.is_finite() || it.qty <= 0.0 {
            return Err("Item quantity must be greater than zero.".into());
        }
        let done = order_line_done(conn, ref_item, vtype, exclude_voucher_id)?;
        let pending = ordered_qty - done;
        if it.qty > pending + 1e-6 {
            return Err(format!(
                "{} quantity exceeds pending order quantity for '{}'.",
                word, item_name
            ));
        }
        let rate: i64 = conn
            .query_row("SELECT rate FROM voucher_items WHERE id = ?1", params![ref_item], |r| r.get(0))
            .map_err(db_err)?;
        let amount = (it.qty * rate as f64).round() as i64;
        let godown_id = resolve_godown(conn, company_id, it.godown_id)?;
        let track = track != 0;
        let batch_in = it.batch_no.clone().unwrap_or_default();
        let expiry_in = it.expiry_date.clone().unwrap_or_default();
        if !track {
            if !batch_in.trim().is_empty() || !expiry_in.trim().is_empty() {
                return Err(format!("Item '{}' is not batch-wise.", item_name));
            }
            out_items.push(BuiltItem {
                item_id,
                qty: it.qty,
                rate,
                amount,
                hsn,
                gst_rate: 0.0,
                cgst: 0,
                sgst: 0,
                igst: 0,
                ref_item_id: Some(ref_item),
                gross_amount: amount,
                discount_amount: 0,
                batch_no: String::new(),
                expiry_date: String::new(),
                godown_id,
                to_godown_id: None,
                item_role: String::new(),
                to_item_id: None,
                to_batch_no: String::new(),
                to_expiry_date: String::new(),
            });
            continue;
        }
        let batch = clean_batch_no(&batch_in)?;
        let expiry = check_expiry(&expiry_in)?;
        if !is_delivery {
            if batch.is_empty() {
                return Err(format!("Enter a batch number for '{}'.", item_name));
            }
            let existing: Option<String> = conn
                .query_row(
                    "SELECT vi.expiry_date FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
                     WHERE v.company_id = ?1 AND vi.item_id = ?2 AND vi.batch_no = ?3 COLLATE NOCASE
                       AND v.voucher_type IN ('purchase','receipt_note') AND vi.batch_no <> ''
                       AND (?4 IS NULL OR v.id <> ?4)
                     LIMIT 1",
                    params![company_id, item_id, batch, exclude_voucher_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if let Some(old) = existing {
                if old != expiry {
                    return Err(format!(
                        "Batch '{}' of '{}' already has expiry {}.",
                        batch,
                        item_name,
                        if old.is_empty() { "(none)".to_string() } else { old }
                    ));
                }
            }
            out_items.push(BuiltItem {
                item_id,
                qty: it.qty,
                rate,
                amount,
                hsn,
                gst_rate: 0.0,
                cgst: 0,
                sgst: 0,
                igst: 0,
                ref_item_id: Some(ref_item),
                gross_amount: amount,
                discount_amount: 0,
                batch_no: batch,
                expiry_date: expiry,
                godown_id,
                to_godown_id: None,
                item_role: String::new(),
                to_item_id: None,
                to_batch_no: String::new(),
                to_expiry_date: String::new(),
            });
        } else {
            let state = batch_state(conn, company_id, item_id, date, exclude_voucher_id)?;
            if !batch.is_empty() {
                let avail: f64 = state
                    .iter()
                    .filter(|(b, _, _)| b.eq_ignore_ascii_case(&batch))
                    .map(|(_, _, q)| *q)
                    .sum();
                if avail + 1e-9 < it.qty {
                    return Err(format!("Not enough stock in batch '{}' for '{}'.", batch, item_name));
                }
                let row = state.iter().find(|(b, _, _)| b.eq_ignore_ascii_case(&batch));
                let row_expiry = row.map(|(_, e, _)| e.clone()).unwrap_or_default();
                if !expiry.is_empty() && expiry != row_expiry {
                    return Err(format!(
                        "Batch '{}' of '{}' has expiry {}.",
                        batch,
                        item_name,
                        if row_expiry.is_empty() { "(none)".to_string() } else { row_expiry }
                    ));
                }
                let row_batch = row.map(|(b, _, _)| b.clone()).unwrap_or(batch);
                out_items.push(BuiltItem {
                    item_id,
                    qty: it.qty,
                    rate,
                    amount,
                    hsn,
                    gst_rate: 0.0,
                    cgst: 0,
                    sgst: 0,
                    igst: 0,
                    ref_item_id: Some(ref_item),
                    gross_amount: amount,
                    discount_amount: 0,
                    batch_no: row_batch,
                    expiry_date: row_expiry,
                    godown_id,
                    to_godown_id: None,
                    item_role: String::new(),
                    to_item_id: None,
                    to_batch_no: String::new(),
                    to_expiry_date: String::new(),
                });
            } else {
                let mut remaining = it.qty;
                let mut chunks: Vec<(String, String, f64)> = Vec::new();
                for (b, e, q) in &state {
                    if remaining <= 1e-9 {
                        break;
                    }
                    let take = remaining.min(*q);
                    if take > 1e-9 {
                        chunks.push((b.clone(), e.clone(), take));
                        remaining -= take;
                    }
                }
                if remaining > 1e-9 {
                    return Err(format!("Not enough stock for '{}'.", item_name));
                }
                let mut used_amt = 0i64;
                for (idx, (b, e, take)) in chunks.iter().enumerate() {
                    let last = idx + 1 == chunks.len();
                    let amt = if last {
                        amount - used_amt
                    } else {
                        ((*take) * rate as f64).round() as i64
                    };
                    used_amt += amt;
                    out_items.push(BuiltItem {
                        item_id,
                        qty: *take,
                        rate,
                        amount: amt,
                        hsn: hsn.clone(),
                        gst_rate: 0.0,
                        cgst: 0,
                        sgst: 0,
                        igst: 0,
                        ref_item_id: Some(ref_item),
                        gross_amount: amt,
                        discount_amount: 0,
                        batch_no: b.clone(),
                        expiry_date: e.clone(),
                        godown_id,
                        to_godown_id: None,
                        item_role: String::new(),
                        to_item_id: None,
                        to_batch_no: String::new(),
                        to_expiry_date: String::new(),
                    });
                }
            }
        }
    }
    Ok(BuiltVoucher {
        cost_centres: Vec::new(),
        entries: Vec::new(),
        items: out_items,
        charges: Vec::new(),
        party: Some(order_party),
        item_ledger: None,
        ref_voucher: Some(ref_id),
        taxable_value: 0,
        cgst_amount: 0,
        sgst_amount: 0,
        igst_amount: 0,
        is_interstate: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn validate_manufacturing(
    conn: &Connection,
    company_id: i64,
    date: &str,
    entries_input: &Option<Vec<EntryInput>>,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    party_ledger_id: Option<i64>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
    exclude_voucher_id: Option<i64>,
) -> Result<BuiltVoucher, String> {
    if !entries_input.clone().unwrap_or_default().is_empty() {
        return Err("Manufacturing Journal cannot have ledger entries.".into());
    }
    if party_ledger_id.is_some() || item_ledger_id.is_some() {
        return Err("Manufacturing Journal cannot have a party or sales/purchase ledger.".into());
    }
    if ref_voucher_id.is_some() {
        return Err("Manufacturing Journal cannot reference another voucher.".into());
    }
    if !charges_input.unwrap_or(&[]).is_empty() {
        return Err("Other charges are only allowed on sales, purchase and return vouchers.".into());
    }
    let items = items_input.clone().unwrap_or_default();
    if items.is_empty() {
        return Err("Add the finished item and its components.".into());
    }
    let mut produce_count = 0;
    let mut consume_count = 0;
    for it in &items {
        match it.item_role.as_deref() {
            Some("produce") => produce_count += 1,
            Some("consume") => consume_count += 1,
            _ => return Err("Manufacturing Journal lines need a role: produce or consume.".into()),
        }
    }
    if produce_count != 1 {
        return Err("Manufacturing Journal needs exactly one produce line.".into());
    }
    if consume_count == 0 {
        return Err("Manufacturing Journal needs at least one consume line.".into());
    }
    let mut out_items: Vec<BuiltItem> = Vec::new();
    for it in &items {
        let role = it.item_role.clone().unwrap_or_default();
        if !it.qty.is_finite() || it.qty <= 0.0 {
            return Err("Item quantity must be greater than zero.".into());
        }
        if it.qty > 1_000_000_000.0 {
            return Err("Item quantity is too large.".into());
        }
        let found: Option<(i64, String, String, f64, i64)> = conn
            .query_row(
                "SELECT company_id, name, hsn, gst_rate, track_batches FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db_err)?;
        let (_, item_name, hsn, _gst, track) = match found {
            Some(v) if v.0 == company_id => v,
            _ => return Err("Select a stock item of this company.".into()),
        };
        let track = track != 0;
        let godown_id = resolve_godown(conn, company_id, it.godown_id)?;
        let batch_in = it.batch_no.clone().unwrap_or_default();
        let expiry_in = it.expiry_date.clone().unwrap_or_default();
        if !track && (!batch_in.trim().is_empty() || !expiry_in.trim().is_empty()) {
            return Err(format!("Item '{}' is not batch-wise.", item_name));
        }
        let batch = clean_batch_no(&batch_in)?;
        let expiry = check_expiry(&expiry_in)?;
        if role == "produce" {
            if track && batch.is_empty() {
                return Err(format!("Enter a batch number for '{}'.", item_name));
            }
            out_items.push(BuiltItem {
                item_id: it.item_id,
                qty: it.qty,
                rate: 0,
                amount: 0,
                hsn,
                gst_rate: 0.0,
                cgst: 0,
                sgst: 0,
                igst: 0,
                ref_item_id: None,
                gross_amount: 0,
                discount_amount: 0,
                batch_no: if track { batch } else { String::new() },
                expiry_date: if track { expiry } else { String::new() },
                godown_id,
                to_godown_id: None,
                item_role: "produce".to_string(),
                to_item_id: None,
                to_batch_no: String::new(),
                to_expiry_date: String::new(),
            });
        } else {
            let state = batch_state(conn, company_id, it.item_id, date, exclude_voucher_id)?;
            if !track {
                let avail: f64 = state.iter().map(|(_, _, q)| *q).sum();
                if avail + 1e-9 < it.qty {
                    return Err(format!("Not enough stock for '{}'.", item_name));
                }
                out_items.push(BuiltItem {
                    item_id: it.item_id,
                    qty: it.qty,
                    rate: 0,
                    amount: 0,
                    hsn,
                    gst_rate: 0.0,
                    cgst: 0,
                    sgst: 0,
                    igst: 0,
                    ref_item_id: None,
                    gross_amount: 0,
                    discount_amount: 0,
                    batch_no: String::new(),
                    expiry_date: String::new(),
                    godown_id,
                    to_godown_id: None,
                    item_role: "consume".to_string(),
                    to_item_id: None,
                    to_batch_no: String::new(),
                    to_expiry_date: String::new(),
                });
            } else if !batch.is_empty() {
                let avail: f64 = state
                    .iter()
                    .filter(|(b, _, _)| b.eq_ignore_ascii_case(&batch))
                    .map(|(_, _, q)| *q)
                    .sum();
                if avail + 1e-9 < it.qty {
                    return Err(format!("Not enough stock in batch '{}' for '{}'.", batch, item_name));
                }
                let row = state.iter().find(|(b, _, _)| b.eq_ignore_ascii_case(&batch));
                let row_expiry = row.map(|(_, e, _)| e.clone()).unwrap_or_default();
                if !expiry.is_empty() && expiry != row_expiry {
                    return Err(format!(
                        "Batch '{}' of '{}' has expiry {}.",
                        batch,
                        item_name,
                        if row_expiry.is_empty() { "(none)".to_string() } else { row_expiry }
                    ));
                }
                out_items.push(BuiltItem {
                    item_id: it.item_id,
                    qty: it.qty,
                    rate: 0,
                    amount: 0,
                    hsn,
                    gst_rate: 0.0,
                    cgst: 0,
                    sgst: 0,
                    igst: 0,
                    ref_item_id: None,
                    gross_amount: 0,
                    discount_amount: 0,
                    batch_no: row.map(|(b, _, _)| b.clone()).unwrap_or(batch),
                    expiry_date: row_expiry,
                    godown_id,
                    to_godown_id: None,
                    item_role: "consume".to_string(),
                    to_item_id: None,
                    to_batch_no: String::new(),
                    to_expiry_date: String::new(),
                });
            } else {
                let mut remaining = it.qty;
                let mut chunks: Vec<(String, String, f64)> = Vec::new();
                for (b, e, q) in &state {
                    if remaining <= 1e-9 {
                        break;
                    }
                    let take = remaining.min(*q);
                    if take > 1e-9 {
                        chunks.push((b.clone(), e.clone(), take));
                        remaining -= take;
                    }
                }
                if remaining > 1e-9 {
                    return Err(format!("Not enough stock for '{}'.", item_name));
                }
                for (b, e, take) in chunks {
                    out_items.push(BuiltItem {
                        item_id: it.item_id,
                        qty: take,
                        rate: 0,
                        amount: 0,
                        hsn: hsn.clone(),
                        gst_rate: 0.0,
                        cgst: 0,
                        sgst: 0,
                        igst: 0,
                        ref_item_id: None,
                        gross_amount: 0,
                        discount_amount: 0,
                        batch_no: b,
                        expiry_date: e,
                        godown_id,
                        to_godown_id: None,
                        item_role: "consume".to_string(),
                        to_item_id: None,
                        to_batch_no: String::new(),
                        to_expiry_date: String::new(),
                    });
                }
            }
        }
    }
    let mut total_cost: i64 = 0;
    for it in &out_items {
        if it.item_role == "consume" {
            let batch = if it.batch_no.is_empty() { None } else { Some(it.batch_no.as_str()) };
            let cost = crate::reports::preview_consume_cost(
                conn,
                company_id,
                it.item_id,
                date,
                exclude_voucher_id,
                it.qty,
                batch,
            )?;
            total_cost += cost;
        }
    }
    for it in out_items.iter_mut() {
        if it.item_role == "produce" {
            it.amount = total_cost;
            it.gross_amount = total_cost;
            it.rate = if it.qty > 1e-9 {
                (total_cost as f64 / it.qty).round() as i64
            } else {
                0
            };
        }
    }
    Ok(BuiltVoucher {
        cost_centres: Vec::new(),
        entries: Vec::new(),
        items: out_items,
        charges: Vec::new(),
        party: None,
        item_ledger: None,
        ref_voucher: None,
        taxable_value: 0,
        cgst_amount: 0,
        sgst_amount: 0,
        igst_amount: 0,
        is_interstate: false,
    })
}

fn validate_voucher(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    date: &str,
    entries_input: &Option<Vec<EntryInput>>,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    party_ledger_id: Option<i64>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
    exclude_voucher_id: Option<i64>,
    header_cost_centre: Option<i64>,
) -> Result<BuiltVoucher, String> {
    let header_cc = validate_cost_centre(conn, company_id, header_cost_centre)?;
    if is_return_type(vtype) {
        let mut built = validate_return_voucher(
            conn,
            company_id,
            vtype,
            date,
            items_input,
            charges_input,
            party_ledger_id,
            item_ledger_id,
            ref_voucher_id,
            exclude_voucher_id,
        )?;
        built.cost_centres = vec![header_cc; built.entries.len()];
        return Ok(built);
    }
    if vtype == "sales_order" || vtype == "purchase_order" {
        return validate_order(
            conn,
            company_id,
            vtype,
            entries_input,
            items_input,
            charges_input,
            party_ledger_id,
            item_ledger_id,
            ref_voucher_id,
        );
    }
    if vtype == "delivery_note" || vtype == "receipt_note" {
        return validate_note(
            conn,
            company_id,
            vtype,
            date,
            entries_input,
            items_input,
            charges_input,
            item_ledger_id,
            ref_voucher_id,
            exclude_voucher_id,
        );
    }
    if vtype == "manufacturing_journal" {
        return validate_manufacturing(
            conn,
            company_id,
            date,
            entries_input,
            items_input,
            charges_input,
            party_ledger_id,
            item_ledger_id,
            ref_voucher_id,
            exclude_voucher_id,
        );
    }
    if vtype == "sales" || vtype == "purchase" {
        let party = party_ledger_id.ok_or_else(|| "Select a party ledger.".to_string())?;
        let (pc, pname, _) = effective_group_key(conn, party)?;
        if pc != company_id {
            return Err(format!("Party ledger '{}' does not belong to this company.", pname));
        }
        let item_ledger = item_ledger_id.ok_or_else(|| "Select the sales/purchase ledger.".to_string())?;
        let (lc, lname, lkey) = effective_group_key(conn, item_ledger)?;
        if lc != company_id {
            return Err("The sales/purchase ledger does not belong to this company.".into());
        }
        let want = if vtype == "sales" { "sales_accounts" } else { "purchase_accounts" };
        if lkey.as_deref() != Some(want) {
            return Err(format!(
                "'{}' must be under {} Accounts.",
                lname,
                if vtype == "sales" { "Sales" } else { "Purchase" }
            ));
        }
        if party == item_ledger {
            return Err("Party ledger and sales/purchase ledger must be different.".into());
        }
        let company_state: String = conn
            .query_row("SELECT state FROM companies WHERE id = ?1", params![company_id], |r| r.get(0))
            .optional()
            .map_err(db_err)?
            .unwrap_or_default();
        let party_state: String = conn
            .query_row("SELECT state FROM ledgers WHERE id = ?1", params![party], |r| r.get(0))
            .optional()
            .map_err(db_err)?
            .unwrap_or_default();
        let is_interstate = !company_state.trim().is_empty()
            && !party_state.trim().is_empty()
            && !company_state.trim().eq_ignore_ascii_case(party_state.trim());
        let items = items_input.clone().unwrap_or_default();
        if items.is_empty() {
            return Err("Add at least one stock item.".into());
        }
        let note_mode = if let Some(rid) = ref_voucher_id {
            let expected = if vtype == "sales" { "delivery_note" } else { "receipt_note" };
            let r: Option<(i64, String, Option<i64>)> = conn
                .query_row(
                    "SELECT company_id, voucher_type, party_ledger_id FROM vouchers WHERE id = ?1",
                    params![rid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?;
            let Some((c, t, rp)) = r else {
                return Err(format!("Select a valid {}.", voucher_type_title(expected)));
            };
            if c != company_id || t != expected {
                return Err(format!("Select a valid {}.", voucher_type_title(expected)));
            }
            if rp != Some(party) {
                return Err(format!("Party must match the {}.", voucher_type_title(expected)));
            }
            let used: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM vouchers WHERE ref_voucher_id = ?1 AND voucher_type = ?2
                       AND (?3 IS NULL OR id <> ?3)",
                    params![rid, vtype, exclude_voucher_id],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            if used > 0 {
                return Err("This note is already invoiced.".into());
            }
            true
        } else {
            false
        };
        let mut note_seen: HashSet<i64> = HashSet::new();
        let mut out_items: Vec<BuiltItem> = Vec::new();
        let mut taxable_total: i64 = 0;
        let mut cgst_total: i64 = 0;
        let mut sgst_total: i64 = 0;
        let mut igst_total: i64 = 0;
        let mut make_item = |item_id: i64,
                             qty: f64,
                             rate: i64,
                             gross: i64,
                             discount: i64,
                             hsn: &str,
                             gst_rate: f64,
                             batch_no: String,
                             expiry_date: String,
                             godown_id: i64,
                             ref_item_id: Option<i64>|
         -> Result<(), String> {
            let amount = gross - discount;
            let (cg, sg, ig) = gst_split(amount, gst_rate, is_interstate);
            taxable_total += amount;
            cgst_total += cg;
            sgst_total += sg;
            igst_total += ig;
            out_items.push(BuiltItem {
                item_id,
                qty,
                rate,
                amount,
                hsn: hsn.to_string(),
                gst_rate,
                cgst: cg,
                sgst: sg,
                igst: ig,
                ref_item_id,
                gross_amount: gross,
                discount_amount: discount,
                batch_no,
                expiry_date,
                godown_id,
                to_godown_id: None,
                item_role: String::new(),
                to_item_id: None,
                to_batch_no: String::new(),
                to_expiry_date: String::new(),
            });
            Ok(())
        };
        for it in &items {
            let note_line: Option<(i64, i64, f64, String, String, Option<i64>)> = if note_mode {
                let nid = it
                    .ref_item_id
                    .ok_or_else(|| "Each line must come from the delivery/receipt note.".to_string())?;
                if !note_seen.insert(nid) {
                    return Err("A note line appears more than once.".into());
                }
                let row: Option<(i64, i64, f64, String, String, Option<i64>)> = conn
                    .query_row(
                        "SELECT vi.voucher_id, vi.item_id, vi.qty, vi.batch_no, vi.expiry_date, vi.godown_id
                         FROM voucher_items vi WHERE vi.id = ?1",
                        params![nid],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                    )
                    .optional()
                    .map_err(db_err)?;
                match row {
                    Some((vid, item_id, qty, b, e, g)) if vid == ref_voucher_id.unwrap_or(0) && item_id == it.item_id => {
                        Some((nid, item_id, qty, b, e, g))
                    }
                    _ => return Err("Select a valid note line.".into()),
                }
            } else {
                if it.ref_item_id.is_some() {
                    return Err("Only credit/debit notes can reference an invoice line.".into());
                }
                None
            };
            if !it.qty.is_finite() || it.qty <= 0.0 {
                return Err("Item quantity must be greater than zero.".into());
            }
            if it.qty > 1_000_000_000.0 {
                return Err("Item quantity is too large.".into());
            }
            if it.rate < 0 {
                return Err("Item rate cannot be negative.".into());
            }
            if it.rate > 1_000_000_000_000 {
                return Err("Item rate is too large.".into());
            }
            let found: Option<(i64, String, String, f64, i64)> = conn
                .query_row(
                    "SELECT company_id, name, hsn, gst_rate, track_batches FROM stock_items WHERE id = ?1",
                    params![it.item_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()
                .map_err(db_err)?;
            let (_, item_name, hsn, gst_rate, track) = match found {
                Some(v) if v.0 == company_id => v,
                _ => return Err("Select a stock item of this company.".into()),
            };
            let track = track != 0;
            if !gst_rate.is_finite() || !(0.0..=100.0).contains(&gst_rate) {
                return Err("A stock item has an invalid GST rate. Fix it in Masters.".into());
            }
            let amount_f = it.qty * it.rate as f64;
            if !amount_f.is_finite() || amount_f > 1_000_000_000_000.0 {
                return Err("Item amount is too large.".into());
            }
            let gross = amount_f.round() as i64;
            let (discount, _taxable) = line_discount(gross, it)?;
            if let Some((nid, _item_id, note_qty, nb, ne, ng)) = note_line {
                if (note_qty - it.qty).abs() > 1e-6 {
                    return Err(format!(
                        "Invoice quantity must equal {} quantity for '{}'.",
                        if vtype == "sales" { "delivery note" } else { "receipt note" },
                        item_name
                    ));
                }
                let gid = resolve_godown(conn, company_id, ng)?;
                make_item(
                    it.item_id, it.qty, it.rate, gross, discount, &hsn, gst_rate,
                    nb, ne, gid, Some(nid),
                )?;
                continue;
            }
            let godown_id = resolve_godown(conn, company_id, it.godown_id)?;
            let batch_in = it.batch_no.clone().unwrap_or_default();
            let expiry_in = it.expiry_date.clone().unwrap_or_default();
            if !track {
                if !batch_in.trim().is_empty() || !expiry_in.trim().is_empty() {
                    return Err(format!("Item '{}' is not batch-wise.", item_name));
                }
                make_item(
                    it.item_id, it.qty, it.rate, gross, discount, &hsn, gst_rate,
                    String::new(), String::new(), godown_id, None,
                )?;
                continue;
            }
            let batch = clean_batch_no(&batch_in)?;
            let expiry = check_expiry(&expiry_in)?;
            if vtype == "purchase" {
                if batch.is_empty() {
                    return Err(format!("Enter a batch number for '{}'.", item_name));
                }
                let existing: Option<String> = conn
                    .query_row(
                        "SELECT vi.expiry_date FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
                         WHERE v.company_id = ?1 AND vi.item_id = ?2 AND vi.batch_no = ?3 COLLATE NOCASE
                           AND v.voucher_type = 'purchase' AND vi.batch_no <> ''
                           AND (?4 IS NULL OR v.id <> ?4)
                         LIMIT 1",
                        params![company_id, it.item_id, batch, exclude_voucher_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(db_err)?;
                if let Some(old) = existing {
                    if old != expiry {
                        return Err(format!(
                            "Batch '{}' of '{}' already has expiry {}.",
                            batch,
                            item_name,
                            if old.is_empty() { "(none)".to_string() } else { old }
                        ));
                    }
                }
                make_item(
                    it.item_id, it.qty, it.rate, gross, discount, &hsn, gst_rate,
                    batch, expiry, godown_id, None,
                )?;
            } else {
                let state = batch_state(conn, company_id, it.item_id, date, exclude_voucher_id)?;
                if !batch.is_empty() {
                    let avail: f64 = state
                        .iter()
                        .filter(|(b, _, _)| b.eq_ignore_ascii_case(&batch))
                        .map(|(_, _, q)| *q)
                        .sum();
                    if avail + 1e-9 < it.qty {
                        return Err(format!(
                            "Not enough stock in batch '{}' for '{}'.",
                            batch, item_name
                        ));
                    }
                    let row_expiry = state
                        .iter()
                        .find(|(b, _, _)| b.eq_ignore_ascii_case(&batch))
                        .map(|(_, e, _)| e.clone())
                        .unwrap_or_default();
                    if !expiry.is_empty() && expiry != row_expiry {
                        return Err(format!(
                            "Batch '{}' of '{}' has expiry {}.",
                            batch,
                            item_name,
                            if row_expiry.is_empty() { "(none)".to_string() } else { row_expiry }
                        ));
                    }
                    let row_batch = state
                        .iter()
                        .find(|(b, _, _)| b.eq_ignore_ascii_case(&batch))
                        .map(|(b, _, _)| b.clone())
                        .unwrap_or_else(|| batch.clone());
                    make_item(
                        it.item_id, it.qty, it.rate, gross, discount, &hsn, gst_rate,
                        row_batch, row_expiry.clone(), godown_id, None,
                    )?;
                } else {
                    let mut remaining = it.qty;
                    let mut chunks: Vec<(String, String, f64)> = Vec::new();
                    for (b, e, q) in &state {
                        if remaining <= 1e-9 {
                            break;
                        }
                        let take = remaining.min(*q);
                        if take > 1e-9 {
                            chunks.push((b.clone(), e.clone(), take));
                            remaining -= take;
                        }
                    }
                    if remaining > 1e-9 {
                        return Err(format!("Not enough stock for '{}'.", item_name));
                    }
                    let mut gross_used = 0i64;
                    let mut disc_used = 0i64;
                    for (idx, (b, e, take)) in chunks.iter().enumerate() {
                        let last = idx + 1 == chunks.len();
                        let cg = if last {
                            gross - gross_used
                        } else {
                            ((*take) * it.rate as f64).round() as i64
                        };
                        let cd = if last {
                            discount - disc_used
                        } else {
                            (discount as f64 * *take / it.qty).round() as i64
                        };
                        let cg = cg.max(0);
                        let cd = cd.clamp(0, cg);
                        gross_used += cg;
                        disc_used += cd;
                        make_item(
                            it.item_id, *take, it.rate, cg, cd, &hsn, gst_rate,
                            b.clone(), e.clone(), godown_id, None,
                        )?;
                    }
                }
            }
        }
        if taxable_total <= 0 {
            return Err("Voucher total must be greater than zero.".into());
        }
        let charges = validate_charges(
            conn,
            company_id,
            vtype,
            party,
            item_ledger,
            charges_input.unwrap_or(&[]),
            is_interstate,
        )?;
        let charges_total: i64 = charges.iter().map(|c| c.amount).sum();
        for c in &charges {
            cgst_total += c.cgst;
            sgst_total += c.sgst;
            igst_total += c.igst;
        }
        let invoice_total = taxable_total + cgst_total + sgst_total + igst_total + charges_total;
        let cgst_ledger = if cgst_total > 0 {
            Some(find_tax_ledger(conn, company_id, "cgst")?)
        } else {
            None
        };
        let sgst_ledger = if sgst_total > 0 {
            Some(find_tax_ledger(conn, company_id, "sgst")?)
        } else {
            None
        };
        let igst_ledger = if igst_total > 0 {
            Some(find_tax_ledger(conn, company_id, "igst")?)
        } else {
            None
        };
        for lid in [cgst_ledger, sgst_ledger, igst_ledger].into_iter().flatten() {
            if lid == party {
                return Err("Party ledger cannot be a GST tax ledger.".into());
            }
        }
        let mut entries: Vec<(i64, i64)>;
        if vtype == "sales" {
            entries = vec![(party, invoice_total), (item_ledger, -taxable_total)];
            if let Some(l) = cgst_ledger {
                entries.push((l, -cgst_total));
            }
            if let Some(l) = sgst_ledger {
                entries.push((l, -sgst_total));
            }
            if let Some(l) = igst_ledger {
                entries.push((l, -igst_total));
            }
            for c in &charges {
                entries.push((c.ledger_id, -c.amount));
            }
        } else {
            entries = vec![(item_ledger, taxable_total)];
            if let Some(l) = cgst_ledger {
                entries.push((l, cgst_total));
            }
            if let Some(l) = sgst_ledger {
                entries.push((l, sgst_total));
            }
            if let Some(l) = igst_ledger {
                entries.push((l, igst_total));
            }
            for c in &charges {
                entries.push((c.ledger_id, c.amount));
            }
            entries.push((party, -invoice_total));
        }
        let entry_cc = vec![header_cc; entries.len()];
        Ok(BuiltVoucher {
            cost_centres: entry_cc,
            entries,
            items: out_items,
            charges,
            party: Some(party),
            item_ledger: Some(item_ledger),
            ref_voucher: if note_mode { ref_voucher_id } else { None },
            taxable_value: taxable_total,
            cgst_amount: cgst_total,
            sgst_amount: sgst_total,
            igst_amount: igst_total,
            is_interstate,
        })
    } else {
        if vtype == "stock_journal" {
            return validate_stock_journal(
                conn,
                company_id,
                date,
                entries_input,
                items_input,
                charges_input,
                party_ledger_id,
                item_ledger_id,
                ref_voucher_id,
                exclude_voucher_id,
            );
        }
        if !items_input.clone().unwrap_or_default().is_empty() {
            return Err("Stock items are only allowed on sales, purchase, return and stock journal vouchers.".into());
        }
        if ref_voucher_id.is_some() {
            return Err("Only credit/debit notes can reference an original invoice.".into());
        }
        if !charges_input.unwrap_or(&[]).is_empty() {
            return Err("Other charges are only allowed on sales, purchase and return vouchers.".into());
        }
        let entries = entries_input.clone().unwrap_or_default();
        if entries.len() < 2 {
            return Err("Enter at least two ledger lines.".into());
        }
        let mut seen: HashSet<i64> = HashSet::new();
        let mut sum: i64 = 0;
        let mut has_cash_pos = false;
        let mut has_cash_neg = false;
        let mut out: Vec<(i64, i64)> = Vec::new();
        let mut out_cc: Vec<Option<i64>> = Vec::new();
        for e in &entries {
            if e.amount == 0 {
                return Err("Ledger amount cannot be zero.".into());
            }
            let (c, lname, key) = effective_group_key(conn, e.ledger_id)?;
            if c != company_id {
                return Err(format!("Ledger '{}' does not belong to this company.", lname));
            }
            if !seen.insert(e.ledger_id) {
                return Err(format!("Ledger '{}' appears more than once.", lname));
            }
            if matches!(key.as_deref(), Some("cash") | Some("bank")) {
                if e.amount > 0 {
                    has_cash_pos = true;
                } else {
                    has_cash_neg = true;
                }
            }
            sum += e.amount;
            out.push((e.ledger_id, e.amount));
            let cc = validate_cost_centre(conn, company_id, e.cost_centre_id.or(header_cc))?;
            out_cc.push(cc);
        }
        if sum != 0 {
            return Err(format!(
                "Voucher is not balanced. Debit and credit differ by {}.",
                money(sum.abs())
            ));
        }
        match vtype {
            "contra" => {
                for (lid, _) in &out {
                    let (_, lname, key) = effective_group_key(conn, *lid)?;
                    if !matches!(key.as_deref(), Some("cash") | Some("bank")) {
                        return Err(format!(
                            "Contra can use only cash or bank ledgers. '{}' is not one.",
                            lname
                        ));
                    }
                }
            }
            "payment" => {
                if !has_cash_neg {
                    return Err("Payment must credit a cash or bank ledger.".into());
                }
            }
            "receipt" => {
                if !has_cash_pos {
                    return Err("Receipt must debit a cash or bank ledger.".into());
                }
            }
            _ => {}
        }
        Ok(BuiltVoucher {
            cost_centres: out_cc,
            entries: out,
            items: Vec::new(),
            charges: Vec::new(),
            party: None,
            item_ledger: None,
            ref_voucher: None,
            taxable_value: 0,
            cgst_amount: 0,
            sgst_amount: 0,
            igst_amount: 0,
            is_interstate: false,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_stock_journal(
    conn: &Connection,
    company_id: i64,
    date: &str,
    entries_input: &Option<Vec<EntryInput>>,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    party_ledger_id: Option<i64>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
    exclude_voucher_id: Option<i64>,
) -> Result<BuiltVoucher, String> {
    if !entries_input.clone().unwrap_or_default().is_empty() {
        return Err("Stock Journal cannot have ledger entries.".into());
    }
    if party_ledger_id.is_some() || item_ledger_id.is_some() {
        return Err("Stock Journal cannot have a party or sales/purchase ledger.".into());
    }
    if ref_voucher_id.is_some() {
        return Err("Only credit/debit notes can reference an original invoice.".into());
    }
    if !charges_input.unwrap_or(&[]).is_empty() {
        return Err("Other charges are only allowed on sales, purchase and return vouchers.".into());
    }
    let items = items_input.clone().unwrap_or_default();
    if items.is_empty() {
        return Err("Add at least one stock item.".into());
    }
    let mut out_items: Vec<BuiltItem> = Vec::new();
    for it in &items {
        if !it.qty.is_finite() || it.qty <= 0.0 {
            return Err("Item quantity must be greater than zero.".into());
        }
        if it.qty > 1_000_000_000.0 {
            return Err("Item quantity is too large.".into());
        }
        let found: Option<(i64, String, String, f64, i64)> = conn
            .query_row(
                "SELECT company_id, name, hsn, gst_rate, track_batches FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db_err)?;
        let (_, item_name, hsn, gst_rate, track) = match found {
            Some(v) if v.0 == company_id => v,
            _ => return Err("Select a stock item of this company.".into()),
        };
        let track = track != 0;
        let from_id = resolve_godown(conn, company_id, it.godown_id)?;
        let to_raw = it
            .to_godown_id
            .ok_or_else(|| "Select the To godown.".to_string())?;
        let to_id = resolve_godown(conn, company_id, Some(to_raw)).map_err(|_| "Select a valid godown.".to_string())?;
        let to_item_id = match it.to_item_id {
            Some(id) if id != it.item_id => Some(id),
            _ => None,
        };
        if to_item_id.is_none() && from_id == to_id {
            return Err("From and To godowns must be different.".into());
        }
        let from_name = godown_name(conn, from_id)?;
        let batch = clean_batch_no(it.batch_no.as_deref().unwrap_or(""))?;
        let expiry = check_expiry(it.expiry_date.as_deref().unwrap_or(""))?;
        if !track && (!batch.is_empty() || !expiry.is_empty()) {
            return Err(format!("Item '{}' is not batch-wise.", item_name));
        }
        if track {
            if batch.is_empty() {
                return Err(format!("Enter a batch number for '{}'.", item_name));
            }
            let known: Option<String> = conn
                .query_row(
                    "SELECT vi.expiry_date FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
                     WHERE v.company_id = ?1 AND vi.item_id = ?2 AND vi.batch_no = ?3 COLLATE NOCASE
                       AND vi.batch_no <> '' AND v.voucher_type = 'purchase'
                     ORDER BY v.date DESC, v.id DESC LIMIT 1",
                    params![company_id, it.item_id, batch],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            let Some(known_exp) = known else {
                return Err(format!("Batch '{}' of '{}' was not found. Buy it first.", batch, item_name));
            };
            if known_exp != expiry {
                return Err(format!(
                    "Batch '{}' of '{}' has expiry {}.",
                    batch,
                    item_name,
                    if known_exp.is_empty() { "(none)".to_string() } else { known_exp }
                ));
            }
        }
        let avail = godown_qty(
            conn,
            company_id,
            it.item_id,
            from_id,
            if track { Some(&batch) } else { None },
            date,
            exclude_voucher_id,
        )?;
        if avail + 1e-9 < it.qty {
            return Err(format!(
                "Not enough stock of '{}' in {}.",
                item_name,
                from_name
            ));
        }
        if let Some(dest_id) = to_item_id {
            // Reclassification: the source item becomes the destination item at the same
            // FIFO cost. Both sides can sit in the same godown.
            let dest_found: Option<(i64, String, i64)> = conn
                .query_row(
                    "SELECT company_id, name, track_batches FROM stock_items WHERE id = ?1",
                    params![dest_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?;
            let (_, dest_name, dest_track) = match dest_found {
                Some(v) if v.0 == company_id => v,
                _ => return Err("Select a stock item of this company.".into()),
            };
            let dest_track = dest_track != 0;
            let dest_batch = clean_batch_no(it.to_batch_no.as_deref().unwrap_or(""))?;
            let dest_expiry = check_expiry(it.to_expiry_date.as_deref().unwrap_or(""))?;
            if !dest_track && (!dest_batch.is_empty() || !dest_expiry.is_empty()) {
                return Err(format!("Item '{}' is not batch-wise.", dest_name));
            }
            if dest_track && dest_batch.is_empty() {
                return Err(format!("Enter a batch number for '{}'.", dest_name));
            }
            let cost = crate::reports::preview_consume_cost(
                conn,
                company_id,
                it.item_id,
                date,
                exclude_voucher_id,
                it.qty,
                if track { Some(batch.as_str()) } else { None },
            )?;
            out_items.push(BuiltItem {
                item_id: it.item_id,
                qty: it.qty,
                rate: if it.qty > 1e-9 {
                    (cost as f64 / it.qty).round() as i64
                } else {
                    0
                },
                amount: cost,
                hsn: hsn.clone(),
                gst_rate: 0.0,
                cgst: 0,
                sgst: 0,
                igst: 0,
                ref_item_id: None,
                gross_amount: cost,
                discount_amount: 0,
                batch_no: batch,
                expiry_date: expiry,
                godown_id: from_id,
                to_godown_id: Some(to_id),
                item_role: String::new(),
                to_item_id: Some(dest_id),
                to_batch_no: if dest_track { dest_batch } else { String::new() },
                to_expiry_date: if dest_track { dest_expiry } else { String::new() },
            });
            continue;
        }
        out_items.push(BuiltItem {
            item_id: it.item_id,
            qty: it.qty,
            rate: 0,
            amount: 0,
            hsn: hsn.clone(),
            gst_rate: if track { gst_rate } else { 0.0 },
            cgst: 0,
            sgst: 0,
            igst: 0,
            ref_item_id: None,
            gross_amount: 0,
            discount_amount: 0,
            batch_no: batch,
            expiry_date: expiry,
            godown_id: from_id,
            to_godown_id: Some(to_id),
            item_role: String::new(),
            to_item_id: None,
            to_batch_no: String::new(),
            to_expiry_date: String::new(),
        });
    }
    Ok(BuiltVoucher {
            cost_centres: Vec::new(),
        entries: Vec::new(),
        items: out_items,
        charges: Vec::new(),
        party: None,
        item_ledger: None,
        ref_voucher: None,
        taxable_value: 0,
        cgst_amount: 0,
        sgst_amount: 0,
        igst_amount: 0,
        is_interstate: false,
    })
}

fn qty_text(q: f64) -> String {
    let s = format!("{:.4}", q);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn validate_return_voucher(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    date: &str,
    items_input: &Option<Vec<ItemInput>>,
    charges_input: Option<&[ChargeInput]>,
    party_ledger_id: Option<i64>,
    item_ledger_id: Option<i64>,
    ref_voucher_id: Option<i64>,
    exclude_voucher_id: Option<i64>,
) -> Result<BuiltVoucher, String> {
    let is_sales_return = vtype == "sales_return";
    let want_type = if is_sales_return { "sales" } else { "purchase" };
    let ref_id = ref_voucher_id.ok_or_else(|| "Select the original invoice.".to_string())?;
    let orig: Option<(i64, String, i64, String, Option<i64>, Option<i64>, i64)> = conn
        .query_row(
            "SELECT company_id, voucher_type, voucher_no, date, party_ledger_id, item_ledger_id, is_interstate
             FROM vouchers WHERE id = ?1",
            params![ref_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let (oc, otype, ono, odate, oparty, oitem_ledger, ointer) =
        orig.ok_or_else(|| "Original invoice not found.".to_string())?;
    if oc != company_id {
        return Err("Original invoice does not belong to this company.".into());
    }
    if otype != want_type {
        return Err(format!(
            "A {} must reference a {} invoice.",
            voucher_type_title(vtype),
            if is_sales_return { "sales" } else { "purchase" }
        ));
    }
    let oparty = oparty.ok_or_else(|| "Original invoice has no party ledger.".to_string())?;
    let oitem_ledger = oitem_ledger.ok_or_else(|| "Original invoice has no item ledger.".to_string())?;
    let party = match party_ledger_id {
        Some(p) if p == oparty => p,
        Some(_) => return Err("Return party must match the original invoice.".into()),
        None => oparty,
    };
    let item_ledger = match item_ledger_id {
        Some(l) if l == oitem_ledger => l,
        Some(_) => return Err("Return ledger must match the original invoice.".into()),
        None => oitem_ledger,
    };
    if date < odate.as_str() {
        return Err(format!(
            "Return date cannot be before the original invoice date ({}).",
            odate
        ));
    }
    let items = items_input.clone().unwrap_or_default();
    if items.is_empty() {
        return Err("Add at least one stock item to return.".into());
    }
    let is_interstate = ointer != 0;
    let mut seen: HashSet<i64> = HashSet::new();
    let mut out_items: Vec<BuiltItem> = Vec::new();
    let mut taxable_total: i64 = 0;
    let mut cgst_total: i64 = 0;
    let mut sgst_total: i64 = 0;
    let mut igst_total: i64 = 0;
    for it in &items {
        let ref_item_id = it
            .ref_item_id
            .ok_or_else(|| "Each return line must come from the original invoice.".to_string())?;
        if !seen.insert(ref_item_id) {
            return Err("Each invoice line can appear only once in a return.".into());
        }
        if !it.qty.is_finite() || it.qty <= 0.0 {
            return Err("Return quantity must be greater than zero.".into());
        }
        if it.qty > 1_000_000_000.0 {
            return Err("Return quantity is too large.".into());
        }
        let line: Option<(i64, f64, i64, String, f64, i64, String, String, Option<i64>)> = conn
            .query_row(
                "SELECT item_id, qty, rate, hsn, gst_rate, discount_amount, batch_no, expiry_date, godown_id
                 FROM voucher_items WHERE id = ?1 AND voucher_id = ?2",
                params![ref_item_id, ref_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let (orig_item_id, sold_qty, orig_rate, hsn, gst_rate, orig_discount, batch_no, expiry_date, orig_godown) = line
            .ok_or_else(|| "A return line does not belong to the selected invoice.".to_string())?;
        if it.item_id != orig_item_id {
            return Err("A return line item does not match the original invoice.".into());
        }
        let returned: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(vi.qty), 0) FROM voucher_items vi
                 JOIN vouchers v ON v.id = vi.voucher_id
                 WHERE vi.ref_item_id = ?1 AND v.voucher_type = ?2
                   AND (?3 IS NULL OR v.id <> ?3)",
                params![ref_item_id, vtype, exclude_voucher_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let returnable = (sold_qty - returned).max(0.0);
        if it.qty > returnable + 1e-9 {
            let name: String = conn
                .query_row(
                    "SELECT name FROM stock_items WHERE id = ?1",
                    params![orig_item_id],
                    |r| r.get(0),
                )
                .unwrap_or_else(|_| "Item".into());
            return Err(format!(
                "Return quantity for '{}' exceeds the returnable quantity ({}).",
                name,
                qty_text(returnable)
            ));
        }
        if !gst_rate.is_finite() || !(0.0..=100.0).contains(&gst_rate) {
            return Err("Original invoice line has an invalid GST rate.".into());
        }
        let amount_f = it.qty * orig_rate as f64;
        if !amount_f.is_finite() || amount_f > 1_000_000_000_000.0 {
            return Err("Return amount is too large.".into());
        }
        let gross = amount_f.round() as i64;
        let discount = if sold_qty > 1e-9 {
            (orig_discount as f64 * it.qty / sold_qty).round() as i64
        } else {
            0
        };
        let discount = discount.clamp(0, gross);
        let amount = gross - discount;
        if amount <= 0 {
            return Err("Return total must be greater than zero.".into());
        }
        let (cg, sg, ig) = gst_split(amount, gst_rate, is_interstate);
        taxable_total += amount;
        cgst_total += cg;
        sgst_total += sg;
        igst_total += ig;
        let godown = resolve_godown(conn, company_id, orig_godown)?;
        out_items.push(BuiltItem {
            item_id: orig_item_id,
            qty: it.qty,
            rate: orig_rate,
            amount,
            hsn,
            gst_rate,
            cgst: cg,
            sgst: sg,
            igst: ig,
            ref_item_id: Some(ref_item_id),
            gross_amount: gross,
            discount_amount: discount,
            batch_no,
            expiry_date,
            godown_id: godown,
            to_godown_id: None,
            item_role: String::new(),
            to_item_id: None,
            to_batch_no: String::new(),
            to_expiry_date: String::new(),
        });
    }
    let charges = validate_charges(
        conn,
        company_id,
        vtype,
        party,
        item_ledger,
        charges_input.unwrap_or(&[]),
        is_interstate,
    )?;
    let charges_total: i64 = charges.iter().map(|c| c.amount).sum();
    for c in &charges {
        cgst_total += c.cgst;
        sgst_total += c.sgst;
        igst_total += c.igst;
    }
    let invoice_total = taxable_total + cgst_total + sgst_total + igst_total + charges_total;
    let orig_total = bill_party_amount(conn, ref_id)?;
    let other_returns = bill_returns(conn, ref_id, exclude_voucher_id, None)?;
    let allocated = bill_allocated(conn, ref_id, None, None)?;
    if allocated > orig_total - other_returns - invoice_total {
        return Err("This invoice has payment allocations. Reduce them first.".into());
    }
    let cgst_ledger = if cgst_total > 0 {
        Some(find_tax_ledger(conn, company_id, "cgst")?)
    } else {
        None
    };
    let sgst_ledger = if sgst_total > 0 {
        Some(find_tax_ledger(conn, company_id, "sgst")?)
    } else {
        None
    };
    let igst_ledger = if igst_total > 0 {
        Some(find_tax_ledger(conn, company_id, "igst")?)
    } else {
        None
    };
    for lid in [cgst_ledger, sgst_ledger, igst_ledger].into_iter().flatten() {
        if lid == party {
            return Err("Party ledger cannot be a GST tax ledger.".into());
        }
    }
    let mut entries: Vec<(i64, i64)>;
    if is_sales_return {
        // Reverse a sale: debit sales, tax and charges, credit party.
        entries = vec![(party, -invoice_total), (item_ledger, taxable_total)];
        if let Some(l) = cgst_ledger {
            entries.push((l, cgst_total));
        }
        if let Some(l) = sgst_ledger {
            entries.push((l, sgst_total));
        }
        if let Some(l) = igst_ledger {
            entries.push((l, igst_total));
        }
        for c in &charges {
            entries.push((c.ledger_id, c.amount));
        }
    } else {
        // Reverse a purchase: debit party, credit purchase, tax and charges.
        entries = vec![(party, invoice_total), (item_ledger, -taxable_total)];
        if let Some(l) = cgst_ledger {
            entries.push((l, -cgst_total));
        }
        if let Some(l) = sgst_ledger {
            entries.push((l, -sgst_total));
        }
        if let Some(l) = igst_ledger {
            entries.push((l, -igst_total));
        }
        for c in &charges {
            entries.push((c.ledger_id, -c.amount));
        }
    }
    let _ = ono;
    Ok(BuiltVoucher {
            cost_centres: Vec::new(),
        entries,
        items: out_items,
        charges,
        party: Some(party),
        item_ledger: Some(item_ledger),
        ref_voucher: Some(ref_id),
        taxable_value: taxable_total,
        cgst_amount: cgst_total,
        sgst_amount: sgst_total,
        igst_amount: igst_total,
        is_interstate,
    })
}

fn insert_voucher_lines(
    tx: &rusqlite::Transaction,
    voucher_id: i64,
    entries: &[(i64, i64)],
    cost_centres: &[Option<i64>],
    items: &[BuiltItem],
) -> Result<(), String> {
    for (i, (lid, amount)) in entries.iter().enumerate() {
        let cc = cost_centres.get(i).copied().flatten();
        tx.execute(
            "INSERT INTO voucher_entries (voucher_id, ledger_id, amount, position, cost_centre_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![voucher_id, lid, amount, i as i64, cc],
        )
        .map_err(db_err)?;
    }
    for (i, it) in items.iter().enumerate() {
        tx.execute(
            "INSERT INTO voucher_items (voucher_id, item_id, qty, rate, amount, hsn, gst_rate, cgst_amount, sgst_amount, igst_amount, position, ref_item_id, gross_amount, discount_amount, batch_no, expiry_date, godown_id, to_godown_id, item_role, to_item_id, to_batch_no, to_expiry_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
            params![
                voucher_id, it.item_id, it.qty, it.rate, it.amount, it.hsn, it.gst_rate,
                it.cgst, it.sgst, it.igst, i as i64, it.ref_item_id,
                it.gross_amount, it.discount_amount, it.batch_no, it.expiry_date,
                it.godown_id, it.to_godown_id, it.item_role,
                it.to_item_id, it.to_batch_no, it.to_expiry_date
            ],
        )
        .map_err(db_err)?;
    }
    Ok(())
}

fn insert_voucher_charges(
    tx: &rusqlite::Transaction,
    voucher_id: i64,
    charges: &[BuiltCharge],
) -> Result<(), String> {
    for (i, c) in charges.iter().enumerate() {
        tx.execute(
            "INSERT INTO voucher_charges (voucher_id, ledger_id, amount, position, gst_rate, cgst_amount, sgst_amount, igst_amount) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![voucher_id, c.ledger_id, c.amount, i as i64, c.gst_rate, c.cgst, c.sgst, c.igst],
        )
        .map_err(db_err)?;
    }
    Ok(())
}

pub fn create_voucher(conn: &mut Connection, input: &VoucherInput) -> Result<VoucherDetail, String> {
    let vtype = input.voucher_type.as_str();
    if !VOUCHER_TYPES.contains(&vtype) {
        return Err("Unknown voucher type.".into());
    }
    if vtype == "payroll" {
        return Err("Use Run Payroll in the Payroll screen to post payroll.".into());
    }
    if !valid_date(&input.date) {
        return Err("Enter a valid voucher date (YYYY-MM-DD).".into());
    }
    let books_from = company_books_from(conn, input.company_id)?;
    if input.date < books_from {
        return Err(format!(
            "Voucher date cannot be before the books beginning date ({}).",
            books_from
        ));
    }
    let lock_date = company_lock_date(conn, input.company_id)?;
    if !lock_date.is_empty() && input.date <= lock_date {
        return Err(locked_error(&lock_date));
    }
    let narration = input.narration.clone().unwrap_or_default().trim().to_string();
    if narration.chars().count() > 500 {
        return Err("Narration is too long (max 500 characters).".into());
    }
    let (instrument_type, instrument_no, instrument_date) = normalize_instrument(vtype, input)?;
    let tx = conn.transaction().map_err(db_err)?;
    let built = validate_voucher(
        &tx,
        input.company_id,
        vtype,
        &input.date,
        &input.entries,
        &input.items,
        input.charges.as_deref(),
        input.party_ledger_id,
        input.item_ledger_id,
        input.ref_voucher_id,
        None,
        input.cost_centre_id,
    )?;
    let due_date = if matches!(vtype, "sales" | "purchase") {
        let party = built
            .party
            .ok_or_else(|| "Select a party ledger.".to_string())?;
        bill_due_date(&tx, &input.date, party)?
    } else {
        String::new()
    };
    let allocations = validate_allocations(
        &tx,
        input.company_id,
        vtype,
        &built.entries,
        input.bill_allocations.as_deref().unwrap_or(&[]),
        None,
    )?;
    let voucher_no: i64 = match input.voucher_no {
        Some(n) => {
            if n <= 0 {
                return Err("Voucher number must be greater than zero.".into());
            }
            if n > 1_000_000_000 {
                return Err("Voucher number is too large.".into());
            }
            let used: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1 AND voucher_type = ?2 AND voucher_no = ?3",
                    params![input.company_id, vtype, n],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            if used > 0 {
                return Err(format!(
                    "Voucher number {} already exists for {}. Enter another number.",
                    n,
                    voucher_type_title(vtype)
                ));
            }
            n
        }
        None => tx
            .query_row(
                "SELECT COALESCE(MAX(voucher_no), 0) + 1 FROM vouchers WHERE company_id = ?1 AND voucher_type = ?2",
                params![input.company_id, vtype],
                |r| r.get(0),
            )
            .map_err(db_err)?,
    };
    tx.execute(
        "INSERT INTO vouchers (company_id, voucher_type, voucher_no, date, narration, party_ledger_id, item_ledger_id, taxable_value, cgst_amount, sgst_amount, igst_amount, is_interstate, ref_voucher_id, due_date, instrument_type, instrument_no, instrument_date)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            input.company_id, vtype, voucher_no, input.date, narration, built.party, built.item_ledger,
            built.taxable_value, built.cgst_amount, built.sgst_amount, built.igst_amount,
            if built.is_interstate { 1 } else { 0 }, built.ref_voucher, due_date,
            instrument_type, instrument_no, instrument_date
        ],
    )
    .map_err(db_err)?;
    let vid = tx.last_insert_rowid();
    insert_voucher_lines(&tx, vid, &built.entries, &built.cost_centres, &built.items)?;
    insert_voucher_charges(&tx, vid, &built.charges)?;
    insert_bill_allocations(&tx, input.company_id, vid, &allocations)?;
    let detail = if allocations.is_empty() {
        format!("{} #{} on {}", voucher_type_title(vtype), voucher_no, input.date)
    } else {
        format!(
            "{} #{} on {} ({} bill allocation(s))",
            voucher_type_title(vtype),
            voucher_no,
            input.date,
            allocations.len()
        )
    };
    audit(
        &tx,
        input.company_id,
        "create",
        "voucher",
        Some(vid),
        &detail,
    )?;
    tx.commit().map_err(db_err)?;
    get_voucher(conn, vid)
}

/// Expired batches an outbound stock voucher (Sale or Delivery Note) would
/// consume on `date`. This is a warning only: saving the voucher is still
/// allowed.
pub fn sale_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
    exclude_voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    if !valid_date(date) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let mut out: Vec<ExpiredBatchRow> = Vec::new();
    for it in items {
        if !it.qty.is_finite() || it.qty <= 0.0 {
            continue;
        }
        let found: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT company_id, name, track_batches FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, name, track)) = found else {
            continue;
        };
        if cid != company_id || track == 0 {
            continue;
        }
        let state = batch_state(conn, company_id, it.item_id, date, exclude_voucher_id)?;
        let wanted = it.batch_no.clone().unwrap_or_default().trim().to_string();
        let mut push_expired = |batch: &str, expiry: &str, qty: f64| {
            if !expiry.is_empty() && expiry < date && qty > 1e-9 {
                out.push(ExpiredBatchRow {
                    item_id: it.item_id,
                    item_name: name.clone(),
                    batch_no: batch.to_string(),
                    expiry_date: expiry.to_string(),
                    qty,
                });
            }
        };
        if !wanted.is_empty() {
            if let Some((b, e, q)) = state
                .iter()
                .find(|(b, _, _)| b.eq_ignore_ascii_case(&wanted))
            {
                push_expired(b, e, it.qty.min(*q));
            }
        } else {
            let mut remaining = it.qty;
            for (b, e, q) in &state {
                if remaining <= 1e-9 {
                    break;
                }
                let take = remaining.min(*q);
                if take > 1e-9 {
                    push_expired(b, e, take);
                    remaining -= take;
                }
            }
        }
        }
    Ok(out)
}

/// General name for the outbound expired batch preview (Sale, Delivery Note).
pub fn voucher_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
    exclude_voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    sale_expired_batches(conn, company_id, date, items, exclude_voucher_id)
}

/// Expired batches a Purchase voucher would receive on `date`. Each batch-wise
/// line with an expiry date before the voucher date is listed once with its
/// quantity. This is a warning only: saving the voucher is still allowed.
pub fn purchase_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
) -> Result<Vec<ExpiredBatchRow>, String> {
    if !valid_date(date) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let mut out: Vec<ExpiredBatchRow> = Vec::new();
    for it in items {
        if !it.qty.is_finite() || it.qty <= 0.0 {
            continue;
        }
        let found: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT company_id, name, track_batches FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, name, track)) = found else {
            continue;
        };
        if cid != company_id || track == 0 {
            continue;
        }
        let batch = it.batch_no.clone().unwrap_or_default().trim().to_string();
        let expiry = it.expiry_date.clone().unwrap_or_default().trim().to_string();
        if expiry.is_empty() || !valid_date(&expiry) || expiry.as_str() >= date {
            continue;
        }
        out.push(ExpiredBatchRow {
            item_id: it.item_id,
            item_name: name,
            batch_no: batch,
            expiry_date: expiry,
            qty: it.qty,
        });
    }
    Ok(out)
}

/// General name for the inbound expired batch preview (Purchase, Receipt Note).
pub fn inbound_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
) -> Result<Vec<ExpiredBatchRow>, String> {
    purchase_expired_batches(conn, company_id, date, items)
}

/// Expired batches a Credit Note or Debit Note returns on `date`. A return
/// line takes the batch and expiry of the original invoice line. When that
/// batch is batch-wise and its expiry is before the return date, the line is
/// listed. This is a warning only: saving the return is still allowed.
pub fn return_expired_batches(
    conn: &Connection,
    company_id: i64,
    vtype: &str,
    date: &str,
    items: &[ItemInput],
) -> Result<Vec<ExpiredBatchRow>, String> {
    if !valid_date(date) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    if !matches!(vtype, "sales_return" | "purchase_return") {
        return Err("Expired batch check is only for credit and debit notes.".into());
    }
    let mut out: Vec<ExpiredBatchRow> = Vec::new();
    for it in items {
        if !it.qty.is_finite() || it.qty <= 0.0 {
            continue;
        }
        let Some(ref_item_id) = it.ref_item_id else {
            continue;
        };
        let found: Option<(i64, String, i64, String, String)> = conn
            .query_row(
                "SELECT si.company_id, si.name, si.track_batches, vi.batch_no, vi.expiry_date
                 FROM voucher_items vi JOIN stock_items si ON si.id = vi.item_id
                 WHERE vi.id = ?1",
                params![ref_item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, name, track, batch, expiry)) = found else {
            continue;
        };
        if cid != company_id || track == 0 {
            continue;
        }
        let expiry = expiry.trim().to_string();
        if expiry.is_empty() || !valid_date(&expiry) || expiry.as_str() >= date {
            continue;
        }
        out.push(ExpiredBatchRow {
            item_id: it.item_id,
            item_name: name,
            batch_no: batch,
            expiry_date: expiry,
            qty: it.qty,
        });
    }
    Ok(out)
}

/// Expired batches a Stock Journal moves on `date`. A batch-wise line whose
/// expiry date is before the journal date is listed. The line expiry must
/// match the batch expiry, so the line is enough. This is a warning only:
/// saving the journal is still allowed.
pub fn stock_journal_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
) -> Result<Vec<ExpiredBatchRow>, String> {
    if !valid_date(date) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let mut out = purchase_expired_batches(conn, company_id, date, items)?;
    // A reclassification line can also make an already expired destination batch.
    for it in items {
        let Some(dest_id) = it.to_item_id else { continue };
        if dest_id == it.item_id {
            continue;
        }
        let found: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT company_id, name, track_batches FROM stock_items WHERE id = ?1",
                params![dest_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, name, track)) = found else { continue };
        if cid != company_id || track == 0 {
            continue;
        }
        let expiry = it.to_expiry_date.clone().unwrap_or_default().trim().to_string();
        if !expiry.is_empty() && valid_date(&expiry) && expiry.as_str() < date {
            out.push(ExpiredBatchRow {
                item_id: dest_id,
                item_name: name,
                batch_no: it.to_batch_no.clone().unwrap_or_else(|| String::new()).trim().to_string(),
                expiry_date: expiry,
                qty: it.qty,
            });
        }
    }
    Ok(out)
}

/// Expired batches a Manufacturing Journal uses or makes on `date`. Consume
/// lines are checked like a Sale: a named batch takes from the batch state,
/// and a blank batch takes stock in FEFO order. Produce lines use the expiry
/// date on the line, like a Purchase. This is a warning only: saving the
/// journal is still allowed.
pub fn manufacturing_expired_batches(
    conn: &Connection,
    company_id: i64,
    date: &str,
    items: &[ItemInput],
    exclude_voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    if !valid_date(date) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let mut out: Vec<ExpiredBatchRow> = Vec::new();
    for it in items {
        if !it.qty.is_finite() || it.qty <= 0.0 {
            continue;
        }
        let found: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT company_id, name, track_batches FROM stock_items WHERE id = ?1",
                params![it.item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, name, track)) = found else {
            continue;
        };
        if cid != company_id || track == 0 {
            continue;
        }
        let role = it.item_role.as_deref().unwrap_or("");
        if role == "produce" {
            let batch = it.batch_no.clone().unwrap_or_default().trim().to_string();
            let expiry = it.expiry_date.clone().unwrap_or_default().trim().to_string();
            if !expiry.is_empty() && valid_date(&expiry) && expiry.as_str() < date {
                out.push(ExpiredBatchRow {
                    item_id: it.item_id,
                    item_name: name,
                    batch_no: batch,
                    expiry_date: expiry,
                    qty: it.qty,
                });
            }
            continue;
        }
        if role != "consume" {
            continue;
        }
        let state = batch_state(conn, company_id, it.item_id, date, exclude_voucher_id)?;
        let wanted = it.batch_no.clone().unwrap_or_default().trim().to_string();
        let mut push_expired = |batch: &str, expiry: &str, qty: f64| {
            if !expiry.is_empty() && expiry < date && qty > 1e-9 {
                out.push(ExpiredBatchRow {
                    item_id: it.item_id,
                    item_name: name.clone(),
                    batch_no: batch.to_string(),
                    expiry_date: expiry.to_string(),
                    qty,
                });
            }
        };
        if !wanted.is_empty() {
            if let Some((b, e, q)) = state
                .iter()
                .find(|(b, _, _)| b.eq_ignore_ascii_case(&wanted))
            {
                push_expired(b, e, it.qty.min(*q));
            }
        } else {
            let mut remaining = it.qty;
            for (b, e, q) in &state {
                if remaining <= 1e-9 {
                    break;
                }
                let take = remaining.min(*q);
                if take > 1e-9 {
                    push_expired(b, e, take);
                    remaining -= take;
                }
            }
        }
    }
    Ok(out)
}

/// Find or create the interest income/expense ledger used for interest journals.
fn ensure_interest_ledger(
    conn: &mut Connection,
    company_id: i64,
    name: &str,
    group_key: &str,
) -> Result<i64, String> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM ledgers WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![company_id, name],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let gid: i64 = conn
        .query_row(
            "SELECT id FROM groups WHERE company_id = ?1 AND system_key = ?2",
            params![company_id, group_key],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let led = create_ledger(
        conn,
        &LedgerInput {
            company_id,
            name: name.to_string(),
            group_id: gid,
            opening_balance: 0,
            gstin: None,
            state: None,
            gst_type: None,
            address: None,
            credit_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
            interest_rate: None,
            interest_grace_days: None,
        },
    )?;
    Ok(led.id)
}

/// Post overdue interest shown in Receivables/Payables to the books as one
/// Journal voucher per party dated `as_on`. Receivable: Dr party, Cr Interest
/// Income. Payable: Dr Interest Expense, Cr party. A party already posted for
/// the same date is skipped, so running it twice does not double the entry.
pub fn post_interest(
    conn: &mut Connection,
    company_id: i64,
    kind: &str,
    as_on: &str,
) -> Result<InterestPostingResult, String> {
    let books_from = company_books_from(conn, company_id)?;
    let report = crate::reports::outstanding(conn, company_id, as_on, kind)?;
    if as_on < books_from.as_str() {
        return Err(format!(
            "Voucher date cannot be before the books beginning date ({}).",
            books_from
        ));
    }
    let lock_date = company_lock_date(conn, company_id)?;
    if !lock_date.is_empty() && as_on <= lock_date.as_str() {
        return Err(locked_error(&lock_date));
    }
    let mut parties: Vec<(i64, String, i64)> = Vec::new();
    for row in &report.rows {
        if row.interest <= 0 {
            continue;
        }
        if let Some(p) = parties.iter_mut().find(|p| p.0 == row.party_ledger_id) {
            p.2 += row.interest;
        } else {
            parties.push((row.party_ledger_id, row.party_name.clone(), row.interest));
        }
    }
    let total_interest: i64 = parties.iter().map(|p| p.2).sum();
    let mut result = InterestPostingResult {
        kind: kind.to_string(),
        as_on: as_on.to_string(),
        rows: Vec::new(),
        total_interest,
        posted_total: 0,
        posted_count: 0,
        skipped_count: 0,
        interest_ledger_name: String::new(),
    };
    if parties.is_empty() {
        return Ok(result);
    }
    let (ledger_name, group_key) = if kind == "receivable" {
        ("Interest Income", "indirect_incomes")
    } else {
        ("Interest Expense", "indirect_expenses")
    };
    let ledger_id = ensure_interest_ledger(conn, company_id, ledger_name, group_key)?;
    result.interest_ledger_name = ledger_name.to_string();
    let narration = format!("Interest up to {}", as_on);
    for (party_id, party_name, interest) in parties {
        let existing: Option<(i64, i64)> = conn
            .query_row(
                "SELECT v.id, v.voucher_no FROM vouchers v
                 JOIN voucher_entries e ON e.voucher_id = v.id
                 WHERE v.company_id = ?1 AND v.voucher_type = 'journal' AND v.date = ?2
                   AND v.narration = ?3 AND e.ledger_id = ?4 LIMIT 1",
                params![company_id, as_on, narration, party_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((vid, vno)) = existing {
            result.skipped_count += 1;
            result.rows.push(InterestPostingRow {
                party_ledger_id: party_id,
                party_name,
                interest,
                status: "already_posted".into(),
                voucher_id: Some(vid),
                voucher_no: Some(vno),
            });
            continue;
        }
        let entries = if kind == "receivable" {
            vec![
                EntryInput {
                    ledger_id: party_id,
                    amount: interest,
                    cost_centre_id: None,
                },
                EntryInput {
                    ledger_id,
                    amount: -interest,
                    cost_centre_id: None,
                },
            ]
        } else {
            vec![
                EntryInput {
                    ledger_id,
                    amount: interest,
                    cost_centre_id: None,
                },
                EntryInput {
                    ledger_id: party_id,
                    amount: -interest,
                    cost_centre_id: None,
                },
            ]
        };
        let input = VoucherInput {
            company_id,
            voucher_type: "journal".into(),
            date: as_on.to_string(),
            narration: Some(narration.clone()),
            entries: Some(entries),
            ..Default::default()
        };
        let v = create_voucher(conn, &input)?;
        result.posted_count += 1;
        result.posted_total += interest;
        result.rows.push(InterestPostingRow {
            party_ledger_id: party_id,
            party_name,
            interest,
            status: "posted".into(),
            voucher_id: Some(v.id),
            voucher_no: Some(v.voucher_no),
        });
    }
    Ok(result)
}

pub fn update_voucher(conn: &mut Connection, voucher_id: i64, input: &VoucherInput) -> Result<VoucherDetail, String> {
    let existing: Option<(i64, String, i64, Option<i64>, String)> = conn
        .query_row(
            "SELECT company_id, voucher_type, voucher_no, ref_voucher_id, date FROM vouchers WHERE id = ?1",
            params![voucher_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, vtype, voucher_no, existing_ref, existing_date) =
        existing.ok_or_else(|| "Voucher not found.".to_string())?;
    if input.company_id != company_id {
        return Err("Company does not match the voucher.".into());
    }
    if input.voucher_type != vtype {
        return Err("Voucher type cannot be changed. Delete and re-enter instead.".into());
    }
    if vtype == "payroll" {
        return Err("Payroll vouchers are posted from the Payroll screen and cannot be edited here.".into());
    }
    if is_return_type(&vtype) {
        if input.ref_voucher_id != existing_ref {
            return Err("Original invoice cannot be changed on a return. Delete and re-enter instead.".into());
        }
    } else if matches!(vtype.as_str(), "sales" | "purchase") && existing_ref.is_some() {
        if input.ref_voucher_id != existing_ref {
            return Err("The linked delivery/receipt note cannot be changed.".into());
        }
    } else {
        let children: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT voucher_type FROM vouchers WHERE ref_voucher_id = ?1")
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![voucher_id], |r| r.get::<_, String>(0))
                .map_err(db_err)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(db_err)?);
            }
            out
        };
        if !children.is_empty() {
            if matches!(vtype.as_str(), "sales" | "purchase") {
                let returns = children
                    .iter()
                    .filter(|t| matches!(t.as_str(), "sales_return" | "purchase_return"))
                    .count();
                if returns > 0 {
                    return Err(format!(
                        "This {} has {} return voucher(s). Delete them first to edit it.",
                        voucher_type_title(&vtype).to_lowercase(),
                        returns
                    ));
                }
            } else if matches!(vtype.as_str(), "sales_order" | "purchase_order") {
                return Err(format!(
                    "Order #{} has linked vouchers. Delete them first.",
                    voucher_no
                ));
            } else if matches!(vtype.as_str(), "delivery_note" | "receipt_note") {
                return Err("This note is invoiced. Delete the invoice first.".into());
            }
        }
    }
    let alloc_refs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bill_allocations WHERE bill_voucher_id = ?1",
            params![voucher_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if alloc_refs > 0 {
        return Err("This bill has payment allocations. Remove them first.".into());
    }
    if !valid_date(&input.date) {
        return Err("Enter a valid voucher date (YYYY-MM-DD).".into());
    }
    let books_from = company_books_from(conn, company_id)?;
    if input.date < books_from {
        return Err(format!(
            "Voucher date cannot be before the books beginning date ({}).",
            books_from
        ));
    }
    let lock_date = company_lock_date(conn, company_id)?;
    if !lock_date.is_empty() && (existing_date <= lock_date || input.date <= lock_date) {
        return Err(locked_error(&lock_date));
    }
    let narration = input.narration.clone().unwrap_or_default().trim().to_string();
    if narration.chars().count() > 500 {
        return Err("Narration is too long (max 500 characters).".into());
    }
    let (instrument_type, instrument_no, instrument_date) = normalize_instrument(&vtype, input)?;
    let tx = conn.transaction().map_err(db_err)?;
    let built = validate_voucher(
        &tx,
        company_id,
        &vtype,
        &input.date,
        &input.entries,
        &input.items,
        input.charges.as_deref(),
        input.party_ledger_id,
        input.item_ledger_id,
        input.ref_voucher_id,
        Some(voucher_id),
        input.cost_centre_id,
    )?;
    let due_date = if matches!(vtype.as_str(), "sales" | "purchase") {
        let party = built
            .party
            .ok_or_else(|| "Select a party ledger.".to_string())?;
        bill_due_date(&tx, &input.date, party)?
    } else {
        String::new()
    };
    let allocations = validate_allocations(
        &tx,
        company_id,
        &vtype,
        &built.entries,
        input.bill_allocations.as_deref().unwrap_or(&[]),
        Some(voucher_id),
    )?;
    tx.execute(
        "UPDATE vouchers SET date = ?1, narration = ?2, party_ledger_id = ?3, item_ledger_id = ?4,
            taxable_value = ?5, cgst_amount = ?6, sgst_amount = ?7, igst_amount = ?8, is_interstate = ?9,
            ref_voucher_id = ?10, due_date = ?11, instrument_type = ?12, instrument_no = ?13,
            instrument_date = ?14, updated_at = datetime('now') WHERE id = ?15",
        params![
            input.date, narration, built.party, built.item_ledger, built.taxable_value, built.cgst_amount,
            built.sgst_amount, built.igst_amount, if built.is_interstate { 1 } else { 0 }, built.ref_voucher,
            due_date, instrument_type, instrument_no, instrument_date, voucher_id
        ],
    )
    .map_err(db_err)?;
    tx.execute("DELETE FROM voucher_entries WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM voucher_items WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM voucher_charges WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM bill_allocations WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    insert_voucher_lines(&tx, voucher_id, &built.entries, &built.cost_centres, &built.items)?;
    insert_voucher_charges(&tx, voucher_id, &built.charges)?;
    insert_bill_allocations(&tx, company_id, voucher_id, &allocations)?;
    let detail = if allocations.is_empty() {
        format!("{} #{} on {}", voucher_type_title(&vtype), voucher_no, input.date)
    } else {
        format!(
            "{} #{} on {} ({} bill allocation(s))",
            voucher_type_title(&vtype),
            voucher_no,
            input.date,
            allocations.len()
        )
    };
    audit(
        &tx,
        company_id,
        "update",
        "voucher",
        Some(voucher_id),
        &detail,
    )?;
    tx.commit().map_err(db_err)?;
    get_voucher(conn, voucher_id)
}

pub fn delete_voucher(conn: &mut Connection, voucher_id: i64) -> Result<(), String> {
    let existing: Option<(i64, String, i64, String)> = conn
        .query_row(
            "SELECT company_id, voucher_type, voucher_no, date FROM vouchers WHERE id = ?1",
            params![voucher_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (company_id, vtype, voucher_no, date) =
        existing.ok_or_else(|| "Voucher not found.".to_string())?;
    if vtype == "payroll" {
        return Err("Payroll vouchers cannot be deleted from Day Book. They are kept for audit.".into());
    }
    let lock_date = company_lock_date(conn, company_id)?;
    if !lock_date.is_empty() && date <= lock_date {
        return Err(locked_error(&lock_date));
    }
    let children: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT voucher_type FROM vouchers WHERE ref_voucher_id = ?1")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![voucher_id], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        out
    };
    if !children.is_empty() {
        if matches!(vtype.as_str(), "sales_order" | "purchase_order") {
            return Err(format!(
                "Order #{} has linked vouchers. Delete them first.",
                voucher_no
            ));
        } else if matches!(vtype.as_str(), "delivery_note" | "receipt_note") {
            return Err("This note is invoiced. Delete the invoice first.".into());
        } else {
            let returns = children
                .iter()
                .filter(|t| matches!(t.as_str(), "sales_return" | "purchase_return"))
                .count();
            if returns > 0 {
                return Err(format!(
                    "Cannot delete {} #{}: {} return voucher(s) refer to it. Delete them first.",
                    voucher_type_title(&vtype),
                    voucher_no,
                    returns
                ));
            }
        }
    }
    let alloc_refs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bill_allocations WHERE bill_voucher_id = ?1",
            params![voucher_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if alloc_refs > 0 {
        return Err("This bill has payment allocations. Remove them first.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM voucher_entries WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM voucher_items WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM voucher_charges WHERE voucher_id = ?1", params![voucher_id])
        .map_err(db_err)?;
    tx.execute("DELETE FROM vouchers WHERE id = ?1", params![voucher_id])
        .map_err(db_err)?;
    audit(
        &tx,
        company_id,
        "delete",
        "voucher",
        Some(voucher_id),
        &format!("{} #{} on {}", voucher_type_title(&vtype), voucher_no, date),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

pub fn get_voucher(conn: &Connection, voucher_id: i64) -> Result<VoucherDetail, String> {
    let row: Option<(i64, i64, String, i64, String, String, String, String, String, String, Option<i64>, Option<i64>, Option<i64>, i64, i64, i64, i64, i64)> = conn
        .query_row(
            "SELECT id, company_id, voucher_type, voucher_no, date, narration, due_date, instrument_type,
                    instrument_no, instrument_date, party_ledger_id, item_ledger_id,
                    ref_voucher_id, taxable_value, cgst_amount, sgst_amount, igst_amount, is_interstate
             FROM vouchers WHERE id = ?1",
            params![voucher_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                    r.get(14)?,
                    r.get(15)?,
                    r.get(16)?,
                    r.get(17)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let (
        id,
        company_id,
        voucher_type,
        voucher_no,
        date,
        narration,
        due_date,
        instrument_type,
        instrument_no,
        instrument_date,
        party_ledger_id,
        item_ledger_id,
        ref_voucher_id,
        taxable_value,
        cgst_amount,
        sgst_amount,
        igst_amount,
        is_interstate,
    ) = row.ok_or_else(|| "Voucher not found.".to_string())?;
    let mut ref_voucher_no = None;
    let mut ref_voucher_type = None;
    if let Some(rid) = ref_voucher_id {
        let r: Option<(i64, String)> = conn
            .query_row(
                "SELECT voucher_no, voucher_type FROM vouchers WHERE id = ?1",
                params![rid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((no, vt)) = r {
            ref_voucher_no = Some(no);
            ref_voucher_type = Some(vt);
        }
    }
    let mut party_name = None;
    let mut party_gstin = None;
    let mut party_state = None;
    if let Some(pid) = party_ledger_id {
        let p: Option<(String, String, String)> = conn
            .query_row(
                "SELECT name, gstin, state FROM ledgers WHERE id = ?1",
                params![pid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((pn, pg, ps)) = p {
            party_name = Some(pn);
            party_gstin = Some(pg);
            party_state = Some(ps);
        }
    }
    let mut item_ledger_name = None;
    if let Some(lid) = item_ledger_id {
        item_ledger_name = conn
            .query_row("SELECT name FROM ledgers WHERE id = ?1", params![lid], |r| r.get::<_, String>(0))
            .optional()
            .map_err(db_err)?;
    }
    let mut stmt = conn
        .prepare(
            "SELECT e.ledger_id, l.name, g.name, e.amount, e.cost_centre_id, cc.name, cat.name
             FROM voucher_entries e JOIN ledgers l ON l.id = e.ledger_id JOIN groups g ON g.id = l.group_id
             LEFT JOIN cost_centres cc ON cc.id = e.cost_centre_id
             LEFT JOIN cost_categories cat ON cat.id = cc.category_id
             WHERE e.voucher_id = ?1 ORDER BY e.position ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let entry_rows = stmt
        .query_map(params![voucher_id], |r| {
            Ok(VoucherEntryView {
                ledger_id: r.get(0)?,
                ledger_name: r.get(1)?,
                group_name: r.get(2)?,
                amount: r.get(3)?,
                cost_centre_id: r.get(4)?,
                cost_centre_name: r.get(5)?,
                cost_centre_category: r.get(6)?,
            })
        })
        .map_err(db_err)?;
    let mut entries = Vec::new();
    for e in entry_rows {
        entries.push(e.map_err(db_err)?);
    }
    let mut stmt = conn
        .prepare(
            "SELECT vi.item_id, si.name, u.name, u.decimals, vi.qty, vi.rate, vi.amount,
                    vi.hsn, vi.gst_rate, vi.cgst_amount, vi.sgst_amount, vi.igst_amount, vi.ref_item_id,
                    vi.gross_amount, vi.discount_amount, vi.batch_no, vi.expiry_date,
                    vi.godown_id, COALESCE(fg.name, ''), vi.to_godown_id, COALESCE(tg.name, ''),
                    vi.item_role, rv.id, rv.voucher_no, rv.voucher_type, vi.id,
                    vi.to_item_id, vi.to_batch_no, vi.to_expiry_date, COALESCE(tsi.name, '')
             FROM voucher_items vi JOIN stock_items si ON si.id = vi.item_id JOIN units u ON u.id = si.unit_id
             LEFT JOIN godowns fg ON fg.id = vi.godown_id
             LEFT JOIN godowns tg ON tg.id = vi.to_godown_id
             LEFT JOIN stock_items tsi ON tsi.id = vi.to_item_id
             LEFT JOIN voucher_items rvi ON rvi.id = vi.ref_item_id
             LEFT JOIN vouchers rv ON rv.id = rvi.voucher_id
             WHERE vi.voucher_id = ?1 ORDER BY vi.position ASC, vi.id ASC",
        )
        .map_err(db_err)?;
    let item_rows = stmt
        .query_map(params![voucher_id], |r| {
            Ok(VoucherItemView {
                id: r.get(25)?,
                item_id: r.get(0)?,
                item_name: r.get(1)?,
                unit_name: r.get(2)?,
                unit_decimals: r.get(3)?,
                qty: r.get(4)?,
                rate: r.get(5)?,
                amount: r.get(6)?,
                hsn: r.get(7)?,
                gst_rate: r.get(8)?,
                cgst_amount: r.get(9)?,
                sgst_amount: r.get(10)?,
                igst_amount: r.get(11)?,
                ref_item_id: r.get(12)?,
                gross_amount: r.get(13)?,
                discount_amount: r.get(14)?,
                batch_no: r.get(15)?,
                expiry_date: r.get(16)?,
                godown_id: r.get(17)?,
                godown_name: r.get(18)?,
                to_godown_id: r.get(19)?,
                to_godown_name: r.get(20)?,
                item_role: r.get(21)?,
                ref_voucher_id: r.get(22)?,
                ref_voucher_no: r.get(23)?,
                ref_voucher_type: r.get(24)?,
                to_item_id: r.get(26)?,
                to_batch_no: r.get(27)?,
                to_expiry_date: r.get(28)?,
                to_item_name: r.get(29)?,
            })
        })
        .map_err(db_err)?;
    let mut items = Vec::new();
    for it in item_rows {
        items.push(it.map_err(db_err)?);
    }
    let total: i64 = entries.iter().filter(|e| e.amount > 0).map(|e| e.amount).sum();
    let mut charges: Vec<VoucherChargeView> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT c.ledger_id, l.name, c.amount, c.gst_rate, c.cgst_amount, c.sgst_amount, c.igst_amount FROM voucher_charges c
                 JOIN ledgers l ON l.id = c.ledger_id
                 WHERE c.voucher_id = ?1 ORDER BY c.position ASC, c.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![voucher_id], |r| {
                Ok(VoucherChargeView {
                    ledger_id: r.get(0)?,
                    ledger_name: r.get(1)?,
                    amount: r.get(2)?,
                    gst_rate: r.get(3)?,
                    cgst_amount: r.get(4)?,
                    sgst_amount: r.get(5)?,
                    igst_amount: r.get(6)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            charges.push(row.map_err(db_err)?);
        }
    }
    let mut bill_allocations: Vec<BillAllocationView> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT ba.bill_voucher_id, ba.ledger_id, b.voucher_type, b.voucher_no, b.date, ba.amount
                 FROM bill_allocations ba JOIN vouchers b ON b.id = ba.bill_voucher_id
                 WHERE ba.voucher_id = ?1 ORDER BY b.date ASC, b.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![voucher_id], |r| {
                Ok(BillAllocationView {
                    bill_voucher_id: r.get(0)?,
                    ledger_id: r.get(1)?,
                    bill_voucher_type: r.get(2)?,
                    bill_voucher_no: r.get(3)?,
                    bill_date: r.get(4)?,
                    amount: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            bill_allocations.push(row.map_err(db_err)?);
        }
    }
    let voucher_prefix = stored_prefix(conn, company_id, &voucher_type);
    Ok(VoucherDetail {
        id,
        company_id,
        voucher_type,
        voucher_no,
        voucher_prefix,
        date,
        narration,
        due_date,
        instrument_type,
        instrument_no,
        instrument_date,
        party_ledger_id,
        item_ledger_id,
        ref_voucher_id,
        ref_voucher_no,
        ref_voucher_type,
        party_name,
        party_gstin,
        party_state,
        item_ledger_name,
        total,
        taxable_value,
        cgst_amount,
        sgst_amount,
        igst_amount,
        is_interstate: is_interstate != 0,
        entries,
        items,
        charges,
        bill_allocations,
    })
}

pub fn list_invoice_options(
    conn: &Connection,
    company_id: i64,
    kind: &str,
) -> Result<Vec<InvoiceOption>, String> {
    let vtype = match kind {
        "sales" => "sales",
        "purchase" => "purchase",
        _ => return Err("Invoice kind must be 'sales' or 'purchase'.".into()),
    };
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_no, v.date, COALESCE(l.name, ''),
                    (SELECT COALESCE(SUM(e.amount), 0) FROM voucher_entries e
                     WHERE e.voucher_id = v.id AND e.amount > 0)
             FROM vouchers v LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             WHERE v.company_id = ?1 AND v.voucher_type = ?2 AND v.party_ledger_id IS NOT NULL
             ORDER BY v.date DESC, v.voucher_no DESC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, vtype], |r| {
            Ok(InvoiceOption {
                id: r.get(0)?,
                voucher_no: r.get(1)?,
                date: r.get(2)?,
                party_name: r.get(3)?,
                total: r.get(4)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn return_source(
    conn: &Connection,
    voucher_id: i64,
    exclude_voucher_id: Option<i64>,
) -> Result<ReturnSource, String> {
    let row: Option<(String, i64, String, Option<i64>, Option<i64>, i64)> = conn
        .query_row(
            "SELECT voucher_type, voucher_no, date, party_ledger_id, item_ledger_id, is_interstate
             FROM vouchers WHERE id = ?1",
            params![voucher_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let (voucher_type, voucher_no, date, party_ledger_id, item_ledger_id, is_interstate) =
        row.ok_or_else(|| "Original invoice not found.".to_string())?;
    if voucher_type != "sales" && voucher_type != "purchase" {
        return Err("Only sales and purchase invoices can be returned.".into());
    }
    let party_ledger_id = party_ledger_id
        .ok_or_else(|| "Original invoice has no party ledger.".to_string())?;
    let item_ledger_id = item_ledger_id
        .ok_or_else(|| "Original invoice has no item ledger.".to_string())?;
    let party_name: String = conn
        .query_row(
            "SELECT name FROM ledgers WHERE id = ?1",
            params![party_ledger_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .unwrap_or_default();
    let item_ledger_name: String = conn
        .query_row(
            "SELECT name FROM ledgers WHERE id = ?1",
            params![item_ledger_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .unwrap_or_default();
    let return_type = if voucher_type == "sales" {
        "sales_return"
    } else {
        "purchase_return"
    };
    let mut stmt = conn
        .prepare(
            "SELECT vi.id, vi.item_id, si.name, u.name, u.decimals, vi.hsn, vi.gst_rate,
                    vi.rate, vi.amount, vi.qty, vi.discount_amount, vi.batch_no,
                    COALESCE((
                        SELECT SUM(r.qty) FROM voucher_items r
                        JOIN vouchers rv ON rv.id = r.voucher_id
                        WHERE r.ref_item_id = vi.id AND rv.voucher_type = ?2
                          AND (?3 IS NULL OR rv.id <> ?3)
                    ), 0) AS returned
             FROM voucher_items vi
             JOIN stock_items si ON si.id = vi.item_id
             JOIN units u ON u.id = si.unit_id
             WHERE vi.voucher_id = ?1
             ORDER BY vi.position ASC, vi.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![voucher_id, return_type, exclude_voucher_id], |r| {
            let sold: f64 = r.get(9)?;
            let returned: f64 = r.get(12)?;
            Ok(ReturnableItem {
                voucher_item_id: r.get(0)?,
                item_id: r.get(1)?,
                item_name: r.get(2)?,
                unit_name: r.get(3)?,
                unit_decimals: r.get(4)?,
                hsn: r.get(5)?,
                gst_rate: r.get(6)?,
                rate: r.get(7)?,
                amount: r.get(8)?,
                sold_qty: sold,
                returned_qty: returned,
                returnable_qty: (sold - returned).max(0.0),
                discount_amount: r.get(10)?,
                batch_no: r.get(11)?,
            })
        })
        .map_err(db_err)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row.map_err(db_err)?);
    }
    Ok(ReturnSource {
        voucher_id,
        voucher_type,
        voucher_no,
        date,
        party_ledger_id,
        party_name,
        item_ledger_id,
        item_ledger_name,
        is_interstate: is_interstate != 0,
        items,
    })
}

pub fn list_vouchers_range(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<VoucherDetail>, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates.".into());
    }
    if from > to {
        return Err("From date must be on or before To date.".into());
    }
    struct Base {
        id: i64,
        company_id: i64,
        voucher_type: String,
        voucher_no: i64,
        date: String,
        narration: String,
        due_date: String,
        instrument_type: String,
        instrument_no: String,
        instrument_date: String,
        party_ledger_id: Option<i64>,
        item_ledger_id: Option<i64>,
        ref_voucher_id: Option<i64>,
        taxable_value: i64,
        cgst_amount: i64,
        sgst_amount: i64,
        igst_amount: i64,
        is_interstate: i64,
        ref_voucher_no: Option<i64>,
        ref_voucher_type: Option<String>,
        party_name: Option<String>,
        party_gstin: Option<String>,
        party_state: Option<String>,
        item_ledger_name: Option<String>,
    }
    let mut base: Vec<Base> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT v.id, v.company_id, v.voucher_type, v.voucher_no, v.date, v.narration,
                        v.due_date, v.instrument_type, v.instrument_no, v.instrument_date,
                        v.party_ledger_id, v.item_ledger_id, v.ref_voucher_id, v.taxable_value,
                        v.cgst_amount, v.sgst_amount, v.igst_amount, v.is_interstate,
                        rv.voucher_no, rv.voucher_type, pl.name, pl.gstin, pl.state, il.name
                 FROM vouchers v
                 LEFT JOIN vouchers rv ON rv.id = v.ref_voucher_id
                 LEFT JOIN ledgers pl ON pl.id = v.party_ledger_id
                 LEFT JOIN ledgers il ON il.id = v.item_ledger_id
                 WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3
                 ORDER BY v.date ASC, v.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, from, to], |r| {
                Ok(Base {
                    id: r.get(0)?,
                    company_id: r.get(1)?,
                    voucher_type: r.get(2)?,
                    voucher_no: r.get(3)?,
                    date: r.get(4)?,
                    narration: r.get(5)?,
                    due_date: r.get(6)?,
                    instrument_type: r.get(7)?,
                    instrument_no: r.get(8)?,
                    instrument_date: r.get(9)?,
                    party_ledger_id: r.get(10)?,
                    item_ledger_id: r.get(11)?,
                    ref_voucher_id: r.get(12)?,
                    taxable_value: r.get(13)?,
                    cgst_amount: r.get(14)?,
                    sgst_amount: r.get(15)?,
                    igst_amount: r.get(16)?,
                    is_interstate: r.get(17)?,
                    ref_voucher_no: r.get(18)?,
                    ref_voucher_type: r.get(19)?,
                    party_name: r.get(20)?,
                    party_gstin: r.get(21)?,
                    party_state: r.get(22)?,
                    item_ledger_name: r.get(23)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            base.push(row.map_err(db_err)?);
        }
    }
    if base.is_empty() {
        return Ok(Vec::new());
    }
    let mut prefixes: HashMap<String, String> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT voucher_type, prefix FROM voucher_prefixes WHERE company_id = ?1")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(db_err)?;
        for row in rows {
            let (t, p) = row.map_err(db_err)?;
            prefixes.insert(t, p);
        }
    }
    let mut entries_by: HashMap<i64, Vec<VoucherEntryView>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT e.voucher_id, e.ledger_id, l.name, g.name, e.amount, e.cost_centre_id, cc.name, cat.name
                 FROM voucher_entries e
                 JOIN vouchers v ON v.id = e.voucher_id
                 JOIN ledgers l ON l.id = e.ledger_id
                 JOIN groups g ON g.id = l.group_id
                 LEFT JOIN cost_centres cc ON cc.id = e.cost_centre_id
                 LEFT JOIN cost_categories cat ON cat.id = cc.category_id
                 WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3
                 ORDER BY e.voucher_id ASC, e.position ASC, e.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, from, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    VoucherEntryView {
                        ledger_id: r.get(1)?,
                        ledger_name: r.get(2)?,
                        group_name: r.get(3)?,
                        amount: r.get(4)?,
                        cost_centre_id: r.get(5)?,
                        cost_centre_name: r.get(6)?,
                        cost_centre_category: r.get(7)?,
                    },
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (vid, entry) = row.map_err(db_err)?;
            entries_by.entry(vid).or_default().push(entry);
        }
    }
    let mut items_by: HashMap<i64, Vec<VoucherItemView>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT vi.voucher_id, vi.item_id, si.name, u.name, u.decimals, vi.qty, vi.rate, vi.amount,
                        vi.hsn, vi.gst_rate, vi.cgst_amount, vi.sgst_amount, vi.igst_amount, vi.ref_item_id,
                        vi.gross_amount, vi.discount_amount, vi.batch_no, vi.expiry_date,
                        vi.godown_id, COALESCE(fg.name, ''), vi.to_godown_id, COALESCE(tg.name, ''),
                        vi.item_role, rv.id, rv.voucher_no, rv.voucher_type, vi.id,
                        vi.to_item_id, vi.to_batch_no, vi.to_expiry_date, COALESCE(tsi.name, '')
                 FROM voucher_items vi
                 JOIN vouchers v ON v.id = vi.voucher_id
                 JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 LEFT JOIN godowns fg ON fg.id = vi.godown_id
                 LEFT JOIN godowns tg ON tg.id = vi.to_godown_id
                 LEFT JOIN stock_items tsi ON tsi.id = vi.to_item_id
                 LEFT JOIN voucher_items rvi ON rvi.id = vi.ref_item_id
                 LEFT JOIN vouchers rv ON rv.id = rvi.voucher_id
                 WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3
                 ORDER BY vi.voucher_id ASC, vi.position ASC, vi.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, from, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    VoucherItemView {
                        id: r.get(26)?,
                        item_id: r.get(1)?,
                        item_name: r.get(2)?,
                        unit_name: r.get(3)?,
                        unit_decimals: r.get(4)?,
                        qty: r.get(5)?,
                        rate: r.get(6)?,
                        amount: r.get(7)?,
                        hsn: r.get(8)?,
                        gst_rate: r.get(9)?,
                        cgst_amount: r.get(10)?,
                        sgst_amount: r.get(11)?,
                        igst_amount: r.get(12)?,
                        ref_item_id: r.get(13)?,
                        gross_amount: r.get(14)?,
                        discount_amount: r.get(15)?,
                        batch_no: r.get(16)?,
                        expiry_date: r.get(17)?,
                        godown_id: r.get(18)?,
                        godown_name: r.get(19)?,
                        to_godown_id: r.get(20)?,
                        to_godown_name: r.get(21)?,
                        item_role: r.get(22)?,
                        ref_voucher_id: r.get(23)?,
                        ref_voucher_no: r.get(24)?,
                        ref_voucher_type: r.get(25)?,
                        to_item_id: r.get(27)?,
                        to_batch_no: r.get(28)?,
                        to_expiry_date: r.get(29)?,
                        to_item_name: r.get(30)?,
                    },
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (vid, item) = row.map_err(db_err)?;
            items_by.entry(vid).or_default().push(item);
        }
    }
    let mut charges_by: HashMap<i64, Vec<VoucherChargeView>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT c.voucher_id, c.ledger_id, l.name, c.amount, c.gst_rate, c.cgst_amount, c.sgst_amount, c.igst_amount
                 FROM voucher_charges c
                 JOIN vouchers v ON v.id = c.voucher_id
                 JOIN ledgers l ON l.id = c.ledger_id
                 WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3
                 ORDER BY c.voucher_id ASC, c.position ASC, c.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, from, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    VoucherChargeView {
                        ledger_id: r.get(1)?,
                        ledger_name: r.get(2)?,
                        amount: r.get(3)?,
                        gst_rate: r.get(4)?,
                        cgst_amount: r.get(5)?,
                        sgst_amount: r.get(6)?,
                        igst_amount: r.get(7)?,
                    },
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (vid, charge) = row.map_err(db_err)?;
            charges_by.entry(vid).or_default().push(charge);
        }
    }
    let mut allocs_by: HashMap<i64, Vec<BillAllocationView>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT ba.voucher_id, ba.bill_voucher_id, ba.ledger_id, b.voucher_type, b.voucher_no, b.date, ba.amount
                 FROM bill_allocations ba
                 JOIN vouchers v ON v.id = ba.voucher_id
                 JOIN vouchers b ON b.id = ba.bill_voucher_id
                 WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3
                 ORDER BY ba.voucher_id ASC, b.date ASC, b.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, from, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    BillAllocationView {
                        bill_voucher_id: r.get(1)?,
                        ledger_id: r.get(2)?,
                        bill_voucher_type: r.get(3)?,
                        bill_voucher_no: r.get(4)?,
                        bill_date: r.get(5)?,
                        amount: r.get(6)?,
                    },
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (vid, alloc) = row.map_err(db_err)?;
            allocs_by.entry(vid).or_default().push(alloc);
        }
    }
    let mut out = Vec::with_capacity(base.len());
    for b in base {
        let entries = entries_by.remove(&b.id).unwrap_or_default();
        let total: i64 = entries.iter().filter(|e| e.amount > 0).map(|e| e.amount).sum();
        let voucher_prefix = prefixes.get(&b.voucher_type).cloned().unwrap_or_default();
        out.push(VoucherDetail {
            id: b.id,
            company_id: b.company_id,
            voucher_type: b.voucher_type,
            voucher_no: b.voucher_no,
            voucher_prefix,
            date: b.date,
            narration: b.narration,
            due_date: b.due_date,
            instrument_type: b.instrument_type,
            instrument_no: b.instrument_no,
            instrument_date: b.instrument_date,
            party_ledger_id: b.party_ledger_id,
            item_ledger_id: b.item_ledger_id,
            ref_voucher_id: b.ref_voucher_id,
            ref_voucher_no: b.ref_voucher_no,
            ref_voucher_type: b.ref_voucher_type,
            party_name: b.party_name,
            party_gstin: b.party_gstin,
            party_state: b.party_state,
            item_ledger_name: b.item_ledger_name,
            total,
            taxable_value: b.taxable_value,
            cgst_amount: b.cgst_amount,
            sgst_amount: b.sgst_amount,
            igst_amount: b.igst_amount,
            is_interstate: b.is_interstate != 0,
            entries,
            items: items_by.remove(&b.id).unwrap_or_default(),
            charges: charges_by.remove(&b.id).unwrap_or_default(),
            bill_allocations: allocs_by.remove(&b.id).unwrap_or_default(),
        });
    }
    Ok(out)
}

pub fn list_audit(
    conn: &Connection,
    company_id: i64,
    limit: i64,
    user_name: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Vec<AuditRow>, String> {
    let limit = limit.clamp(1, 1000);
    let user = user_name.map(|s| s.trim().to_string()).unwrap_or_default();
    let from = from.map(|s| s.trim().to_string()).unwrap_or_default();
    let to = to.map(|s| s.trim().to_string()).unwrap_or_default();
    let mut stmt = conn
        .prepare(
            "SELECT id, ts, user_name, action, entity, entity_id, detail FROM audit_log
             WHERE company_id = ?1
               AND (?2 = '' OR user_name = ?2 COLLATE NOCASE)
               AND (?3 = '' OR date(ts) >= ?3)
               AND (?4 = '' OR date(ts) <= ?4)
             ORDER BY id DESC LIMIT ?5",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, user, from, to, limit], |r| {
            Ok(AuditRow {
                id: r.get(0)?,
                ts: r.get(1)?,
                user_name: r.get(2)?,
                action: r.get(3)?,
                entity: r.get(4)?,
                entity_id: r.get(5)?,
                detail: r.get(6)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

// ---------------- Backup and restore ----------------

const BACKUP_TABLES: &[&str] = &[
    "companies",
    "groups",
    "ledgers",
    "stock_groups",
    "units",
    "stock_items",
    "vouchers",
    "voucher_entries",
    "voucher_items",
    "audit_log",
    "pay_heads",
    "employees",
    "attendance",
    "payroll_runs",
    "payroll_lines",
    "payroll_line_items",
    "users",
    "app_settings",
];

pub(crate) fn check_database(conn: &Connection) -> Result<(i64, i64), String> {
    db::integrity_check(conn)?;
    for table in BACKUP_TABLES {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if found == 0 {
            return Err(format!("Missing table '{}'.", table));
        }
    }
    let companies: i64 = conn
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .map_err(db_err)?;
    let vouchers: i64 = conn
        .query_row("SELECT COUNT(*) FROM vouchers", [], |r| r.get(0))
        .map_err(db_err)?;
    Ok((companies, vouchers))
}

pub(crate) fn write_backup(conn: &Connection, backups_dir: &Path, prefix: &str) -> Result<String, String> {
    std::fs::create_dir_all(backups_dir).map_err(|e| format!("Cannot create backup folder: {}", e))?;
    db::secure_dir(backups_dir);
    let ts: String = conn
        .query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    let mut path = backups_dir.join(format!("{}-{}.db", prefix, ts));
    let mut n = 1;
    while path.exists() {
        path = backups_dir.join(format!("{}-{}-{}.db", prefix, ts, n));
        n += 1;
    }
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy().to_string()])
        .map_err(|e| format!("Backup failed: {}", e))?;
    db::secure_file(&path);
    Ok(path.to_string_lossy().to_string())
}

pub fn export_backup(conn: &Connection, backups_dir: &Path) -> Result<String, String> {
    let path = write_backup(conn, backups_dir, "ZledgerCraft-backup")?;
    let _ = audit(conn, 0, "backup", "database", None, "Manual backup");
    Ok(path)
}

/// Backup on app exit. Keeps the last `keep` auto backups and never touches
/// manual backups or pre-restore copies. Returns None when there is nothing
/// to back up yet.
pub fn auto_backup(conn: &Connection, backups_dir: &Path, keep: usize) -> Result<Option<String>, String> {
    auto_backup_with_detail(conn, backups_dir, keep, "Backup on exit")
}

fn auto_backup_with_detail(
    conn: &Connection,
    backups_dir: &Path,
    keep: usize,
    detail: &str,
) -> Result<Option<String>, String> {
    let companies: i64 = conn
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .map_err(db_err)?;
    if companies == 0 {
        return Ok(None);
    }
    let keep = keep.max(1);
    let path = write_backup(conn, backups_dir, "ZledgerCraft-auto")?;
    let mut autos: Vec<(String, std::time::SystemTime, String)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(backups_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = match p.file_name().and_then(|n| n.to_str()) {
                Some(n) if n.starts_with("ZledgerCraft-auto-") && n.ends_with(".db") => n.to_string(),
                _ => continue,
            };
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            autos.push((name, modified, p.to_string_lossy().to_string()));
        }
    }
    // Newest first by modified time. Same-second copies use the longer name
    // (a -N suffix) as the newer one.
    autos.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.0.len().cmp(&a.0.len()))
            .then(b.0.cmp(&a.0))
    });
    for (_, _, old) in autos.into_iter().skip(keep) {
        let _ = std::fs::remove_file(old);
    }
    let _ = audit(conn, 0, "auto_backup", "database", None, detail);
    Ok(Some(path))
}

/// Backup on a timer while the app stays open. `hours` 0 means off.
/// Writes a copy only when the newest auto backup is older than `hours`.
pub fn scheduled_backup(
    conn: &Connection,
    backups_dir: &Path,
    keep: usize,
    hours: i64,
) -> Result<Option<String>, String> {
    if hours <= 0 {
        return Ok(None);
    }
    let companies: i64 = conn
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .map_err(db_err)?;
    if companies == 0 {
        return Ok(None);
    }
    let mut newest: Option<std::time::SystemTime> = None;
    if let Ok(entries) = std::fs::read_dir(backups_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = match p.file_name().and_then(|n| n.to_str()) {
                Some(n) if n.starts_with("ZledgerCraft-auto-") && n.ends_with(".db") => n.to_string(),
                _ => continue,
            };
            let _ = name;
            if let Ok(m) = entry.metadata().and_then(|m| m.modified()) {
                if newest.map(|t| m > t).unwrap_or(true) {
                    newest = Some(m);
                }
            }
        }
    }
    let due_secs = (hours as u64) * 3600;
    if let Some(t) = newest {
        if let Ok(elapsed) = std::time::SystemTime::now().duration_since(t) {
            if elapsed.as_secs() < due_secs {
                return Ok(None);
            }
        }
    }
    auto_backup_with_detail(conn, backups_dir, keep, "Scheduled backup")
}

/// Default number of auto backups kept on exit.
pub const AUTO_BACKUP_KEEP: usize = 5;

pub fn list_backups(backups_dir: &Path) -> Result<Vec<BackupInfo>, String> {
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(backups_dir).map_err(|e| format!("Cannot read backup folder: {}", e))?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let (name, encrypted) = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) if n.ends_with(".db") => (n.to_string(), false),
            Some(n) if n.ends_with(".zcb") => (n.to_string(), true),
            _ => continue,
        };
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        out.push(BackupInfo {
            name,
            size_bytes: meta.len() as i64,
            modified,
            encrypted,
        });
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    Ok(out)
}

fn open_backup_checked(backup_path: &Path) -> Result<Connection, String> {
    if !backup_path.is_file() {
        return Err("Backup file not found.".into());
    }
    let conn = Connection::open_with_flags(backup_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "Backup file is not a valid ZledgerCraft database.".to_string())?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(2));
    check_database(&conn)
        .map_err(|e| format!("Backup file is not a valid ZledgerCraft database: {}", e))?;
    Ok(conn)
}

const ENC_MAGIC: &[u8; 8] = b"ZCBK1\0\0\0";
const ENC_HEADER_LEN: usize = 8 + 16 + 12;
#[cfg(test)]
const BACKUP_PBKDF2_ITERATIONS: u32 = 1_000;
#[cfg(not(test))]
const BACKUP_PBKDF2_ITERATIONS: u32 = 120_000;

fn check_backup_passphrase(passphrase: &str) -> Result<(), String> {
    let n = passphrase.chars().count();
    if n < 8 {
        return Err("Passphrase must have at least 8 characters.".into());
    }
    if n > 100 {
        return Err("Passphrase is too long.".into());
    }
    if passphrase != passphrase.trim() {
        return Err("Passphrase must not start or end with a space.".into());
    }
    Ok(())
}

fn derive_backup_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let iterations = std::num::NonZeroU32::new(BACKUP_PBKDF2_ITERATIONS).unwrap();
    let mut key = [0u8; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        salt,
        passphrase.as_bytes(),
        &mut key,
    );
    Ok(key)
}

fn encrypt_backup_bytes(plain: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let rng = SystemRandom::new();
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    rng.fill(&mut salt)
        .map_err(|_| "Cannot create a random encryption key.".to_string())?;
    rng.fill(&mut nonce)
        .map_err(|_| "Cannot create a random encryption key.".to_string())?;
    let key_bytes = derive_backup_key(passphrase, &salt)?;
    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "Cannot prepare backup encryption.".to_string())?;
    let key = LessSafeKey::new(unbound);
    let mut out = Vec::with_capacity(ENC_HEADER_LEN + plain.len() + 16);
    out.extend_from_slice(ENC_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    let aad = out.clone();
    let mut body = plain.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::from(&aad[..]),
        &mut body,
    )
    .map_err(|_| "Backup encryption failed.".to_string())?;
    out.extend_from_slice(&body);
    Ok(out)
}

fn decrypt_backup_bytes(data: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let bad = || "Wrong passphrase or damaged backup file.".to_string();
    if data.len() < ENC_HEADER_LEN + 16 || &data[..8] != ENC_MAGIC {
        return Err(bad());
    }
    let salt = &data[8..24];
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&data[24..36]);
    let aad = &data[..ENC_HEADER_LEN];
    let key_bytes = derive_backup_key(passphrase, salt)?;
    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes).map_err(|_| bad())?;
    let key = LessSafeKey::new(unbound);
    let mut body = data[ENC_HEADER_LEN..].to_vec();
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad),
            &mut body,
        )
        .map_err(|_| bad())?;
    Ok(plain.to_vec())
}

fn temp_backup_work_path(backups_dir: &Path, tag: &str) -> std::path::PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    backups_dir.join(format!(".zledgercraft-{}-{}-{}.tmp", tag, std::process::id(), n))
}

/// Create an encrypted manual backup. The passphrase is never stored.
pub fn encrypted_backup(
    conn: &Connection,
    backups_dir: &Path,
    passphrase: &str,
) -> Result<String, String> {
    check_backup_passphrase(passphrase)?;
    std::fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Cannot create backup folder: {}", e))?;
    db::secure_dir(backups_dir);
    let ts: String = conn
        .query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    let mut path = backups_dir.join(format!("ZledgerCraft-backup-{}.zcb", ts));
    let mut n = 1;
    while path.exists() {
        path = backups_dir.join(format!("ZledgerCraft-backup-{}-{}.zcb", ts, n));
        n += 1;
    }
    let tmp = temp_backup_work_path(backups_dir, "enc");
    conn.execute("VACUUM INTO ?1", params![tmp.to_string_lossy().to_string()])
        .map_err(|e| format!("Backup failed: {}", e))?;
    let plain = match std::fs::read(&tmp) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Backup failed: {}", e));
        }
    };
    let _ = std::fs::remove_file(&tmp);
    let encrypted = encrypt_backup_bytes(&plain, passphrase)?;
    std::fs::write(&path, encrypted).map_err(|e| format!("Backup failed: {}", e))?;
    db::secure_file(&path);
    let _ = audit(conn, 0, "backup_encrypted", "database", None, "Encrypted manual backup");
    Ok(path.to_string_lossy().to_string())
}

fn restore_backup_named(
    conn: &mut Connection,
    backup_path: &Path,
    backups_dir: &Path,
    display_name: &str,
) -> Result<String, String> {
    let src = open_backup_checked(backup_path)?;
    let safety = write_backup(conn, backups_dir, "ZledgerCraft-pre-restore")?;
    {
        let backup = rusqlite::backup::Backup::new(&src, &mut *conn)
            .map_err(|e| format!("Restore failed: {}", e))?;
        backup
            .run_to_completion(100, std::time::Duration::from_millis(0), None)
            .map_err(|e| format!("Restore failed: {}", e))?;
    }
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|e| format!("Restore failed: {}", e))?;
    db::init(conn).map_err(|e| format!("Restore failed: {}", e))?;
    check_database(conn).map_err(|e| format!("Restore check failed: {}", e))?;
    let _ = audit(
        conn,
        0,
        "restore",
        "database",
        None,
        &format!("Restored '{}'", display_name),
    );
    Ok(safety)
}

/// Copy a checked backup into the live connection. Returns the safety backup path.
pub fn restore_backup(
    conn: &mut Connection,
    backup_path: &Path,
    backups_dir: &Path,
) -> Result<String, String> {
    if backup_path.extension().and_then(|e| e.to_str()) == Some("zcb") {
        return Err("This backup is encrypted. Enter its passphrase to restore it.".into());
    }
    let name = backup_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    restore_backup_named(conn, backup_path, backups_dir, &name)
}

/// Decrypt an encrypted backup and restore it. Returns the safety backup path.
pub fn restore_encrypted_backup(
    conn: &mut Connection,
    backup_path: &Path,
    backups_dir: &Path,
    passphrase: &str,
) -> Result<String, String> {
    if !backup_path.is_file() {
        return Err("Backup file not found.".into());
    }
    let data = std::fs::read(backup_path).map_err(|e| format!("Cannot read backup: {}", e))?;
    let plain = decrypt_backup_bytes(&data, passphrase)?;
    let tmp = temp_backup_work_path(backups_dir, "restore");
    std::fs::write(&tmp, plain).map_err(|e| format!("Restore failed: {}", e))?;
    db::secure_file(&tmp);
    let name = backup_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let result = restore_backup_named(conn, &tmp, backups_dir, &name);
    let _ = std::fs::remove_file(&tmp);
    result
}

pub fn verify_database(conn: &Connection) -> Result<DbHealth, String> {
    match check_database(conn) {
        Ok((companies, vouchers)) => Ok(DbHealth {
            ok: true,
            detail: "Database is healthy and all tables are present.".into(),
            companies,
            vouchers,
        }),
        Err(e) => Ok(DbHealth {
            ok: false,
            detail: e,
            companies: 0,
            vouchers: 0,
        }),
    }
}

pub fn company_overview(conn: &Connection, company_id: i64) -> Result<CompanyOverview, String> {
    let company = get_company(conn, company_id)?;
    let ledgers: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledgers WHERE company_id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let stock_items: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stock_items WHERE company_id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let vouchers: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(CompanyOverview {
        ledgers,
        stock_items,
        vouchers,
        fy_start: company.books_from.clone(),
        fy_end: company.fy_end.clone(),
        books_from: company.books_from,
    })
}

// ---------------- Demo company ----------------

fn demo_ledger(
    conn: &mut Connection,
    company_id: i64,
    name: &str,
    key: &str,
    opening: i64,
    state: Option<&str>,
    gstin: Option<&str>,
    gst_type: Option<&str>,
) -> Result<i64, String> {
    let gid: i64 = conn
        .query_row(
            "SELECT id FROM groups WHERE company_id = ?1 AND system_key = ?2",
            params![company_id, key],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let ledger = create_ledger(
        conn,
        &LedgerInput {
            company_id,
            name: name.to_string(),
            group_id: gid,
            opening_balance: opening,
            state: state.map(|s| s.to_string()),
            gstin: gstin.map(|s| s.to_string()),
            gst_type: gst_type.map(|s| s.to_string()),
            address: None,
                    credit_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
            interest_rate: None,
            interest_grace_days: None,
},
    )?;
    Ok(ledger.id)
}

pub fn create_demo_company(conn: &mut Connection) -> Result<Company, String> {
    let today: String = conn
        .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    let y: i32 = today.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let m: u32 = today.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
    let fy_start = if m >= 4 {
        format!("{:04}-04-01", y)
    } else {
        format!("{:04}-04-01", y - 1)
    };
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM companies WHERE name = 'ZledgerCraft Demo' COLLATE NOCASE",
            [],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err("A company named 'ZledgerCraft Demo' already exists.".into());
    }
    let company = create_company(
        conn,
        &CompanyInput {
            name: "ZledgerCraft Demo".to_string(),
            books_from: fy_start.clone(),
            address: Some("Sample company for ZledgerCraft".to_string()),
            currency: None,
            state: Some("Maharashtra".to_string()),
            gstin: Some("27ABCDE1234F1Z5".to_string()),
        },
    )?;
    let cid = company.id;
    // Ledger openings: capital = cash + bank + opening stock value.
    demo_ledger(conn, cid, "Capital", "capital_account", -31_050_000, None, None, None)?;
    let cash = demo_ledger(conn, cid, "Cash", "cash", 10_000_000, None, None, None)?;
    let bank = demo_ledger(conn, cid, "SBI Bank", "bank", 20_000_000, None, None, None)?;
    let ramesh = demo_ledger(conn, cid, "Ramesh Traders", "sundry_debtors", 0, Some("Maharashtra"), Some("27AAAPR1234A1Z5"), None)?;
    let sharma = demo_ledger(conn, cid, "Sharma Suppliers", "sundry_creditors", 0, Some("Gujarat"), Some("24AAACS1234B1Z2"), None)?;
    let sales_l = demo_ledger(conn, cid, "Sales", "sales_accounts", 0, None, None, None)?;
    let purchase_l = demo_ledger(conn, cid, "Purchases", "purchase_accounts", 0, None, None, None)?;
    let rent = demo_ledger(conn, cid, "Rent", "indirect_expenses", 0, None, None, None)?;
    demo_ledger(conn, cid, "CGST", "duties_taxes", 0, None, None, Some("cgst"))?;
    demo_ledger(conn, cid, "SGST", "duties_taxes", 0, None, None, Some("sgst"))?;
    demo_ledger(conn, cid, "IGST", "duties_taxes", 0, None, None, Some("igst"))?;

    let sg = create_stock_group(
        conn,
        &StockGroupInput {
            company_id: cid,
            name: "Electronics".to_string(),
        },
    )?;
    let unit: i64 = conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos' COLLATE NOCASE",
            params![cid],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let mouse = create_stock_item(
        conn,
        &StockItemInput {
            company_id: cid,
            name: "Wireless Mouse".to_string(),
            stock_group_id: sg.id,
            unit_id: unit,
            opening_qty: 10.0,
            opening_rate: 40_000,
            hsn: Some("8471".to_string()),
            gst_rate: Some(18.0), ..Default::default()},
    )?
    .id;
    let keyboard = create_stock_item(
        conn,
        &StockItemInput {
            company_id: cid,
            name: "Keyboard".to_string(),
            stock_group_id: sg.id,
            unit_id: unit,
            opening_qty: 5.0,
            opening_rate: 90_000,
            hsn: Some("8471".to_string()),
            gst_rate: Some(18.0), ..Default::default()},
    )?
    .id;
    let cable = create_stock_item(
        conn,
        &StockItemInput {
            company_id: cid,
            name: "USB Cable".to_string(),
            stock_group_id: sg.id,
            unit_id: unit,
            opening_qty: 20.0,
            opening_rate: 10_000,
            hsn: Some("8544".to_string()),
            gst_rate: Some(18.0), ..Default::default()},
    )?
    .id;

    let purchase = VoucherInput {
        company_id: cid,
        voucher_type: "purchase".into(),
        date: add_days(conn, &fy_start, 5),
        narration: Some("Purchase from Sharma Suppliers".into()),
        party_ledger_id: Some(sharma),
        item_ledger_id: Some(purchase_l),
        ref_voucher_id: None,
        bill_allocations: None,
        entries: None,
        items: Some(vec![
            ItemInput { item_id: mouse, qty: 20.0, rate: 45_000, ref_item_id: None, ..Default::default()},
            ItemInput { item_id: keyboard, qty: 10.0, rate: 95_000, ref_item_id: None, ..Default::default()},
        ]),
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &purchase)?;

    let sale = VoucherInput {
        company_id: cid,
        voucher_type: "sales".into(),
        date: add_days(conn, &fy_start, 10),
        narration: Some("Sale to Ramesh Traders".into()),
        party_ledger_id: Some(ramesh),
        item_ledger_id: Some(sales_l),
        ref_voucher_id: None,
        bill_allocations: None,
        entries: None,
        items: Some(vec![
            ItemInput { item_id: mouse, qty: 15.0, rate: 80_000, ref_item_id: None, ..Default::default()},
            ItemInput { item_id: cable, qty: 5.0, rate: 25_000, ref_item_id: None, ..Default::default()},
        ]),
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &sale)?;

    let receipt = VoucherInput {
        company_id: cid,
        voucher_type: "receipt".into(),
        date: add_days(conn, &fy_start, 15),
        narration: Some("Received from Ramesh Traders".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        entries: Some(vec![
            EntryInput { ledger_id: bank, amount: 800_000, ..Default::default() },
            EntryInput { ledger_id: ramesh, amount: -800_000, ..Default::default() },
        ]),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &receipt)?;

    let pay_rent = VoucherInput {
        company_id: cid,
        voucher_type: "payment".into(),
        date: add_days(conn, &fy_start, 20),
        narration: Some("Shop rent".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        entries: Some(vec![
            EntryInput { ledger_id: rent, amount: 500_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -500_000, ..Default::default() },
        ]),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &pay_rent)?;

    let pay_supplier = VoucherInput {
        company_id: cid,
        voucher_type: "payment".into(),
        date: add_days(conn, &fy_start, 25),
        narration: Some("Paid Sharma Suppliers".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        entries: Some(vec![
            EntryInput { ledger_id: sharma, amount: 1_000_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -1_000_000, ..Default::default() },
        ]),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &pay_supplier)?;

    let contra = VoucherInput {
        company_id: cid,
        voucher_type: "contra".into(),
        date: add_days(conn, &fy_start, 28),
        narration: Some("Cash withdrawn from bank".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        entries: Some(vec![
            EntryInput { ledger_id: cash, amount: 1_000_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -1_000_000, ..Default::default() },
        ]),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    create_voucher(conn, &contra)?;

    get_company(conn, cid)
}

// ---------------- CSV export ----------------

fn valid_file_stem(stem: &str) -> bool {
    !stem.is_empty()
        && stem.len() <= 80
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn csv_field(s: &str) -> String {
    // A cell that starts with a formula character must not run as a formula in a spreadsheet.
    // Plain numbers (for example -250.25) stay numbers.
    let formula_start = matches!(
        s.chars().next(),
        Some('=') | Some('+') | Some('-') | Some('@') | Some('\t') | Some('\r')
    );
    let is_plain_number = !s.is_empty()
        && s.trim() == s
        && s.chars().next().map(|c| c.is_ascii_digit() || c == '-' || c == '+' || c == '.').unwrap_or(false)
        && s.parse::<f64>().is_ok();
    let guarded = if formula_start && !is_plain_number {
        format!("'{}", s)
    } else {
        s.to_string()
    };
    if guarded.contains(',') || guarded.contains('"') || guarded.contains('\r') || guarded.contains('\n') {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

pub fn export_csv(
    conn: &Connection,
    exports_dir: &Path,
    file_stem: &str,
    header: &[String],
    rows: &[Vec<String>],
) -> Result<String, String> {
    if !valid_file_stem(file_stem) {
        return Err("Invalid file name.".into());
    }
    if header.is_empty() {
        return Err("CSV header is empty.".into());
    }
    for row in rows {
        if row.len() != header.len() {
            return Err("CSV row has the wrong number of columns.".into());
        }
    }
    let ts: String = conn
        .query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    std::fs::create_dir_all(exports_dir).map_err(|e| format!("Cannot create export folder: {}", e))?;
    let path = exports_dir.join(format!("{}-{}.csv", file_stem, ts));
    let mut text = String::new();
    text.push_str(
        &header
            .iter()
            .map(|h| csv_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    text.push_str("\r\n");
    for row in rows {
        text.push_str(
            &row.iter()
                .map(|f| csv_field(f))
                .collect::<Vec<_>>()
                .join(","),
        );
        text.push_str("\r\n");
    }
    std::fs::write(&path, text).map_err(|e| format!("Cannot write CSV file: {}", e))?;
    let _ = audit(conn, 0, "export", "file", None, &format!("Exported {}.csv", file_stem));
    Ok(path.to_string_lossy().to_string())
}

// ---------------- CSV import ----------------

pub const LEDGER_IMPORT_HEADER: &[&str] = &[
    "Name",
    "Group",
    "Opening Balance",
    "GSTIN",
    "State",
    "GST Tax Type",
    "Address",
    "Credit Days",
    "Bank Name",
    "Bank Account",
    "Bank IFSC",
    "Bank Branch",
    "Interest Rate %",
    "Grace Days",
];

/// The 1.3.0 ledger CSV header, still accepted for old import files.
pub const LEDGER_IMPORT_LEGACY_HEADER: &[&str] = &[
    "Name",
    "Group",
    "Opening Balance",
    "GSTIN",
    "State",
    "GST Tax Type",
    "Address",
    "Credit Days",
    "Bank Name",
    "Bank Account",
    "Bank IFSC",
    "Bank Branch",
];

pub const STOCK_ITEM_IMPORT_HEADER: &[&str] = &[
    "Name",
    "Stock Group",
    "Unit",
    "Opening Qty",
    "Opening Rate",
    "HSN",
    "GST Rate",
];

fn import_columns(kind: &str) -> Result<&'static [&'static str], String> {
    match kind {
        "ledgers" => Ok(LEDGER_IMPORT_HEADER),
        "stock_items" => Ok(STOCK_ITEM_IMPORT_HEADER),
        _ => Err("Import kind must be 'ledgers' or 'stock_items'.".into()),
    }
}

pub fn list_import_files(imports_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(imports_dir)
        .map_err(|e| format!("Cannot create import folder: {}", e))?;
    let mut out = Vec::new();
    let entries = std::fs::read_dir(imports_dir)
        .map_err(|e| format!("Cannot read import folder: {}", e))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.path().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let stem = lower
            .strip_suffix(".csv")
            .or_else(|| lower.strip_suffix(".xlsx"))
            .or_else(|| lower.strip_suffix(".ofx"))
            .or_else(|| lower.strip_suffix(".qfx"))
            .or_else(|| lower.strip_suffix(".qif"));
        if let Some(stem) = stem {
            if valid_file_stem(stem) {
                out.push(name);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn import_file_path(imports_dir: &Path, file_name: &str) -> Result<std::path::PathBuf, String> {
    let name = file_name.trim();
    let lower = name.to_ascii_lowercase();
    let stem = match lower
        .strip_suffix(".csv")
        .or_else(|| lower.strip_suffix(".xlsx"))
        .or_else(|| lower.strip_suffix(".ofx"))
        .or_else(|| lower.strip_suffix(".qfx"))
        .or_else(|| lower.strip_suffix(".qif"))
    {
        Some(s) => s,
        None => return Err("Invalid file name.".into()),
    };
    if !valid_file_stem(stem) {
        return Err("Invalid file name.".into());
    }
    let path = imports_dir.join(name);
    if !path.is_file() {
        return Err("Import file not found.".into());
    }
    Ok(path)
}

fn push_csv_row(rows: &mut Vec<Vec<String>>, row: &mut Vec<String>) {
    let r = std::mem::take(row);
    if r.len() == 1 && r[0].trim().is_empty() {
        return;
    }
    rows.push(r);
}

fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    push_csv_row(&mut rows, &mut row);
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    push_csv_row(&mut rows, &mut row);
                }
                _ => field.push(c),
            }
        }
    }
    if in_quotes {
        return Err("CSV has an unclosed quote.".into());
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        push_csv_row(&mut rows, &mut row);
    }
    Ok(rows)
}

fn read_import_table(
    imports_dir: &Path,
    kind: &str,
    file_name: &str,
) -> Result<(Vec<String>, Vec<(i64, Vec<String>)>), String> {
    let legacy = if kind == "ledgers" {
        Some(LEDGER_IMPORT_LEGACY_HEADER)
    } else {
        None
    };
    read_csv_table(imports_dir, import_columns(kind)?, legacy, file_name)
}

fn header_matches(header: &[String], expected: &[&str]) -> bool {
    header.len() == expected.len()
        && header
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn read_csv_table(
    imports_dir: &Path,
    expected: &[&str],
    legacy: Option<&[&str]>,
    file_name: &str,
) -> Result<(Vec<String>, Vec<(i64, Vec<String>)>), String> {
    let path = import_file_path(imports_dir, file_name)?;
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err("Import file is too large (max 2 MB).".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read import file: {}", e))?;
    let is_xlsx = file_name.trim().to_ascii_lowercase().ends_with(".xlsx");
    let mut table = if is_xlsx {
        crate::xlsx::read_first_sheet(&bytes)?
    } else {
        let text = String::from_utf8(bytes)
            .map_err(|_| "Import file must be plain UTF-8 text.".to_string())?;
        parse_csv(&text)?
    };
    // Excel sheets leave out empty trailing cells. Pad them to the widest row
    // so the column count checks work like a CSV file.
    if is_xlsx {
        let max_cols = table.iter().map(|r| r.len()).max().unwrap_or(0);
        for r in table.iter_mut() {
            r.resize(max_cols, String::new());
        }
    }
    let header_raw = table
        .first()
        .ok_or_else(|| "The import file has no data rows.".to_string())?;
    let header: Vec<String> = header_raw.iter().map(|h| h.trim().to_string()).collect();
    let mut legacy_len: Option<usize> = None;
    if !header_matches(&header, expected) {
        match legacy {
            Some(old) if header_matches(&header, old) => legacy_len = Some(old.len()),
            _ => {
                return Err(format!(
                    "Header row does not match. Expected columns: {}.",
                    expected.join(", ")
                ));
            }
        }
    }
    let mut data = Vec::new();
    for (i, r) in table.iter().enumerate().skip(1) {
        let mut row = r.clone();
        if let Some(old_len) = legacy_len {
            if row.len() == old_len {
                row.resize(expected.len(), String::new());
            }
        }
        data.push(((i + 1) as i64, row));
    }
    if data.is_empty() {
        return Err("The import file has no data rows.".into());
    }
    Ok((header, data))
}

fn parse_rupees_field(s: &str, err: &str) -> Result<i64, String> {
    let t = s.replace(',', "");
    let t = t.trim();
    if t.is_empty() {
        return Ok(0);
    }
    let neg = t.starts_with('-');
    let body = if neg { &t[1..] } else { t };
    if body.is_empty() {
        return Err(err.to_string());
    }
    let mut parts = body.split('.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next().unwrap_or("");
    if parts.next().is_some()
        || whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > 2
    {
        return Err(err.to_string());
    }
    let whole_v: i64 = whole.parse().map_err(|_| err.to_string())?;
    let frac_v: i64 = if frac.is_empty() {
        0
    } else if frac.len() == 1 {
        frac.parse::<i64>().map_err(|_| err.to_string())? * 10
    } else {
        frac.parse::<i64>().map_err(|_| err.to_string())?
    };
    let total = whole_v
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac_v))
        .ok_or_else(|| err.to_string())?;
    if total > 1_000_000_000_000 {
        return Err("Amount is too large.".into());
    }
    Ok(if neg { -total } else { total })
}

/// Percent text (0 to 100, up to 2 decimals) to basis points. Empty -> 0.
fn parse_percent_bp_field(s: &str, err: &str) -> Result<i64, String> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(0);
    }
    let mut parts = t.split('.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next().unwrap_or("");
    if parts.next().is_some()
        || whole.is_empty()
        || whole.len() > 3
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > 2
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(err.to_string());
    }
    let whole_v: i64 = whole.parse().map_err(|_| err.to_string())?;
    let frac_v: i64 = if frac.is_empty() {
        0
    } else if frac.len() == 1 {
        frac.parse::<i64>().map_err(|_| err.to_string())? * 10
    } else {
        frac.parse::<i64>().map_err(|_| err.to_string())?
    };
    Ok(whole_v * 100 + frac_v)
}

enum ImportRowPlan {
    /// `id` is Some when an existing master is updated, None for a new master.
    Ledger {
        id: Option<i64>,
        values: LedgerValues,
    },
    Item {
        id: Option<i64>,
        values: StockItemValues,
    },
}

fn resolve_ledger_row(
    conn: &Connection,
    company_id: i64,
    values: &[String],
    update_existing: bool,
) -> Result<ImportRowPlan, Vec<String>> {
    let n = LEDGER_IMPORT_HEADER.len();
    if values.len() != n {
        return Err(vec![format!(
            "Expected {} columns, found {}.",
            n,
            values.len()
        )]);
    }
    let mut errors: Vec<String> = Vec::new();
    let col = |i: usize| values.get(i).map(|s| s.trim()).unwrap_or("");
    let mut group_id = 0i64;
    if col(1).is_empty() {
        errors.push("Select a ledger group.".into());
    } else {
        let gid: Option<i64> = conn
            .query_row(
                "SELECT id FROM groups WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
                params![company_id, col(1)],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)
            .unwrap_or(None);
        match gid {
            Some(id) => group_id = id,
            None => errors.push(format!("Group '{}' not found.", col(1))),
        }
    }
    let opening = match parse_rupees_field(
        col(2),
        "Enter a valid opening balance (for example 1000.50 or -500).",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            0
        }
    };
    let credit_days = if col(7).is_empty() {
        0
    } else {
        match col(7).parse::<i64>() {
            Ok(v) => v,
            Err(_) => {
                errors.push("Credit days must be a whole number from 0 to 365.".into());
                0
            }
        }
    };
    let interest_rate = match parse_percent_bp_field(
        col(12),
        "Enter a valid interest rate (0 to 100, up to 2 decimals).",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            0
        }
    };
    let interest_grace_days = if col(13).is_empty() {
        0
    } else {
        match col(13).parse::<i64>() {
            Ok(v) => v,
            Err(_) => {
                errors.push("Grace days must be a whole number from 0 to 365.".into());
                0
            }
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }
    let existing_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM ledgers WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![company_id, col(0)],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)
        .unwrap_or(None);
    let target = if update_existing { existing_id } else { None };
    // Updating keeps the stored name; the CSV name is used only to match.
    let name = match target {
        Some(id) => get_ledger(conn, id).map(|l| l.name).unwrap_or_else(|_| col(0).to_string()),
        None => col(0).to_string(),
    };
    let input = LedgerInput {
        company_id,
        name,
        group_id,
        opening_balance: opening,
        gstin: Some(col(3).to_string()),
        state: Some(col(4).to_string()),
        gst_type: if col(5).is_empty() {
            None
        } else {
            Some(col(5).to_string())
        },
        address: Some(col(6).to_string()),
        credit_days: Some(credit_days),
        bank_name: Some(col(8).to_string()),
        bank_account: Some(col(9).to_string()),
        bank_ifsc: Some(col(10).to_string()),
        bank_branch: Some(col(11).to_string()),
        interest_rate: Some(interest_rate),
        interest_grace_days: Some(interest_grace_days),
    };
    prepare_ledger(conn, &input, target)
        .map(|values| ImportRowPlan::Ledger { id: target, values })
        .map_err(|e| vec![e])
}

fn resolve_stock_item_row(
    conn: &Connection,
    company_id: i64,
    values: &[String],
    update_existing: bool,
) -> Result<ImportRowPlan, Vec<String>> {
    let n = STOCK_ITEM_IMPORT_HEADER.len();
    if values.len() != n {
        return Err(vec![format!(
            "Expected {} columns, found {}.",
            n,
            values.len()
        )]);
    }
    let mut errors: Vec<String> = Vec::new();
    let col = |i: usize| values.get(i).map(|s| s.trim()).unwrap_or("");
    let stock_group_id: i64 = if col(1).is_empty() {
        errors.push("Select a stock group of the same company.".into());
        0
    } else {
        match conn
            .query_row(
                "SELECT id FROM stock_groups WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
                params![company_id, col(1)],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_err)
            .unwrap_or(None)
        {
            Some(id) => id,
            None => {
                errors.push(format!("Stock group '{}' not found.", col(1)));
                0
            }
        }
    };
    let unit_id: i64 = if col(2).is_empty() {
        errors.push("Select a unit of the same company.".into());
        0
    } else {
        match conn
            .query_row(
                "SELECT id FROM units WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
                params![company_id, col(2)],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_err)
            .unwrap_or(None)
        {
            Some(id) => id,
            None => {
                errors.push(format!("Unit '{}' not found.", col(2)));
                0
            }
        }
    };
    let opening_qty: f64 = if col(3).is_empty() {
        0.0
    } else {
        match col(3).parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => v,
            _ => {
                errors.push("Enter a valid opening quantity.".into());
                0.0
            }
        }
    };
    let opening_rate = match parse_rupees_field(
        col(4),
        "Enter a valid opening rate (for example 100.50).",
    ) {
        Ok(v) if v >= 0 => v,
        Ok(_) => {
            errors.push("Enter a valid opening rate (for example 100.50).".into());
            0
        }
        Err(e) => {
            errors.push(e);
            0
        }
    };
    let gst_rate: f64 = if col(6).is_empty() {
        0.0
    } else {
        match col(6).parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => {
                errors.push("Enter a valid GST rate (for example 18 or 5).".into());
                0.0
            }
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }
    let existing_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM stock_items WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![company_id, col(0)],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)
        .unwrap_or(None);
    let target = if update_existing { existing_id } else { None };
    // Batches, reorder level and stored name are kept on update.
    let (track_batches, reorder_level, stored_name, stored_unit, existing_qty, existing_rate) = match target {
        Some(id) => match get_stock_item(conn, id) {
            Ok(it) => (
                Some(it.track_batches),
                Some(it.reorder_level),
                it.name,
                Some(it.unit_id),
                it.opening_qty,
                it.opening_rate,
            ),
            Err(e) => return Err(vec![e]),
        },
        None => (None, None, col(0).to_string(), None, 0.0, 0),
    };
    if let Some(id) = target {
        if stored_unit != Some(unit_id)
            && stock_item_in_use(conn, id, existing_qty).map_err(|e| vec![e])?
        {
            return Err(vec![format!(
                "Cannot change unit for '{}': the item already has opening stock or vouchers.",
                stored_name
            )]);
        }
        if stock_item_has_vouchers(conn, id).map_err(|e| vec![e])? {
            if (opening_qty - existing_qty).abs() > 1e-9 {
                return Err(vec![format!(
                    "Cannot change opening quantity for '{}': the item is used in vouchers.",
                    stored_name
                )]);
            }
            if opening_rate != existing_rate {
                return Err(vec![format!(
                    "Cannot change opening rate for '{}': the item is used in vouchers.",
                    stored_name
                )]);
            }
        }
    }
    let input = StockItemInput {
        company_id,
        name: stored_name,
        stock_group_id,
        unit_id,
        opening_qty,
        opening_rate,
        hsn: Some(col(5).to_string()),
        gst_rate: Some(gst_rate),
        track_batches,
        reorder_level,
        ..Default::default()
    };
    prepare_stock_item(conn, &input, target)
        .map(|values| ImportRowPlan::Item { id: target, values })
        .map_err(|e| vec![e])
}

fn validate_import_rows(
    conn: &Connection,
    company_id: i64,
    kind: &str,
    data: &[(i64, Vec<String>)],
    update_existing: bool,
) -> Result<(Vec<ImportRow>, Vec<Option<ImportRowPlan>>), String> {
    let header = import_columns(kind)?;
    let singular = if kind == "ledgers" { "ledger" } else { "stock item" };
    let mut out_rows: Vec<ImportRow> = Vec::new();
    let mut plans: Vec<Option<ImportRowPlan>> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (row_number, values) in data {
        let mut display = values.clone();
        if display.len() < header.len() {
            display.resize(header.len(), String::new());
        }
        let name_key = values
            .get(0)
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default();
        let mut errors: Vec<String> = Vec::new();
        let mut plan: Option<ImportRowPlan> = None;
        let mut action = "error";
        if !name_key.is_empty() && !seen.insert(name_key) {
            errors.push(format!(
                "Duplicate {} name '{}' in this file.",
                singular,
                values[0].trim()
            ));
        } else {
            let resolved = if kind == "ledgers" {
                resolve_ledger_row(conn, company_id, values, update_existing)
            } else {
                resolve_stock_item_row(conn, company_id, values, update_existing)
            };
            match resolved {
                Ok(p) => {
                    action = match &p {
                        ImportRowPlan::Ledger { id: Some(_), .. }
                        | ImportRowPlan::Item { id: Some(_), .. } => "update",
                        _ => "create",
                    };
                    plan = Some(p);
                }
                Err(errs) => errors.extend(errs),
            }
        }
        out_rows.push(ImportRow {
            row_number: *row_number,
            values: display,
            action: action.to_string(),
            errors,
        });
        plans.push(plan);
    }
    Ok((out_rows, plans))
}

fn check_import_company(conn: &Connection, company_id: i64) -> Result<(), String> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM companies WHERE id = ?1",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists == 0 {
        return Err("Company not found.".into());
    }
    Ok(())
}

pub fn preview_import(
    conn: &Connection,
    imports_dir: &Path,
    company_id: i64,
    kind: &str,
    file_name: &str,
    update_existing: bool,
) -> Result<ImportPreview, String> {
    import_columns(kind)?;
    check_import_company(conn, company_id)?;
    let (header, data) = read_import_table(imports_dir, kind, file_name)?;
    let (rows, _plans) = validate_import_rows(conn, company_id, kind, &data, update_existing)?;
    let error_count = rows.iter().filter(|r| !r.errors.is_empty()).count() as i64;
    let valid_count = rows.len() as i64 - error_count;
    let create_count = rows.iter().filter(|r| r.action == "create").count() as i64;
    let update_count = rows.iter().filter(|r| r.action == "update").count() as i64;
    Ok(ImportPreview {
        kind: kind.to_string(),
        file_name: file_name.trim().to_string(),
        header,
        rows,
        valid_count,
        error_count,
        create_count,
        update_count,
    })
}

pub fn import_masters(
    conn: &mut Connection,
    imports_dir: &Path,
    company_id: i64,
    kind: &str,
    file_name: &str,
    update_existing: bool,
) -> Result<ImportResult, String> {
    import_columns(kind)?;
    check_import_company(conn, company_id)?;
    let (_header, data) = read_import_table(imports_dir, kind, file_name)?;
    let tx = conn.transaction().map_err(db_err)?;
    let (rows, plans) = validate_import_rows(&tx, company_id, kind, &data, update_existing)?;
    let error_count = rows.iter().filter(|r| !r.errors.is_empty()).count();
    if error_count > 0 {
        return Err(format!(
            "Import has {} row error(s). Nothing was imported.",
            error_count
        ));
    }
    let mut imported = 0i64;
    let mut created = 0i64;
    let mut updated = 0i64;
    for plan in plans {
        match plan {
            Some(ImportRowPlan::Ledger { id: Some(id), values: v }) => {
                tx.execute(
                    "UPDATE ledgers SET name = ?1, group_id = ?2, opening_balance = ?3, gstin = ?4, state = ?5, gst_type = ?6, address = ?7, credit_days = ?8, bank_name = ?9, bank_account = ?10, bank_ifsc = ?11, bank_branch = ?12, interest_rate = ?13, interest_grace_days = ?14 WHERE id = ?15",
                    params![v.name, v.group_id, v.opening_balance, v.gstin, v.state, v.gst_type, v.address, v.credit_days, v.bank_name, v.bank_account, v.bank_ifsc, v.bank_branch, v.interest_rate, v.interest_grace_days, id],
                )
                .map_err(db_err)?;
                audit(&tx, company_id, "update", "ledger", Some(id), &format!("Ledger '{}'", v.name))?;
                imported += 1;
                updated += 1;
            }
            Some(ImportRowPlan::Ledger { id: None, values: v }) => {
                insert_ledger(&tx, &v)?;
                imported += 1;
                created += 1;
            }
            Some(ImportRowPlan::Item { id: Some(id), values: v }) => {
                tx.execute(
                    "UPDATE stock_items SET name = ?1, stock_group_id = ?2, unit_id = ?3, opening_qty = ?4, opening_rate = ?5, hsn = ?6, gst_rate = ?7, track_batches = ?8, reorder_level = ?9 WHERE id = ?10",
                    params![v.name, v.stock_group_id, v.unit_id, v.opening_qty, v.opening_rate, v.hsn, v.gst_rate, if v.track_batches { 1 } else { 0 }, v.reorder_level, id],
                )
                .map_err(db_err)?;
                audit(&tx, company_id, "update", "stock_item", Some(id), &format!("Stock item '{}'", v.name))?;
                imported += 1;
                updated += 1;
            }
            Some(ImportRowPlan::Item { id: None, values: v }) => {
                insert_stock_item(&tx, &v)?;
                imported += 1;
                created += 1;
            }
            None => return Err("Import row could not be prepared.".into()),
        }
    }
    let detail = if updated == 0 {
        format!("{} rows from {}", imported, file_name.trim())
    } else {
        format!(
            "{} rows from {} ({} new, {} updated)",
            imported,
            file_name.trim(),
            created,
            updated
        )
    };
    audit(&tx, company_id, "import", kind, None, &detail)?;
    tx.commit().map_err(db_err)?;
    Ok(ImportResult {
        kind: kind.to_string(),
        file_name: file_name.trim().to_string(),
        imported,
        created,
        updated,
    })
}


// ---------------- Bank statement CSV import ----------------

pub const BANK_STATEMENT_HEADER: &[&str] = &[
    "Date",
    "Description",
    "Reference",
    "Withdrawal",
    "Deposit",
];

/// Days since 1970-01-01 for a valid YYYY-MM-DD date.
fn date_day_num(s: &str) -> i64 {
    let y: i64 = s[0..4].parse().unwrap_or(0);
    let m: i64 = s[5..7].parse().unwrap_or(0);
    let d: i64 = s[8..10].parse().unwrap_or(0);
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn parse_statement_date(s: &str) -> Result<String, String> {
    let t = s.trim();
    if valid_date(t) {
        return Ok(t.to_string());
    }
    let sep = if t.contains('/') {
        '/'
    } else if t.contains('-') {
        '-'
    } else {
        return Err("Enter a valid date (YYYY-MM-DD or DD/MM/YYYY).".into());
    };
    let parts: Vec<&str> = t.split(sep).collect();
    if parts.len() == 3 && parts[2].len() == 4 && parts[0].len() <= 2 && parts[1].len() <= 2 {
        let d: u32 = parts[0]
            .parse()
            .map_err(|_| "Enter a valid date (YYYY-MM-DD or DD/MM/YYYY).".to_string())?;
        let m: u32 = parts[1]
            .parse()
            .map_err(|_| "Enter a valid date (YYYY-MM-DD or DD/MM/YYYY).".to_string())?;
        let y: i64 = parts[2]
            .parse()
            .map_err(|_| "Enter a valid date (YYYY-MM-DD or DD/MM/YYYY).".to_string())?;
        let iso = format!("{:04}-{:02}-{:02}", y, m, d);
        if valid_date(&iso) {
            return Ok(iso);
        }
    }
    Err("Enter a valid date (YYYY-MM-DD or DD/MM/YYYY).".into())
}

/// Split a signed amount like "-1,234.50" into paise. None when it is not a number.
fn parse_signed_amount(s: &str) -> Option<i64> {
    let t = s.trim().replace(',', "");
    if t.is_empty() {
        return None;
    }
    let neg = t.starts_with('-');
    let digits = t.trim_start_matches(['-', '+']);
    let mut parts = digits.split('.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next().unwrap_or("");
    if parts.next().is_some()
        || whole.is_empty()
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !frac.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let w: i64 = whole.parse().ok()?;
    let two: String = format!("{:0<2}", &frac[..frac.len().min(2)]);
    let p: i64 = two.parse().ok()?;
    let total = w.checked_mul(100)?.checked_add(p)?;
    Some(if neg { -total } else { total })
}

/// One statement row in the same shape as a CSV row: date, description,
/// reference, withdrawal, deposit.
fn statement_row(
    date: String,
    description: String,
    reference: String,
    amount: &str,
) -> Vec<String> {
    match parse_signed_amount(amount) {
        Some(p) if p < 0 => vec![
            date,
            description,
            reference,
            format!("{}.{:02}", (-p) / 100, (-p) % 100),
            String::new(),
        ],
        Some(p) if p > 0 => vec![
            date,
            description,
            reference,
            String::new(),
            format!("{}.{:02}", p / 100, p % 100),
        ],
        Some(_) => vec![date, description, reference, String::new(), String::new()],
        None => vec![
            date,
            description,
            reference,
            amount.trim().to_string(),
            String::new(),
        ],
    }
}

fn ofx_tag_text(block: &str, tag: &str) -> Option<String> {
    let lower = block.to_ascii_lowercase();
    let open = format!("<{}>", tag);
    let start = lower.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    let v = rest[..end].trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

fn ofx_statement_date(s: &str) -> String {
    let digits: String = s.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        let iso = format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8]);
        if valid_date(&iso) {
            return iso;
        }
    }
    s.trim().to_string()
}

/// Parse the `<STMTTRN>` blocks of an OFX 1.x (SGML) or 2.x (XML) bank download.
fn parse_ofx_statement(text: &str) -> Vec<Vec<String>> {
    let lower = text.to_ascii_lowercase();
    let mut rows = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<stmttrn>") {
        let start = pos + rel + "<stmttrn>".len();
        let end = match lower[start..].find("</stmttrn>") {
            Some(e) => start + e,
            None => break,
        };
        let block = &text[start..end];
        pos = end + "</stmttrn>".len();
        let date = ofx_tag_text(block, "dtposted")
            .map(|s| ofx_statement_date(&s))
            .unwrap_or_default();
        let amount = ofx_tag_text(block, "trnamt").unwrap_or_default();
        let reference = ofx_tag_text(block, "fitid")
            .or_else(|| ofx_tag_text(block, "checknum"))
            .unwrap_or_default();
        let name = ofx_tag_text(block, "name").unwrap_or_default();
        let memo = ofx_tag_text(block, "memo").unwrap_or_default();
        let description = if name.is_empty() {
            memo
        } else if memo.is_empty() || memo.eq_ignore_ascii_case(&name) {
            name
        } else {
            format!("{} - {}", name, memo)
        };
        rows.push(statement_row(date, description, reference, &amount));
    }
    rows
}

/// QIF dates are MM/DD/YYYY (or MM/DD'YY). Other forms stay as they are and
/// show a date error in the preview.
fn qif_statement_date(s: &str) -> String {
    let t = s.trim();
    if valid_date(t) {
        return t.to_string();
    }
    let cleaned = t.replace('\'', "/").replace('-', "/");
    let parts: Vec<&str> = cleaned
        .split('/')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() == 3 {
        let m: u32 = match parts[0].parse() {
            Ok(v) => v,
            Err(_) => return t.to_string(),
        };
        let d: u32 = match parts[1].parse() {
            Ok(v) => v,
            Err(_) => return t.to_string(),
        };
        let ys = parts[2];
        let y: i64 = if ys.len() == 2 {
            let yy: i64 = match ys.parse() {
                Ok(v) => v,
                Err(_) => return t.to_string(),
            };
            if yy < 70 {
                2000 + yy
            } else {
                1900 + yy
            }
        } else {
            match ys.parse() {
                Ok(v) => v,
                Err(_) => return t.to_string(),
            }
        };
        let iso = format!("{:04}-{:02}-{:02}", y, m, d);
        if valid_date(&iso) {
            return iso;
        }
    }
    t.to_string()
}

fn qif_row(rec: &[(char, String)]) -> Option<Vec<String>> {
    if rec.is_empty() {
        return None;
    }
    let mut date = String::new();
    let mut amount = String::new();
    let mut payee = String::new();
    let mut memo = String::new();
    let mut reference = String::new();
    for (code, val) in rec {
        match code {
            'D' => date = qif_statement_date(val),
            'T' => amount = val.trim().to_string(),
            'U' if amount.is_empty() => amount = val.trim().to_string(),
            'P' => payee = val.trim().to_string(),
            'M' => memo = val.trim().to_string(),
            'N' => reference = val.trim().to_string(),
            _ => {}
        }
    }
    if date.is_empty() && amount.is_empty() && payee.is_empty() && memo.is_empty() {
        return None;
    }
    let description = if payee.is_empty() {
        memo
    } else if memo.is_empty() || memo.eq_ignore_ascii_case(&payee) {
        payee
    } else {
        format!("{} - {}", payee, memo)
    };
    Some(statement_row(date, description, reference, &amount))
}

/// Parse the transactions of a QIF bank, cash, card or other-account export.
/// Category, class, memorized and account list sections are skipped.
fn parse_qif_statement(text: &str) -> Vec<Vec<String>> {
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut in_txns = false;
    let mut rec: Vec<(char, String)> = Vec::new();
    for raw in clean.lines() {
        let line = raw.trim_end_matches('\r');
        if let Some(head) = line.strip_prefix('!') {
            if let Some(row) = qif_row(&rec) {
                rows.push(row);
            }
            rec.clear();
            let lower = head.trim().to_ascii_lowercase();
            in_txns = matches!(
                lower.strip_prefix("type:"),
                Some("bank") | Some("cash") | Some("ccard") | Some("oth a") | Some("oth l")
            );
            continue;
        }
        if !in_txns {
            continue;
        }
        if line.trim() == "^" {
            if let Some(row) = qif_row(&rec) {
                rows.push(row);
            }
            rec.clear();
            continue;
        }
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        let mut chars = line.chars();
        if let Some(code) = chars.next() {
            rec.push((code.to_ascii_uppercase(), chars.as_str().to_string()));
        }
    }
    if let Some(row) = qif_row(&rec) {
        rows.push(row);
    }
    rows
}

/// Read a bank statement file: CSV or Excel with the 5 columns, OFX/QFX, or QIF.
fn read_bank_statement_table(
    imports_dir: &Path,
    file_name: &str,
) -> Result<(Vec<String>, Vec<(i64, Vec<String>)>), String> {
    let path = import_file_path(imports_dir, file_name)?;
    let lower = file_name.trim().to_ascii_lowercase();
    let is_ofx = lower.ends_with(".ofx") || lower.ends_with(".qfx");
    let is_qif = lower.ends_with(".qif");
    if !is_ofx && !is_qif {
        return read_csv_table(imports_dir, BANK_STATEMENT_HEADER, None, file_name);
    }
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err("Import file is too large (max 2 MB).".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read import file: {}", e))?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let rows = if is_ofx {
        parse_ofx_statement(&text)
    } else {
        parse_qif_statement(&text)
    };
    if rows.is_empty() {
        return Err(format!(
            "No transactions found in the {} file.",
            if is_ofx { "OFX" } else { "QIF" }
        ));
    }
    let data: Vec<(i64, Vec<String>)> = rows
        .into_iter()
        .enumerate()
        .map(|(i, r)| ((i + 2) as i64, r))
        .collect();
    Ok((
        BANK_STATEMENT_HEADER.iter().map(|s| s.to_string()).collect(),
        data,
    ))
}

pub fn preview_bank_statement(
    conn: &Connection,
    imports_dir: &Path,
    company_id: i64,
    ledger_id: i64,
    file_name: &str,
) -> Result<BankStatementPreview, String> {
    let led = get_ledger(conn, ledger_id)
        .map_err(|_| "Ledger not found in this company.".to_string())?;
    if led.company_id != company_id {
        return Err("Ledger not found in this company.".into());
    }
    if !led.is_bank {
        return Err("Select a bank ledger.".into());
    }
    let (_header, data) = read_bank_statement_table(imports_dir, file_name)?;
    let file_key = file_name.trim().to_string();

    // Statement rows already applied from this same file are not matched again.
    let mut applied_stmt = conn
        .prepare(
            "SELECT row_number FROM bank_statement_applied
             WHERE company_id = ?1 AND ledger_id = ?2 AND file_name = ?3",
        )
        .map_err(db_err)?;
    let applied: HashSet<i64> = applied_stmt
        .query_map(params![company_id, ledger_id, file_key], |r| r.get::<_, i64>(0))
        .map_err(db_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)?
        .into_iter()
        .collect();

    // Uncleared entries of this bank ledger that can still be matched.
    let mut stmt = conn
        .prepare(
            "SELECT e.id, v.voucher_type, v.voucher_no, v.date, e.amount
             FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE v.company_id = ?1 AND e.ledger_id = ?2 AND e.reconciled = 0
             ORDER BY v.date ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let entries: Vec<(i64, String, i64, String, i64)> = stmt
        .query_map(params![company_id, ledger_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(db_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)?;

    let mut used: HashSet<i64> = HashSet::new();
    let mut rows: Vec<BankStatementRow> = Vec::new();
    let mut error_count = 0i64;
    let mut matched_rows = 0i64;
    let mut unmatched_rows = 0i64;
    let mut withdrawals = 0i64;
    let mut deposits = 0i64;

    for (row_number, raw) in &data {
        let mut errors: Vec<String> = Vec::new();
        let mut date = String::new();
        let mut description = String::new();
        let mut reference = String::new();
        let mut withdrawal = 0i64;
        let mut deposit = 0i64;
        if raw.len() != BANK_STATEMENT_HEADER.len() {
            errors.push(format!(
                "Expected {} columns, found {}.",
                BANK_STATEMENT_HEADER.len(),
                raw.len()
            ));
        } else {
            match parse_statement_date(&raw[0]) {
                Ok(d) => date = d,
                Err(e) => errors.push(e),
            }
            description = raw[1].trim().chars().take(200).collect();
            reference = raw[2].trim().chars().take(80).collect();
            match parse_rupees_field(&raw[3], "Enter a valid withdrawal amount.") {
                Ok(v) => withdrawal = v,
                Err(e) => errors.push(e),
            }
            match parse_rupees_field(&raw[4], "Enter a valid deposit amount.") {
                Ok(v) => deposit = v,
                Err(e) => errors.push(e),
            }
            if withdrawal < 0 || deposit < 0 {
                errors.push("Amount cannot be negative.".into());
            } else if withdrawal == 0 && deposit == 0 {
                errors.push("Enter Withdrawal or Deposit.".into());
            } else if withdrawal > 0 && deposit > 0 {
                errors.push("Enter only one of Withdrawal or Deposit.".into());
            }
        }

        let mut matched_entry_id = None;
        let mut matched_voucher = String::new();
        let mut matched_amount = 0i64;
        let already_applied = errors.is_empty() && applied.contains(row_number);
        if errors.is_empty() {
            withdrawals += withdrawal;
            deposits += deposit;
        }
        if errors.is_empty() && !already_applied {
            // Deposits are debits to the bank ledger; withdrawals are credits.
            let target = if deposit > 0 { deposit } else { -withdrawal };
            let row_day = date_day_num(&date);
            let mut best: Option<(i64, i64, usize)> = None;
            for (idx, (entry_id, _vtype, _vno, edate, amount)) in entries.iter().enumerate() {
                if used.contains(entry_id) || *amount != target {
                    continue;
                }
                let diff = (date_day_num(edate) - row_day).abs();
                if diff > 7 {
                    continue;
                }
                match best {
                    Some((best_diff, best_id, _)) if (best_diff, best_id) <= (diff, *entry_id) => {}
                    _ => best = Some((diff, *entry_id, idx)),
                }
            }
            if let Some((_diff, entry_id, idx)) = best {
                used.insert(entry_id);
                let (_id, vtype, vno, edate, amount) = &entries[idx];
                matched_entry_id = Some(entry_id);
                matched_voucher = format!(
                    "{} #{} on {}",
                    voucher_type_title(vtype),
                    vno,
                    edate
                );
                matched_amount = *amount;
                matched_rows += 1;
            } else {
                unmatched_rows += 1;
            }
        }
        if !errors.is_empty() {
            error_count += 1;
        }
        rows.push(BankStatementRow {
            row_number: *row_number,
            date,
            description,
            reference,
            withdrawal,
            deposit,
            error: errors.join(" "),
            already_applied,
            matched_entry_id,
            matched_voucher,
            matched_amount,
        });
    }

    let candidates: Vec<BankStatementCandidate> = entries
        .iter()
        .map(|(id, vtype, vno, date, amount)| BankStatementCandidate {
            entry_id: *id,
            voucher_type: vtype.clone(),
            voucher_no: *vno,
            date: date.clone(),
            amount: *amount,
        })
        .collect();

    Ok(BankStatementPreview {
        file_name: file_key,
        ledger_id,
        ledger_name: led.name,
        total_rows: rows.len() as i64,
        rows,
        error_count,
        matched_rows,
        unmatched_rows,
        withdrawals,
        deposits,
        candidates,
    })
}

pub fn apply_bank_statement(
    conn: &mut Connection,
    imports_dir: &Path,
    company_id: i64,
    ledger_id: i64,
    file_name: &str,
    manual_matches: &[BankStatementManualMatch],
) -> Result<BankStatementResult, String> {
    let prev = preview_bank_statement(conn, imports_dir, company_id, ledger_id, file_name)?;
    if prev.error_count > 0 {
        return Err(format!(
            "Import has {} row error(s). Nothing was imported.",
            prev.error_count
        ));
    }
    // Check the manual picks first. They win over the automatic 7-day match.
    let mut manual_for_row: HashMap<i64, i64> = HashMap::new();
    let mut manual_used: HashSet<i64> = HashSet::new();
    for mm in manual_matches {
        let row = prev
            .rows
            .iter()
            .find(|r| r.row_number == mm.row_number)
            .ok_or_else(|| format!("Row {} is not in this file.", mm.row_number))?;
        if !row.error.is_empty() {
            return Err(format!("Row {} has an error.", mm.row_number));
        }
        if row.already_applied {
            return Err(format!("Row {} was already applied.", mm.row_number));
        }
        if manual_for_row.contains_key(&mm.row_number) {
            return Err(format!("Row {} is matched more than once.", mm.row_number));
        }
        if !manual_used.insert(mm.entry_id) {
            return Err("The same entry is matched to more than one statement row.".into());
        }
        let entry: Option<(i64, Option<i64>, i64, String, i64, String, i64)> = conn
            .query_row(
                "SELECT v.company_id, e.ledger_id, e.reconciled, v.voucher_type, v.voucher_no, v.date, e.amount
                 FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id WHERE e.id = ?1",
                params![mm.entry_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((cid, lid, reconciled, vtype, vno, _date, amount)) = entry else {
            return Err(format!("Row {}: select a valid bank entry.", mm.row_number));
        };
        if cid != company_id || lid != Some(ledger_id) || reconciled != 0 {
            return Err(format!(
                "Row {}: select an uncleared entry of this bank ledger.",
                mm.row_number
            ));
        }
        let target = if row.deposit > 0 { row.deposit } else { -row.withdrawal };
        if amount != target {
            return Err(format!(
                "Row {}: {} #{} has amount {}, which does not match the statement row.",
                mm.row_number,
                voucher_type_title(&vtype),
                vno,
                money(amount.abs())
            ));
        }
        manual_for_row.insert(mm.row_number, mm.entry_id);
    }

    // Effective matches: manual picks first, then automatic matches that do not
    // reuse a picked entry.
    let mut taken: HashSet<i64> = manual_used.clone();
    let mut effective: Vec<(i64, String, i64)> = Vec::new();
    for r in &prev.rows {
        if r.already_applied || !r.error.is_empty() {
            continue;
        }
        if let Some(&id) = manual_for_row.get(&r.row_number) {
            effective.push((r.row_number, r.date.clone(), id));
        }
    }
    for r in &prev.rows {
        if r.already_applied || !r.error.is_empty() || manual_for_row.contains_key(&r.row_number) {
            continue;
        }
        if let Some(id) = r.matched_entry_id {
            if taken.insert(id) {
                effective.push((r.row_number, r.date.clone(), id));
            }
        }
    }
    if effective.is_empty() {
        return Err("No statement rows match uncleared bank entries. Nothing was changed.".into());
    }

    let tx = conn.transaction().map_err(db_err)?;
    for (row_number, date, entry_id) in &effective {
        tx.execute(
            "UPDATE voucher_entries SET reconciled = 1, cleared_date = ?1 WHERE id = ?2 AND reconciled = 0",
            params![date, entry_id],
        )
        .map_err(db_err)?;
        tx.execute(
            "INSERT OR IGNORE INTO bank_statement_applied
             (company_id, ledger_id, file_name, row_number, matched_entry_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![company_id, ledger_id, prev.file_name, row_number, entry_id],
        )
        .map_err(db_err)?;
    }
    let matched = effective.len() as i64;
    let done_rows: HashSet<i64> = effective.iter().map(|e| e.0).collect();
    let unmatched = prev
        .rows
        .iter()
        .filter(|r| r.error.is_empty() && !r.already_applied && !done_rows.contains(&r.row_number))
        .count() as i64;
    audit(
        &tx,
        company_id,
        "import",
        "bank_statement",
        None,
        &format!(
            "{} rows from {}, {} matched, {} unmatched",
            prev.total_rows, prev.file_name, matched, unmatched
        ),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(BankStatementResult {
        file_name: prev.file_name,
        total_rows: prev.total_rows,
        matched,
        unmatched,
    })
}

// ---------------- Phase 6: cost centres, BOM, orders ----------------

pub fn set_cost_centres_enabled(conn: &mut Connection, company_id: i64, enabled: bool) -> Result<Company, String> {
    let _ = get_company(conn, company_id)?;
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE companies SET cost_centres_enabled = ?1 WHERE id = ?2",
        params![if enabled { 1 } else { 0 }, company_id],
    )
    .map_err(db_err)?;
    audit(
        &tx,
        company_id,
        if enabled { "enable" } else { "disable" },
        "company",
        Some(company_id),
        if enabled { "Cost centres enabled" } else { "Cost centres disabled" },
    )?;
    tx.commit().map_err(db_err)?;
    get_company(conn, company_id)
}

fn clean_master_name(name: &str, what: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(format!("Enter a {} name.", what));
    }
    if n.chars().count() > 50 {
        return Err(format!("{} name is too long (max 50 characters).", what));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err(format!("{} name has invalid characters.", what));
    }
    Ok(n.to_string())
}

pub fn list_cost_categories(conn: &Connection, company_id: i64) -> Result<Vec<CostCategory>, String> {
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare("SELECT id, company_id, name FROM cost_categories WHERE company_id = ?1 ORDER BY name COLLATE NOCASE")
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(CostCategory { id: r.get(0)?, company_id: r.get(1)?, name: r.get(2)? })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_cost_category(conn: &mut Connection, input: &CostCategoryInput) -> Result<CostCategory, String> {
    let _ = get_company(conn, input.company_id)?;
    let name = clean_master_name(&input.name, "cost category")?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cost_categories WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A cost category named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO cost_categories (company_id, name) VALUES (?1, ?2)",
        params![input.company_id, name],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "cost_category", Some(id), &name)?;
    tx.commit().map_err(db_err)?;
    Ok(CostCategory { id, company_id: input.company_id, name })
}

pub fn delete_cost_category(conn: &mut Connection, category_id: i64) -> Result<(), String> {
    let row: Option<(i64, String)> = conn
        .query_row("SELECT company_id, name FROM cost_categories WHERE id = ?1", params![category_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(db_err)?;
    let (company_id, name) = row.ok_or_else(|| "Cost category not found.".to_string())?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cost_centres WHERE category_id = ?1",
            params![category_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!("Cannot delete '{}': cost centres use it. Delete them first.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM cost_categories WHERE id = ?1", params![category_id]).map_err(db_err)?;
    audit(&tx, company_id, "delete", "cost_category", Some(category_id), &name)?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

pub fn list_cost_centres(conn: &Connection, company_id: i64) -> Result<Vec<CostCentre>, String> {
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT cc.id, cc.company_id, cc.name, cc.category_id, COALESCE(cat.name, '')
             FROM cost_centres cc LEFT JOIN cost_categories cat ON cat.id = cc.category_id
             WHERE cc.company_id = ?1 ORDER BY cc.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(CostCentre {
                id: r.get(0)?,
                company_id: r.get(1)?,
                name: r.get(2)?,
                category_id: r.get(3)?,
                category_name: r.get(4)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn create_cost_centre(conn: &mut Connection, input: &CostCentreInput) -> Result<CostCentre, String> {
    let _ = get_company(conn, input.company_id)?;
    let name = clean_master_name(&input.name, "cost centre")?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cost_centres WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![input.company_id, name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A cost centre named '{}' already exists.", name));
    }
    let mut cat_name = String::new();
    if let Some(cat_id) = input.category_id {
        let row: Option<(i64, String)> = conn
            .query_row("SELECT company_id, name FROM cost_categories WHERE id = ?1", params![cat_id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(db_err)?;
        match row {
            Some((c, n)) if c == input.company_id => cat_name = n,
            _ => return Err("Select a valid cost category.".into()),
        }
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO cost_centres (company_id, name, category_id) VALUES (?1, ?2, ?3)",
        params![input.company_id, name, input.category_id],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(&tx, input.company_id, "create", "cost_centre", Some(id), &name)?;
    tx.commit().map_err(db_err)?;
    Ok(CostCentre {
        id,
        company_id: input.company_id,
        name,
        category_id: input.category_id,
        category_name: cat_name,
    })
}

pub fn delete_cost_centre(conn: &mut Connection, centre_id: i64) -> Result<(), String> {
    let row: Option<(i64, String)> = conn
        .query_row("SELECT company_id, name FROM cost_centres WHERE id = ?1", params![centre_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
        .map_err(db_err)?;
    let (company_id, name) = row.ok_or_else(|| "Cost centre not found.".to_string())?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM voucher_entries WHERE cost_centre_id = ?1",
            params![centre_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err(format!("Cannot delete '{}': voucher entries use it.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM cost_centres WHERE id = ?1", params![centre_id]).map_err(db_err)?;
    audit(&tx, company_id, "delete", "cost_centre", Some(centre_id), &name)?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

pub fn get_bom(conn: &Connection, company_id: i64, parent_item_id: i64) -> Result<BomView, String> {
    let parent: Option<(i64, String, String, i64)> = conn
        .query_row(
            "SELECT si.company_id, si.name, u.name, u.decimals
             FROM stock_items si JOIN units u ON u.id = si.unit_id WHERE si.id = ?1",
            params![parent_item_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (c, parent_name, unit_name, unit_decimals) = match parent {
        Some(v) if v.0 == company_id => v,
        _ => return Err("Select a valid finished item.".into()),
    };
    let mut stmt = conn
        .prepare(
            "SELECT b.component_item_id, si.name, u.name, u.decimals, b.qty
             FROM bom_lines b JOIN stock_items si ON si.id = b.component_item_id
             JOIN units u ON u.id = si.unit_id
             WHERE b.company_id = ?1 AND b.parent_item_id = ?2
             ORDER BY si.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, parent_item_id], |r| {
            Ok(BomLine {
                component_item_id: r.get(0)?,
                component_name: r.get(1)?,
                unit_name: r.get(2)?,
                unit_decimals: r.get(3)?,
                qty: r.get(4)?,
            })
        })
        .map_err(db_err)?;
    let mut lines = Vec::new();
    for row in rows {
        lines.push(row.map_err(db_err)?);
    }
    Ok(BomView { parent_item_id, parent_name, unit_name, unit_decimals, lines })
}

pub fn save_bom(conn: &mut Connection, input: &BomSaveInput) -> Result<BomView, String> {
    let _ = get_bom(conn, input.company_id, input.parent_item_id)?;
    let mut seen = HashSet::new();
    let mut clean: Vec<(i64, f64)> = Vec::new();
    for line in &input.lines {
        if line.component_item_id <= 0 {
            return Err("Select a component item.".into());
        }
        if line.component_item_id == input.parent_item_id {
            return Err("A finished item cannot be a component of itself.".into());
        }
        if !line.qty.is_finite() || line.qty <= 0.0 {
            return Err("Component quantity must be greater than zero.".into());
        }
        if line.qty > 1_000_000_000.0 {
            return Err("Component quantity is too large.".into());
        }
        let c: Option<i64> = conn
            .query_row(
                "SELECT company_id FROM stock_items WHERE id = ?1",
                params![line.component_item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if c != Some(input.company_id) {
            return Err("Select a component item of this company.".into());
        }
        if !seen.insert(line.component_item_id) {
            return Err("A component item appears more than once.".into());
        }
        clean.push((line.component_item_id, line.qty));
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "DELETE FROM bom_lines WHERE company_id = ?1 AND parent_item_id = ?2",
        params![input.company_id, input.parent_item_id],
    )
    .map_err(db_err)?;
    for (comp, qty) in &clean {
        tx.execute(
            "INSERT INTO bom_lines (company_id, parent_item_id, component_item_id, qty) VALUES (?1, ?2, ?3, ?4)",
            params![input.company_id, input.parent_item_id, comp, qty],
        )
        .map_err(db_err)?;
    }
    audit(
        &tx,
        input.company_id,
        "update",
        "bom",
        Some(input.parent_item_id),
        &format!("{} component(s)", clean.len()),
    )?;
    tx.commit().map_err(db_err)?;
    get_bom(conn, input.company_id, input.parent_item_id)
}

fn order_note_types(kind: &str) -> Result<(&'static str, &'static str, &'static str), String> {
    match kind {
        "sales" => Ok(("sales_order", "delivery_note", "sales")),
        "purchase" => Ok(("purchase_order", "receipt_note", "purchase")),
        _ => Err("Order kind must be 'sales' or 'purchase'.".into()),
    }
}

fn order_line_done(conn: &Connection, order_item_id: i64, note_type: &str, exclude_voucher_id: Option<i64>) -> Result<f64, String> {
    conn.query_row(
        "SELECT COALESCE(SUM(vi.qty), 0) FROM voucher_items vi
         JOIN vouchers v ON v.id = vi.voucher_id
         WHERE vi.ref_item_id = ?1 AND v.voucher_type = ?2
           AND (?3 IS NULL OR v.id <> ?3)",
        params![order_item_id, note_type, exclude_voucher_id],
        |r| r.get(0),
    )
    .map_err(db_err)
}

fn order_line_invoiced(conn: &Connection, order_item_id: i64, note_type: &str, invoice_type: &str) -> Result<f64, String> {
    conn.query_row(
        "SELECT COALESCE(SUM(ivi.qty), 0) FROM voucher_items ivi
         JOIN vouchers iv ON iv.id = ivi.voucher_id
         JOIN voucher_items nvi ON nvi.id = ivi.ref_item_id
         JOIN vouchers nv ON nv.id = nvi.voucher_id
         WHERE nvi.ref_item_id = ?1 AND nv.voucher_type = ?2 AND iv.voucher_type = ?3",
        params![order_item_id, note_type, invoice_type],
        |r| r.get(0),
    )
    .map_err(db_err)
}

pub fn list_order_options(conn: &Connection, company_id: i64, kind: &str) -> Result<Vec<OrderOption>, String> {
    let (order_type, note_type, _) = order_note_types(kind)?;
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_no, v.date, v.party_ledger_id, COALESCE(l.name, '')
             FROM vouchers v LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             WHERE v.company_id = ?1 AND v.voucher_type = ?2
             ORDER BY v.date DESC, v.voucher_no DESC, v.id DESC",
        )
        .map_err(db_err)?;
    let heads = stmt
        .query_map(params![company_id, order_type], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(db_err)?;
    let mut head_rows = Vec::new();
    for h in heads {
        head_rows.push(h.map_err(db_err)?);
    }
    let mut out = Vec::new();
    for (vid, vno, date, party_id, party_name) in head_rows {
        let Some(party_id) = party_id else { continue };
        let mut stmt = conn
            .prepare(
                "SELECT vi.id, vi.item_id, si.name, u.name, u.decimals, vi.qty, vi.rate
                 FROM voucher_items vi JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 WHERE vi.voucher_id = ?1 ORDER BY vi.position ASC, vi.id ASC",
            )
            .map_err(db_err)?;
        let lines = stmt
            .query_map(params![vid], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, f64>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })
            .map_err(db_err)?;
        let mut items = Vec::new();
        for l in lines {
            let (line_id, item_id, item_name, unit_name, unit_decimals, ordered, rate) = l.map_err(db_err)?;
            let done = order_line_done(conn, line_id, note_type, None)?;
            let pending = ordered - done;
            if pending > 1e-6 {
                items.push(OrderOptionItem {
                    voucher_item_id: line_id,
                    item_id,
                    item_name,
                    unit_name,
                    unit_decimals,
                    ordered_qty: ordered,
                    done_qty: done,
                    pending_qty: pending,
                    rate,
                });
            }
        }
        if !items.is_empty() {
            out.push(OrderOption {
                voucher_id: vid,
                voucher_no: vno,
                voucher_prefix: stored_prefix(conn, company_id, order_type),
                date,
                party_ledger_id: party_id,
                party_name,
                items,
            });
        }
    }
    Ok(out)
}

pub fn order_book(conn: &Connection, company_id: i64, from: &str, to: &str, kind: &str) -> Result<OrderBook, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates (YYYY-MM-DD).".into());
    }
    if from > to {
        return Err("From date cannot be after To date.".into());
    }
    let (order_type, note_type, invoice_type) = order_note_types(kind)?;
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_no, v.date, COALESCE(l.name, '')
             FROM vouchers v LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             WHERE v.company_id = ?1 AND v.voucher_type = ?2 AND v.date >= ?3 AND v.date <= ?4
             ORDER BY v.date ASC, v.voucher_no ASC, v.id ASC",
        )
        .map_err(db_err)?;
    let orders = stmt
        .query_map(params![company_id, order_type, from, to], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
        })
        .map_err(db_err)?;
    let mut order_rows = Vec::new();
    for o in orders {
        order_rows.push(o.map_err(db_err)?);
    }
    let prefix = stored_prefix(conn, company_id, order_type);
    let mut rows: Vec<OrderBookRow> = Vec::new();
    let mut total_order_value: i64 = 0;
    let mut total_pending_value: i64 = 0;
    for (vid, vno, date, party_name) in order_rows {
        let mut stmt = conn
            .prepare(
                "SELECT vi.id, vi.item_id, si.name, u.name, u.decimals, vi.qty, vi.rate, vi.amount
                 FROM voucher_items vi JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 WHERE vi.voucher_id = ?1 ORDER BY vi.position ASC, vi.id ASC",
            )
            .map_err(db_err)?;
        let lines = stmt
            .query_map(params![vid], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, f64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(db_err)?;
        for l in lines {
            let (line_id, item_id, item_name, unit_name, unit_decimals, ordered, rate, amount) = l.map_err(db_err)?;
            let done = order_line_done(conn, line_id, note_type, None)?;
            let invoiced = order_line_invoiced(conn, line_id, note_type, invoice_type)?;
            let pending = (ordered - done).max(0.0);
            let status = if done <= 1e-6 {
                "open"
            } else if done + 1e-6 >= ordered {
                "closed"
            } else {
                "partly"
            };
            total_order_value += amount;
            total_pending_value += (pending * rate as f64).round() as i64;
            rows.push(OrderBookRow {
                voucher_id: vid,
                voucher_no: vno,
                voucher_prefix: prefix.clone(),
                date: date.clone(),
                party_name: party_name.clone(),
                item_id,
                item_name,
                unit_name,
                unit_decimals,
                ordered_qty: ordered,
                done_qty: done,
                invoiced_qty: invoiced,
                pending_qty: pending,
                rate,
                amount,
                status: status.to_string(),
            });
        }
    }
    Ok(OrderBook {
        from: from.to_string(),
        to: to.to_string(),
        kind: kind.to_string(),
        rows,
        total_order_value,
        total_pending_value,
    })
}

pub fn cost_centre_summary(conn: &Connection, company_id: i64, from: &str, to: &str) -> Result<CostCentreSummary, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates (YYYY-MM-DD).".into());
    }
    if from > to {
        return Err("From date cannot be after To date.".into());
    }
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT cc.id, cc.name, COALESCE(cat.name, ''),
                    COALESCE(SUM(CASE WHEN e.amount > 0 THEN e.amount ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN e.amount < 0 THEN -e.amount ELSE 0 END), 0)
             FROM voucher_entries e
             JOIN vouchers v ON v.id = e.voucher_id
             JOIN cost_centres cc ON cc.id = e.cost_centre_id
             LEFT JOIN cost_categories cat ON cat.id = cc.category_id
             WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3 AND e.cost_centre_id IS NOT NULL
             GROUP BY cc.id, cc.name, cat.name
             ORDER BY cc.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, from, to], |r| {
            let debit: i64 = r.get(3)?;
            let credit: i64 = r.get(4)?;
            Ok(CostCentreSummaryRow {
                cost_centre_id: r.get(0)?,
                cost_centre_name: r.get(1)?,
                category_name: r.get(2)?,
                debit,
                credit,
                net: debit - credit,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    let total_debit = out.iter().map(|r| r.debit).sum();
    let total_credit = out.iter().map(|r| r.credit).sum();
    Ok(CostCentreSummary {
        from: from.to_string(),
        to: to.to_string(),
        rows: out,
        total_debit,
        total_credit,
    })
}

pub fn cost_centre_allocation(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
    centre_id: Option<i64>,
) -> Result<CostCentreAllocation, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates (YYYY-MM-DD).".into());
    }
    if from > to {
        return Err("From date cannot be after To date.".into());
    }
    let _ = get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT v.date, v.id, v.voucher_type, v.voucher_no, COALESCE(l.name, ''), COALESCE(g.name, ''),
                    cc.name, COALESCE(cat.name, ''), e.amount, v.narration
             FROM voucher_entries e
             JOIN vouchers v ON v.id = e.voucher_id
             JOIN ledgers l ON l.id = e.ledger_id
             JOIN groups g ON g.id = l.group_id
             JOIN cost_centres cc ON cc.id = e.cost_centre_id
             LEFT JOIN cost_categories cat ON cat.id = cc.category_id
             WHERE v.company_id = ?1 AND v.date >= ?2 AND v.date <= ?3 AND e.cost_centre_id IS NOT NULL
               AND (?4 IS NULL OR cc.id = ?4)
             ORDER BY v.date ASC, v.voucher_no ASC, e.position ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, from, to, centre_id], |r| {
            let amt: i64 = r.get(8)?;
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                amt,
                r.get::<_, String>(9)?,
            ))
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    let mut total_debit = 0i64;
    let mut total_credit = 0i64;
    for row in rows {
        let (date, vid, vtype, vno, ledger_name, group_name, centre, cat, amt, narration) = row.map_err(db_err)?;
        if amt > 0 {
            total_debit += amt;
        } else {
            total_credit += -amt;
        }
        out.push(CostCentreAllocationRow {
            date,
            voucher_id: vid,
            voucher_type: vtype.clone(),
            voucher_no: vno,
            voucher_prefix: stored_prefix(conn, company_id, &vtype),
            ledger_name,
            group_name,
            cost_centre_name: centre,
            category_name: cat,
            debit: if amt > 0 { amt } else { 0 },
            credit: if amt < 0 { -amt } else { 0 },
            narration,
        });
    }
    Ok(CostCentreAllocation {
        from: from.to_string(),
        to: to.to_string(),
        rows: out,
        total_debit,
        total_credit,
    })
}


// ---------------- Phase 7: year-end close ----------------

pub fn list_financial_years(conn: &Connection, company_id: i64) -> Result<Vec<FinancialYear>, String> {
    let company = get_company(conn, company_id)?;
    let mut out: Vec<FinancialYear> = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT fy_start, fy_end, closed_at FROM year_closes
             WHERE company_id = ?1 ORDER BY fy_end ASC, id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db_err)?;
    for row in rows {
        let (from, to, _closed_at) = row.map_err(db_err)?;
        out.push(FinancialYear {
            label: format!("FY {} to {} (closed)", from, to),
            from,
            to,
            closed: true,
            current: false,
        });
    }
    out.push(FinancialYear {
        label: format!("FY {} to {} (current)", company.books_from, company.fy_end),
        from: company.books_from.clone(),
        to: company.fy_end.clone(),
        closed: false,
        current: true,
    });
    Ok(out)
}

pub fn close_financial_year(
    conn: &mut Connection,
    backups_dir: &Path,
    company_id: i64,
) -> Result<CloseYearResult, String> {
    let company = get_company(conn, company_id)?;
    let fy_start = company.books_from.clone();
    let fy_end = company.fy_end.clone();
    if !company.year_closed_until.is_empty() && company.year_closed_until >= fy_end {
        return Err("This financial year is already closed.".into());
    }
    let later: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1 AND date > ?2",
            params![company_id, fy_end],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if later > 0 {
        return Err(format!(
            "Vouchers dated after {} exist. Remove them before closing the year.",
            fy_end
        ));
    }
    // Safety backup before any change.
    let backup_path = write_backup(conn, backups_dir, "ZledgerCraft-pre-close")?;
    let next_books_from = add_days(conn, &fy_end, 1);

    // Closing ledger balances as on fy_end (opening + all entries to date).
    let mut ledger_rows: Vec<(i64, String, i64)> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT l.id, l.name,
                        l.opening_balance + COALESCE((
                            SELECT SUM(e.amount) FROM voucher_entries e
                            JOIN vouchers v ON v.id = e.voucher_id
                            WHERE e.ledger_id = l.id AND v.company_id = l.company_id AND v.date <= ?2
                        ), 0)
                 FROM ledgers l WHERE l.company_id = ?1
                 ORDER BY l.name COLLATE NOCASE, l.id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, fy_end], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
            })
            .map_err(db_err)?;
        for row in rows {
            ledger_rows.push(row.map_err(db_err)?);
        }
    }
    let stock = crate::reports::stock_summary(conn, company_id, &fy_end)?;
    let ledger_count = ledger_rows.len() as i64;
    let stock_item_count = stock.rows.len() as i64;

    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO year_closes (company_id, fy_start, fy_end, next_books_from, backup_path, ledger_count, stock_item_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![company_id, fy_start, fy_end, next_books_from, backup_path, ledger_count, stock_item_count],
    )
    .map_err(db_err)?;
    let close_id = tx.last_insert_rowid();
    for (ledger_id, name, balance) in &ledger_rows {
        tx.execute(
            "INSERT INTO year_close_ledger_balances (year_close_id, ledger_id, ledger_name, closing_balance)
             VALUES (?1, ?2, ?3, ?4)",
            params![close_id, ledger_id, name, balance],
        )
        .map_err(db_err)?;
    }
    for row in &stock.rows {
        tx.execute(
            "INSERT INTO year_close_stock_balances (year_close_id, stock_item_id, item_name, closing_qty, closing_value)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![close_id, row.item_id, row.name, row.closing_qty, row.closing_value],
        )
        .map_err(db_err)?;
    }
    tx.execute(
        "UPDATE companies SET books_from = ?1, lock_date = ?2, year_closed_until = ?2 WHERE id = ?3",
        params![next_books_from, fy_end, company_id],
    )
    .map_err(db_err)?;
    audit(
        &tx,
        company_id,
        "close",
        "financial_year",
        Some(company_id),
        &format!(
            "{} to {} closed; new books from {}; backup {}",
            fy_start, fy_end, next_books_from, backup_path
        ),
    )?;
    tx.commit().map_err(db_err)?;
    let updated = get_company(conn, company_id)?;
    Ok(CloseYearResult {
        company: updated,
        backup_path,
        fy_start,
        fy_end,
        next_books_from,
        ledger_count,
        stock_item_count,
    })
}

pub fn export_pdf(
    conn: &Connection,
    exports_dir: &Path,
    file_stem: &str,
    bytes: &[u8],
) -> Result<String, String> {
    if !valid_file_stem(file_stem) {
        return Err("Invalid file name.".into());
    }
    let ts: String = conn
        .query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    std::fs::create_dir_all(exports_dir).map_err(|e| format!("Cannot create export folder: {}", e))?;
    let path = exports_dir.join(format!("{}-{}.pdf", file_stem, ts));
    std::fs::write(&path, bytes).map_err(|e| format!("Cannot write file: {}", e))?;
    let _ = audit(conn, 0, "export", "file", None, &format!("Exported {}.pdf", file_stem));
    Ok(path.to_string_lossy().to_string())
}

pub fn export_json(
    conn: &Connection,
    exports_dir: &Path,
    file_stem: &str,
    content: &str,
) -> Result<String, String> {
    if !valid_file_stem(file_stem) {
        return Err("Invalid file name.".into());
    }
    let ts: String = conn
        .query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))
        .map_err(db_err)?;
    std::fs::create_dir_all(exports_dir).map_err(|e| format!("Cannot create export folder: {}", e))?;
    let path = exports_dir.join(format!("{}-{}.json", file_stem, ts));
    std::fs::write(&path, content).map_err(|e| format!("Cannot write file: {}", e))?;
    let _ = audit(conn, 0, "export", "file", None, &format!("Exported {}.json", file_stem));
    Ok(path.to_string_lossy().to_string())
}
