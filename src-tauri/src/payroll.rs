use crate::core;
use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};

fn db_err(e: rusqlite::Error) -> String {
    e.to_string()
}

fn clean_required(s: &str, what: &str, max: usize) -> Result<String, String> {
    let t = s.trim().to_string();
    if t.is_empty() {
        return Err(format!("{} is required.", what));
    }
    if t.chars().count() > max {
        return Err(format!("{} is too long (max {} characters).", what, max));
    }
    Ok(t)
}

fn clean_opt(s: Option<&str>, max: usize) -> Result<String, String> {
    let t = s.unwrap_or("").trim().to_string();
    if t.chars().count() > max {
        return Err(format!("Value is too long (max {} characters).", max));
    }
    Ok(t)
}

pub fn valid_month(m: &str) -> bool {
    m.len() == 7 && m.as_bytes()[4] == b'-' && core::valid_date(&format!("{}-01", m))
}

fn validate_month(m: &str) -> Result<(), String> {
    if !valid_month(m) {
        return Err("Enter a valid month (YYYY-MM).".into());
    }
    Ok(())
}

fn validate_month_range(from: &str, to: &str) -> Result<(), String> {
    validate_month(from)?;
    validate_month(to)?;
    if from > to {
        return Err("From month must be on or before To month.".into());
    }
    Ok(())
}

/// (first day, last day, days in month)
fn month_bounds(conn: &Connection, month: &str) -> Result<(String, String, i64), String> {
    validate_month(month)?;
    let (first, last): (String, String) = conn
        .query_row(
            "SELECT date(?1 || '-01'), date(?1 || '-01', '+1 month', '-1 day')",
            params![month],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_err)?;
    let days: i64 = last
        .get(8..10)
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    Ok((first, last, days))
}

fn audit(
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

fn round_paise(v: f64) -> i64 {
    v.round() as i64
}

// ---------------- Pay heads ----------------

fn map_pay_head(row: &rusqlite::Row) -> rusqlite::Result<PayHead> {
    Ok(PayHead {
        id: row.get(0)?,
        company_id: row.get(1)?,
        name: row.get(2)?,
        kind: row.get(3)?,
        statutory: row.get(4)?,
        calc_type: row.get(5)?,
        amount: row.get(6)?,
        percent: row.get(7)?,
        percent_of: row.get(8)?,
        ledger_id: row.get(9)?,
        employer_paid: row.get::<_, i64>(10)? != 0,
    })
}

pub fn list_pay_heads(conn: &Connection, company_id: i64) -> Result<Vec<PayHead>, String> {
    core::get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, company_id, name, kind, statutory, calc_type, amount, percent, percent_of, ledger_id, employer_paid
             FROM pay_heads WHERE company_id = ?1 ORDER BY kind DESC, id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], map_pay_head)
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    Ok(out)
}

fn get_pay_head(conn: &Connection, id: i64) -> Result<PayHead, String> {
    conn.query_row(
        "SELECT id, company_id, name, kind, statutory, calc_type, amount, percent, percent_of, ledger_id, employer_paid
         FROM pay_heads WHERE id = ?1",
        params![id],
        map_pay_head,
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Pay head not found.".to_string())
}

fn prepare_pay_head(
    conn: &Connection,
    input: &PayHeadInput,
    exclude_id: Option<i64>,
) -> Result<(String, String, String, String, i64, f64, String, bool), String> {
    core::get_company(conn, input.company_id)?;
    let name = clean_required(&input.name, "Pay head name", 60)?;
    let kind = input.kind.trim().to_lowercase();
    if kind != "earning" && kind != "deduction" {
        return Err("Pay head kind must be 'earning' or 'deduction'.".into());
    }
    let statutory = input
        .statutory
        .as_deref()
        .unwrap_or("none")
        .trim()
        .to_lowercase();
    if !matches!(statutory.as_str(), "none" | "pf" | "esi" | "tds") {
        return Err("Statutory tag must be none, pf, esi or tds.".into());
    }
    if kind == "earning" && statutory != "none" {
        return Err("PF, ESI and TDS are deductions. Set the pay head kind to deduction.".into());
    }
    let employer = input.employer_paid.unwrap_or(false);
    if employer {
        if kind != "deduction" {
            return Err("Employer contributions must have the deduction kind.".into());
        }
        if statutory != "pf" && statutory != "esi" {
            return Err("Employer contributions must be tagged PF or ESI.".into());
        }
    }
    let calc_type = input.calc_type.trim().to_lowercase();
    if calc_type != "fixed" && calc_type != "percent" {
        return Err("Calculation type must be 'fixed' or 'percent'.".into());
    }
    let (amount, percent, percent_of) = if calc_type == "fixed" {
        if input.amount <= 0 {
            return Err("Fixed pay head amount must be greater than zero.".into());
        }
        if input.amount > 1_000_000_000 {
            return Err("Fixed pay head amount is too large.".into());
        }
        (input.amount, 0.0, "basic".to_string())
    } else {
        if !(input.percent.is_finite() && input.percent > 0.0 && input.percent <= 100.0) {
            return Err("Percent rate must be greater than 0 and up to 100.".into());
        }
        let mut po = input
            .percent_of
            .as_deref()
            .unwrap_or("basic")
            .trim()
            .to_lowercase();
        if po.is_empty() {
            po = "basic".into();
        }
        if po != "basic" && po != "gross" {
            return Err("Percent base must be 'basic' or 'gross'.".into());
        }
        if kind == "earning" && po == "gross" {
            return Err("Percent earning heads calculate on basic pay.".into());
        }
        (0, input.percent, po)
    };
    let dup: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pay_heads WHERE company_id = ?1 AND name = ?2 COLLATE NOCASE AND id <> ?3",
            params![input.company_id, name, exclude_id.unwrap_or(-1)],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if dup > 0 {
        return Err(format!("A pay head named '{}' already exists.", name));
    }
    Ok((
        name,
        kind,
        statutory,
        calc_type,
        amount,
        percent,
        percent_of,
        employer,
    ))
}

pub fn create_pay_head(conn: &mut Connection, input: &PayHeadInput) -> Result<PayHead, String> {
    let tx = conn.transaction().map_err(db_err)?;
    let (name, kind, statutory, calc_type, amount, percent, percent_of, employer) =
        prepare_pay_head(&tx, input, None)?;
    tx.execute(
        "INSERT INTO pay_heads (company_id, name, kind, statutory, calc_type, amount, percent, percent_of, employer_paid)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            input.company_id,
            name,
            kind,
            statutory,
            calc_type,
            amount,
            percent,
            percent_of,
            if employer { 1 } else { 0 }
        ],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(
        &tx,
        input.company_id,
        "create",
        "pay_head",
        Some(id),
        &format!("Pay head '{}'", name),
    )?;
    tx.commit().map_err(db_err)?;
    get_pay_head(conn, id)
}

pub fn update_pay_head(conn: &mut Connection, pay_head_id: i64, input: &PayHeadInput) -> Result<PayHead, String> {
    let existing = get_pay_head(conn, pay_head_id)?;
    if existing.company_id != input.company_id {
        return Err("Pay head does not belong to this company.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    let (name, kind, statutory, calc_type, amount, percent, percent_of, employer) =
        prepare_pay_head(&tx, input, Some(pay_head_id))?;
    tx.execute(
        "UPDATE pay_heads SET name = ?1, kind = ?2, statutory = ?3, calc_type = ?4, amount = ?5, percent = ?6, percent_of = ?7, employer_paid = ?8
         WHERE id = ?9",
        params![name, kind, statutory, calc_type, amount, percent, percent_of, if employer { 1 } else { 0 }, pay_head_id],
    )
    .map_err(db_err)?;
    audit(
        &tx,
        input.company_id,
        "update",
        "pay_head",
        Some(pay_head_id),
        &format!("Pay head '{}'", name),
    )?;
    tx.commit().map_err(db_err)?;
    get_pay_head(conn, pay_head_id)
}

pub fn delete_pay_head(conn: &mut Connection, pay_head_id: i64) -> Result<(), String> {
    let head = get_pay_head(conn, pay_head_id)?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM payroll_line_items WHERE pay_head_id = ?1",
            params![pay_head_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err("This pay head is used in posted payroll. It cannot be deleted.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM pay_heads WHERE id = ?1", params![pay_head_id])
        .map_err(db_err)?;
    audit(
        &tx,
        head.company_id,
        "delete",
        "pay_head",
        Some(pay_head_id),
        &format!("Pay head '{}'", head.name),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Employees ----------------

fn map_employee(row: &rusqlite::Row) -> rusqlite::Result<Employee> {
    Ok(Employee {
        id: row.get(0)?,
        company_id: row.get(1)?,
        code: row.get(2)?,
        name: row.get(3)?,
        department: row.get(4)?,
        designation: row.get(5)?,
        doj: row.get(6)?,
        basic_pay: row.get(7)?,
        pan: row.get(8)?,
        uan: row.get(9)?,
        esi_no: row.get(10)?,
        bank_name: row.get(11)?,
        bank_account: row.get(12)?,
        bank_ifsc: row.get(13)?,
        active: row.get::<_, i64>(14)? != 0,
        created_at: row.get(15)?,
    })
}

pub fn list_employees(conn: &Connection, company_id: i64) -> Result<Vec<Employee>, String> {
    core::get_company(conn, company_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, company_id, code, name, department, designation, doj, basic_pay, pan, uan, esi_no,
                    bank_name, bank_account, bank_ifsc, active, created_at
             FROM employees WHERE company_id = ?1 ORDER BY code COLLATE NOCASE, id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt.query_map(params![company_id], map_employee).map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    Ok(out)
}

fn get_employee(conn: &Connection, id: i64) -> Result<Employee, String> {
    conn.query_row(
        "SELECT id, company_id, code, name, department, designation, doj, basic_pay, pan, uan, esi_no,
                bank_name, bank_account, bank_ifsc, active, created_at
         FROM employees WHERE id = ?1",
        params![id],
        map_employee,
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "Employee not found.".to_string())
}

fn prepare_employee(
    conn: &Connection,
    input: &EmployeeInput,
    exclude_id: Option<i64>,
) -> Result<(String, String, String, String, String, i64, String, String, String, String, String, String, bool), String> {
    core::get_company(conn, input.company_id)?;
    let code = clean_required(&input.code, "Employee code", 20)?;
    let name = clean_required(&input.name, "Employee name", 80)?;
    let department = clean_opt(input.department.as_deref(), 60)?;
    let designation = clean_opt(input.designation.as_deref(), 60)?;
    let doj = input.doj.as_deref().unwrap_or("").trim().to_string();
    if !doj.is_empty() && !core::valid_date(&doj) {
        return Err("Date of joining must be a valid date (YYYY-MM-DD) or empty.".into());
    }
    if input.basic_pay < 0 {
        return Err("Basic pay cannot be negative.".into());
    }
    if input.basic_pay > 1_000_000_000 {
        return Err("Basic pay is too large.".into());
    }
    let pan = input.pan.as_deref().unwrap_or("").trim().to_uppercase();
    if !pan.is_empty() && (pan.len() != 10 || !pan.chars().all(|c| c.is_ascii_alphanumeric())) {
        return Err("PAN must be 10 letters or digits, or empty.".into());
    }
    let uan = input.uan.as_deref().unwrap_or("").trim().to_string();
    if !uan.is_empty() && (uan.len() != 12 || !uan.chars().all(|c| c.is_ascii_digit())) {
        return Err("UAN must be 12 digits, or empty.".into());
    }
    let esi_no = clean_opt(input.esi_no.as_deref(), 20)?;
    let bank_name = clean_opt(input.bank_name.as_deref(), 80)?;
    let bank_account = clean_opt(input.bank_account.as_deref(), 30)?;
    let bank_ifsc = input.bank_ifsc.as_deref().unwrap_or("").trim().to_uppercase();
    if !bank_ifsc.is_empty() && (bank_ifsc.len() != 11 || !bank_ifsc.chars().all(|c| c.is_ascii_alphanumeric())) {
        return Err("IFSC must be 11 letters or digits, or empty.".into());
    }
    let active = input.active.unwrap_or(true);
    let dup: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE company_id = ?1 AND code = ?2 COLLATE NOCASE AND id <> ?3",
            params![input.company_id, code, exclude_id.unwrap_or(-1)],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if dup > 0 {
        return Err(format!("An employee with code '{}' already exists.", code));
    }
    Ok((
        code, name, department, designation, doj, input.basic_pay, pan, uan, esi_no, bank_name,
        bank_account, bank_ifsc, active,
    ))
}

pub fn create_employee(conn: &mut Connection, input: &EmployeeInput) -> Result<Employee, String> {
    let tx = conn.transaction().map_err(db_err)?;
    let v = prepare_employee(&tx, input, None)?;
    tx.execute(
        "INSERT INTO employees (company_id, code, name, department, designation, doj, basic_pay, pan, uan, esi_no, bank_name, bank_account, bank_ifsc, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            input.company_id, v.0, v.1, v.2, v.3, v.4, v.5, v.6, v.7, v.8, v.9, v.10, v.11,
            if v.12 { 1 } else { 0 }
        ],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    audit(
        &tx,
        input.company_id,
        "create",
        "employee",
        Some(id),
        &format!("Employee {} - {}", v.0, v.1),
    )?;
    tx.commit().map_err(db_err)?;
    get_employee(conn, id)
}

pub fn update_employee(conn: &mut Connection, employee_id: i64, input: &EmployeeInput) -> Result<Employee, String> {
    let existing = get_employee(conn, employee_id)?;
    if existing.company_id != input.company_id {
        return Err("Employee does not belong to this company.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    let v = prepare_employee(&tx, input, Some(employee_id))?;
    tx.execute(
        "UPDATE employees SET code = ?1, name = ?2, department = ?3, designation = ?4, doj = ?5, basic_pay = ?6,
            pan = ?7, uan = ?8, esi_no = ?9, bank_name = ?10, bank_account = ?11, bank_ifsc = ?12, active = ?13
         WHERE id = ?14",
        params![
            v.0, v.1, v.2, v.3, v.4, v.5, v.6, v.7, v.8, v.9, v.10, v.11,
            if v.12 { 1 } else { 0 }, employee_id
        ],
    )
    .map_err(db_err)?;
    audit(
        &tx,
        input.company_id,
        "update",
        "employee",
        Some(employee_id),
        &format!("Employee {} - {}", v.0, v.1),
    )?;
    tx.commit().map_err(db_err)?;
    get_employee(conn, employee_id)
}

pub fn delete_employee(conn: &mut Connection, employee_id: i64) -> Result<(), String> {
    let emp = get_employee(conn, employee_id)?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM payroll_lines WHERE employee_id = ?1",
            params![employee_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if used > 0 {
        return Err("This employee has posted payroll. Set the employee inactive instead of deleting.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM employees WHERE id = ?1", params![employee_id])
        .map_err(db_err)?;
    audit(
        &tx,
        emp.company_id,
        "delete",
        "employee",
        Some(employee_id),
        &format!("Employee {} - {}", emp.code, emp.name),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Attendance ----------------

pub fn get_attendance(conn: &Connection, company_id: i64, month: &str) -> Result<Vec<AttendanceRow>, String> {
    core::get_company(conn, company_id)?;
    let (_first, _last, days) = month_bounds(conn, month)?;
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.code, e.name, COALESCE(a.paid_days, ?2), COALESCE(a.leave_days, 0)
             FROM employees e
             LEFT JOIN attendance a ON a.employee_id = e.id AND a.month = ?3
             WHERE e.company_id = ?1 AND e.active = 1
             ORDER BY e.code COLLATE NOCASE, e.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, days as f64, month], |r| {
            Ok(AttendanceRow {
                employee_id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                paid_days: r.get(3)?,
                leave_days: r.get(4)?,
                days_in_month: days,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    Ok(out)
}

pub fn save_attendance(conn: &mut Connection, input: &AttendanceSaveInput) -> Result<Vec<AttendanceRow>, String> {
    core::get_company(conn, input.company_id)?;
    let (_first, _last, days) = month_bounds(conn, &input.month)?;
    let posted: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM payroll_runs WHERE company_id = ?1 AND month = ?2",
            params![input.company_id, input.month],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if posted > 0 {
        return Err("Payroll for this month is already posted. Attendance cannot change.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    for row in &input.rows {
        let belongs: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM employees WHERE id = ?1 AND company_id = ?2",
                params![row.employee_id, input.company_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err("Attendance row points to an employee from another company.".into());
        }
        if !row.paid_days.is_finite() || !row.leave_days.is_finite() || row.paid_days < 0.0 || row.leave_days < 0.0 {
            return Err("Paid days and leave days cannot be negative.".into());
        }
        if row.paid_days + row.leave_days > days as f64 + 1e-9 {
            return Err(format!(
                "Paid days plus leave days cannot be more than {} for this month.",
                days
            ));
        }
        tx.execute(
            "INSERT INTO attendance (company_id, employee_id, month, paid_days, leave_days)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(employee_id, month) DO UPDATE SET paid_days = excluded.paid_days, leave_days = excluded.leave_days",
            params![input.company_id, row.employee_id, input.month, row.paid_days, row.leave_days],
        )
        .map_err(db_err)?;
    }
    audit(
        &tx,
        input.company_id,
        "save",
        "attendance",
        None,
        &format!("Attendance for {} ({} rows)", input.month, input.rows.len()),
    )?;
    tx.commit().map_err(db_err)?;
    get_attendance(conn, input.company_id, &input.month)
}

// ---------------- Payroll run ----------------

fn ensure_ledger(
    conn: &Connection,
    company_id: i64,
    group_key: &str,
    name: &str,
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
    let group_id: i64 = conn
        .query_row(
            "SELECT id FROM groups WHERE company_id = ?1 AND system_key = ?2",
            params![company_id, group_key],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?
        .ok_or_else(|| format!("Required ledger group '{}' is missing.", group_key))?;
    conn.execute(
        "INSERT INTO ledgers (company_id, name, group_id, opening_balance) VALUES (?1, ?2, ?3, 0)",
        params![company_id, name, group_id],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    audit(conn, company_id, "create", "ledger", Some(id), &format!("Ledger '{}'", name))?;
    Ok(id)
}

struct LineItem {
    pay_head_id: i64,
    pay_head_name: String,
    kind: String,
    statutory: String,
    amount: i64,
}

struct ComputedLine {
    employee_id: i64,
    paid_days: f64,
    leave_days: f64,
    basic_pay: i64,
    gross: i64,
    deductions: i64,
    net: i64,
    items: Vec<LineItem>,
}

pub fn run_payroll(conn: &mut Connection, company_id: i64, month: &str) -> Result<PayrollRunResult, String> {
    let company = core::get_company(conn, company_id)?;
    let (_first, last, days) = month_bounds(conn, month)?;
    if last < company.books_from {
        return Err(format!(
            "Payroll date {} is before the books beginning date ({}).",
            last, company.books_from
        ));
    }
    if !company.lock_date.is_empty() && last <= company.lock_date {
        return Err(format!(
            "Books are locked up to {}. Open the lock date or pick a later month.",
            company.lock_date
        ));
    }
    let already: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM payroll_runs WHERE company_id = ?1 AND month = ?2",
            params![company_id, month],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if already > 0 {
        return Err(format!("Payroll for {} is already posted.", month));
    }
    let heads = list_pay_heads(conn, company_id)?;
    let earnings: Vec<&PayHead> = heads.iter().filter(|h| h.kind == "earning").collect();
    let deductions: Vec<&PayHead> = heads.iter().filter(|h| h.kind == "deduction").collect();
    if earnings.is_empty() {
        return Err("Add at least one earning pay head before running payroll.".into());
    }
    let emps = list_employees(conn, company_id)?;
    let active: Vec<&Employee> = emps.iter().filter(|e| e.active).collect();
    if active.is_empty() {
        return Err("Add at least one active employee before running payroll.".into());
    }
    let mut att = std::collections::HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT employee_id, paid_days, leave_days FROM attendance WHERE company_id = ?1 AND month = ?2")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, month], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?))
            })
            .map_err(db_err)?;
        for r in rows {
            let (eid, p, l) = r.map_err(db_err)?;
            att.insert(eid, (p, l));
        }
    }
    let mut lines: Vec<ComputedLine> = Vec::new();
    for emp in active {
        let (paid_days, leave_days) = att
            .get(&emp.id)
            .copied()
            .unwrap_or((days as f64, 0.0));
        if paid_days <= 0.0 {
            continue;
        }
        if emp.basic_pay <= 0 {
            return Err(format!(
                "Employee {} - {} has no basic pay. Set basic pay before running payroll.",
                emp.code, emp.name
            ));
        }
        let prorate = paid_days / days as f64;
        let basic_earned = round_paise(emp.basic_pay as f64 * prorate);
        let mut items = Vec::new();
        let mut gross = 0i64;
        for h in &earnings {
            let amount = if h.calc_type == "percent" {
                round_paise(basic_earned as f64 * h.percent / 100.0)
            } else {
                round_paise(h.amount as f64 * prorate)
            };
            if amount > 0 {
                gross += amount;
                items.push(LineItem {
                    pay_head_id: h.id,
                    pay_head_name: h.name.clone(),
                    kind: "earning".into(),
                    statutory: h.statutory.clone(),
                    amount,
                });
            }
        }
        if gross <= 0 {
            continue;
        }
        let mut total_deductions = 0i64;
        for h in &deductions {
            if h.employer_paid {
                continue;
            }
            let amount = if h.calc_type == "percent" {
                let base = if h.percent_of == "gross" { gross } else { basic_earned };
                round_paise(base as f64 * h.percent / 100.0)
            } else {
                h.amount
            };
            if amount > 0 {
                total_deductions += amount;
                items.push(LineItem {
                    pay_head_id: h.id,
                    pay_head_name: h.name.clone(),
                    kind: "deduction".into(),
                    statutory: h.statutory.clone(),
                    amount,
                });
            }
        }
        // Employer contributions (PF/ESI) are an extra cost and do not
        // reduce the employee's net pay.
        for h in &deductions {
            if !h.employer_paid {
                continue;
            }
            let amount = if h.calc_type == "percent" {
                let base = if h.percent_of == "gross" { gross } else { basic_earned };
                round_paise(base as f64 * h.percent / 100.0)
            } else {
                round_paise(h.amount as f64 * prorate)
            };
            if amount > 0 {
                items.push(LineItem {
                    pay_head_id: h.id,
                    pay_head_name: h.name.clone(),
                    kind: "employer".into(),
                    statutory: h.statutory.clone(),
                    amount,
                });
            }
        }
        if total_deductions > gross {
            return Err(format!(
                "Deductions for {} - {} exceed gross earnings. Reduce deduction pay heads or attendance.",
                emp.code, emp.name
            ));
        }
        let net = gross - total_deductions;
        lines.push(ComputedLine {
            employee_id: emp.id,
            paid_days,
            leave_days,
            basic_pay: emp.basic_pay,
            gross,
            deductions: total_deductions,
            net,
            items,
        });
    }
    if lines.is_empty() {
        return Err("No salary is due for this month. Check attendance, employees and pay heads.".into());
    }
    let total_gross: i64 = lines.iter().map(|l| l.gross).sum();
    let total_deductions: i64 = lines.iter().map(|l| l.deductions).sum();
    let total_net: i64 = lines.iter().map(|l| l.net).sum();

    let tx = conn.transaction().map_err(db_err)?;
    // Ledger totals per pay head.
    let mut head_totals: std::collections::BTreeMap<i64, i64> = std::collections::BTreeMap::new();
    for line in &lines {
        for it in &line.items {
            *head_totals.entry(it.pay_head_id).or_insert(0) += it.amount;
        }
    }
    let mut ledger_entries: Vec<(i64, i64)> = Vec::new();
    for h in &heads {
        let Some(total) = head_totals.get(&h.id).copied() else {
            continue;
        };
        if total <= 0 {
            continue;
        }
        if h.employer_paid {
            let exp = ensure_ledger(
                &tx,
                company_id,
                "indirect_expenses",
                &format!("Employer {} Expense", h.name),
            )?;
            let liab = ensure_ledger(
                &tx,
                company_id,
                "current_liabilities",
                &format!("{} Payable", h.name),
            )?;
            tx.execute(
                "UPDATE pay_heads SET ledger_id = ?1 WHERE id = ?2",
                params![liab, h.id],
            )
            .map_err(db_err)?;
            ledger_entries.push((exp, total));
            ledger_entries.push((liab, -total));
            continue;
        }
        let (group_key, ledger_name, signed) = if h.kind == "earning" {
            (
                "indirect_expenses",
                format!("Salary - {}", h.name),
                total,
            )
        } else {
            (
                "current_liabilities",
                format!("{} Payable", h.name),
                -total,
            )
        };
        let lid = ensure_ledger(&tx, company_id, group_key, &ledger_name)?;
        tx.execute(
            "UPDATE pay_heads SET ledger_id = ?1 WHERE id = ?2",
            params![lid, h.id],
        )
        .map_err(db_err)?;
        ledger_entries.push((lid, signed));
    }
    let net_ledger = ensure_ledger(&tx, company_id, "current_liabilities", "Salary Payable")?;
    ledger_entries.push((net_ledger, -total_net));
    let balance: i64 = ledger_entries.iter().map(|(_, a)| *a).sum();
    if balance != 0 {
        return Err("Payroll voucher does not balance. Nothing was saved.".into());
    }
    let voucher_no: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(voucher_no), 0) + 1 FROM vouchers WHERE company_id = ?1 AND voucher_type = 'payroll'",
            params![company_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let narration = format!("Payroll for {} ({} employees)", month, lines.len());
    tx.execute(
        "INSERT INTO vouchers (company_id, voucher_type, voucher_no, date, narration) VALUES (?1, 'payroll', ?2, ?3, ?4)",
        params![company_id, voucher_no, last, narration],
    )
    .map_err(db_err)?;
    let voucher_id = tx.last_insert_rowid();
    for (i, (lid, amount)) in ledger_entries.iter().enumerate() {
        tx.execute(
            "INSERT INTO voucher_entries (voucher_id, ledger_id, amount, position) VALUES (?1, ?2, ?3, ?4)",
            params![voucher_id, lid, amount, i as i64],
        )
        .map_err(db_err)?;
    }
    tx.execute(
        "INSERT INTO payroll_runs (company_id, month, voucher_id) VALUES (?1, ?2, ?3)",
        params![company_id, month, voucher_id],
    )
    .map_err(db_err)?;
    let run_id = tx.last_insert_rowid();
    for line in &lines {
        tx.execute(
            "INSERT INTO payroll_lines (payroll_run_id, employee_id, paid_days, leave_days, basic_pay, gross_earnings, total_deductions, net_pay)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                run_id,
                line.employee_id,
                line.paid_days,
                line.leave_days,
                line.basic_pay,
                line.gross,
                line.deductions,
                line.net
            ],
        )
        .map_err(db_err)?;
        let line_id = tx.last_insert_rowid();
        for it in &line.items {
            tx.execute(
                "INSERT INTO payroll_line_items (payroll_line_id, pay_head_id, pay_head_name, kind, statutory, amount)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    line_id,
                    it.pay_head_id,
                    it.pay_head_name,
                    it.kind,
                    it.statutory,
                    it.amount
                ],
            )
            .map_err(db_err)?;
        }
    }
    audit(
        &tx,
        company_id,
        "create",
        "payroll",
        Some(run_id),
        &format!("Payroll for {} ({} employees), voucher #{}", month, lines.len(), voucher_no),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(PayrollRunResult {
        month: month.to_string(),
        voucher_id,
        voucher_no,
        date: last,
        employee_count: lines.len() as i64,
        gross: total_gross,
        deductions: total_deductions,
        net: total_net,
    })
}

pub fn payroll_month_view(conn: &Connection, company_id: i64, month: &str) -> Result<PayrollMonthView, String> {
    core::get_company(conn, company_id)?;
    let (_first, last, _days) = month_bounds(conn, month)?;
    let run: Option<(i64, i64, i64, String)> = conn
        .query_row(
            "SELECT r.id, r.voucher_id, v.voucher_no, v.date
             FROM payroll_runs r JOIN vouchers v ON v.id = r.voucher_id
             WHERE r.company_id = ?1 AND r.month = ?2",
            params![company_id, month],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(db_err)?;
    let Some((run_id, voucher_id, voucher_no, date)) = run else {
        return Ok(PayrollMonthView {
            month: month.to_string(),
            posted: false,
            voucher_id: None,
            voucher_no: None,
            date: last,
            lines: Vec::new(),
            total_gross: 0,
            total_deductions: 0,
            total_net: 0,
        });
    };
    let mut stmt = conn
        .prepare(
            "SELECT l.employee_id, e.code, e.name, l.paid_days, l.leave_days, l.basic_pay,
                    l.gross_earnings, l.total_deductions, l.net_pay
             FROM payroll_lines l JOIN employees e ON e.id = l.employee_id
             WHERE l.payroll_run_id = ?1 ORDER BY e.code COLLATE NOCASE, e.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![run_id], |r| {
            Ok(PayrollLineView {
                employee_id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                paid_days: r.get(3)?,
                leave_days: r.get(4)?,
                basic_pay: r.get(5)?,
                gross_earnings: r.get(6)?,
                total_deductions: r.get(7)?,
                net_pay: r.get(8)?,
            })
        })
        .map_err(db_err)?;
    let mut lines = Vec::new();
    for r in rows {
        lines.push(r.map_err(db_err)?);
    }
    let total_gross = lines.iter().map(|l| l.gross_earnings).sum();
    let total_deductions = lines.iter().map(|l| l.total_deductions).sum();
    let total_net = lines.iter().map(|l| l.net_pay).sum();
    Ok(PayrollMonthView {
        month: month.to_string(),
        posted: true,
        voucher_id: Some(voucher_id),
        voucher_no: Some(voucher_no),
        date,
        lines,
        total_gross,
        total_deductions,
        total_net,
    })
}

pub fn payslip(conn: &Connection, company_id: i64, employee_id: i64, month: &str) -> Result<Payslip, String> {
    let company = core::get_company(conn, company_id)?;
    let (_first, _last, days) = month_bounds(conn, month)?;
    let emp = get_employee(conn, employee_id)?;
    if emp.company_id != company_id {
        return Err("Employee does not belong to this company.".into());
    }
    let run: Option<i64> = conn
        .query_row(
            "SELECT id FROM payroll_runs WHERE company_id = ?1 AND month = ?2",
            params![company_id, month],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    let run_id = run.ok_or_else(|| format!("Payroll for {} is not posted.", month))?;
    let line: Option<(i64, f64, f64, i64, i64, i64)> = conn
        .query_row(
            "SELECT id, paid_days, leave_days, gross_earnings, total_deductions, net_pay
             FROM payroll_lines WHERE payroll_run_id = ?1 AND employee_id = ?2",
            params![run_id, employee_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (line_id, paid_days, leave_days, gross, total_deductions, net) =
        line.ok_or_else(|| "No payroll line for this employee in this month.".to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT pay_head_name, kind, statutory, amount FROM payroll_line_items
             WHERE payroll_line_id = ?1 ORDER BY CASE kind WHEN 'earning' THEN 0 ELSE 1 END, id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![line_id], |r| {
            Ok(PayslipItem {
                name: r.get(0)?,
                kind: r.get(1)?,
                statutory: r.get(2)?,
                amount: r.get(3)?,
            })
        })
        .map_err(db_err)?;
    let mut earnings = Vec::new();
    let mut deductions = Vec::new();
    let mut employer = Vec::new();
    for r in rows {
        let it = r.map_err(db_err)?;
        if it.kind == "earning" {
            earnings.push(it);
        } else if it.kind == "employer" {
            employer.push(it);
        } else {
            deductions.push(it);
        }
    }
    let fy_start_month = company.books_from.get(0..7).unwrap_or("").to_string();
    let (ytd_gross, ytd_deductions, ytd_net): (i64, i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(l.gross_earnings), 0), COALESCE(SUM(l.total_deductions), 0), COALESCE(SUM(l.net_pay), 0)
             FROM payroll_lines l JOIN payroll_runs r ON r.id = l.payroll_run_id
             WHERE l.employee_id = ?1 AND r.company_id = ?2 AND r.month >= ?3 AND r.month <= ?4",
            params![employee_id, company_id, fy_start_month, month],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_err)?;
    Ok(Payslip {
        company_name: company.name,
        company_address: company.address,
        month: month.to_string(),
        employee_id,
        code: emp.code,
        name: emp.name,
        department: emp.department,
        designation: emp.designation,
        doj: emp.doj,
        pan: emp.pan,
        uan: emp.uan,
        esi_no: emp.esi_no,
        bank_name: emp.bank_name,
        bank_account: emp.bank_account,
        bank_ifsc: emp.bank_ifsc,
        paid_days,
        leave_days,
        days_in_month: days,
        earnings,
        deductions,
        employer,
        gross,
        total_deductions,
        net,
        ytd_gross,
        ytd_deductions,
        ytd_net,
    })
}

// ---------------- Reports ----------------

pub fn salary_register(
    conn: &Connection,
    company_id: i64,
    from_month: &str,
    to_month: &str,
) -> Result<SalaryRegister, String> {
    core::get_company(conn, company_id)?;
    validate_month_range(from_month, to_month)?;
    let mut stmt = conn
        .prepare(
            "SELECT r.month, e.code, e.name, l.paid_days, l.leave_days, l.gross_earnings, l.total_deductions, l.net_pay
             FROM payroll_lines l
             JOIN payroll_runs r ON r.id = l.payroll_run_id
             JOIN employees e ON e.id = l.employee_id
             WHERE r.company_id = ?1 AND r.month >= ?2 AND r.month <= ?3
             ORDER BY r.month ASC, e.code COLLATE NOCASE ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, from_month, to_month], |r| {
            Ok(SalaryRegisterRow {
                month: r.get(0)?,
                employee_code: r.get(1)?,
                employee_name: r.get(2)?,
                paid_days: r.get(3)?,
                leave_days: r.get(4)?,
                gross: r.get(5)?,
                deductions: r.get(6)?,
                net: r.get(7)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    let total_gross = out.iter().map(|r| r.gross).sum();
    let total_deductions = out.iter().map(|r| r.deductions).sum();
    let total_net = out.iter().map(|r| r.net).sum();
    Ok(SalaryRegister {
        from_month: from_month.to_string(),
        to_month: to_month.to_string(),
        rows: out,
        total_gross,
        total_deductions,
        total_net,
    })
}

pub fn pay_head_breakup(conn: &Connection, company_id: i64, month: &str) -> Result<PayHeadBreakup, String> {
    core::get_company(conn, company_id)?;
    validate_month(month)?;
    let mut stmt = conn
        .prepare(
            "SELECT i.pay_head_id, MIN(i.pay_head_name), MIN(i.kind), MIN(i.statutory), SUM(i.amount)
             FROM payroll_line_items i
             JOIN payroll_lines l ON l.id = i.payroll_line_id
             JOIN payroll_runs r ON r.id = l.payroll_run_id
             WHERE r.company_id = ?1 AND r.month = ?2
             GROUP BY i.pay_head_id
             ORDER BY MIN(i.kind) DESC, i.pay_head_id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, month], |r| {
            Ok(PayHeadBreakupRow {
                pay_head_id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                statutory: r.get(3)?,
                amount: r.get(4)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    let total = out.iter().map(|r| r.amount).sum();
    Ok(PayHeadBreakup {
        month: month.to_string(),
        rows: out,
        total,
    })
}

pub fn employee_ledger(
    conn: &Connection,
    company_id: i64,
    employee_id: i64,
    from_month: &str,
    to_month: &str,
) -> Result<EmployeeLedger, String> {
    let emp = get_employee(conn, employee_id)?;
    if emp.company_id != company_id {
        return Err("Employee does not belong to this company.".into());
    }
    validate_month_range(from_month, to_month)?;
    let mut stmt = conn
        .prepare(
            "SELECT r.month, l.paid_days, l.leave_days, l.gross_earnings, l.total_deductions, l.net_pay
             FROM payroll_lines l JOIN payroll_runs r ON r.id = l.payroll_run_id
             WHERE r.company_id = ?1 AND l.employee_id = ?2 AND r.month >= ?3 AND r.month <= ?4
             ORDER BY r.month ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, employee_id, from_month, to_month], |r| {
            Ok(EmployeeLedgerRow {
                month: r.get(0)?,
                paid_days: r.get(1)?,
                leave_days: r.get(2)?,
                gross: r.get(3)?,
                deductions: r.get(4)?,
                net: r.get(5)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    let total_gross = out.iter().map(|r| r.gross).sum();
    let total_deductions = out.iter().map(|r| r.deductions).sum();
    let total_net = out.iter().map(|r| r.net).sum();
    Ok(EmployeeLedger {
        employee_id,
        code: emp.code,
        name: emp.name,
        rows: out,
        total_gross,
        total_deductions,
        total_net,
    })
}

pub fn statutory_report(
    conn: &Connection,
    company_id: i64,
    kind: &str,
    from_month: &str,
    to_month: &str,
) -> Result<StatutoryReport, String> {
    core::get_company(conn, company_id)?;
    let kind = kind.trim().to_lowercase();
    if !matches!(kind.as_str(), "pf" | "esi" | "tds") {
        return Err("Statutory kind must be 'pf', 'esi' or 'tds'.".into());
    }
    validate_month_range(from_month, to_month)?;
    let mut stmt = conn
        .prepare(
            "SELECT r.month, e.code, e.name, e.pan, e.uan, e.esi_no, l.paid_days, SUM(i.amount)
             FROM payroll_line_items i
             JOIN payroll_lines l ON l.id = i.payroll_line_id
             JOIN payroll_runs r ON r.id = l.payroll_run_id
             JOIN employees e ON e.id = l.employee_id
             WHERE r.company_id = ?1 AND i.statutory = ?2 AND i.kind <> 'employer' AND r.month >= ?3 AND r.month <= ?4
             GROUP BY r.month, e.id
             ORDER BY r.month ASC, e.code COLLATE NOCASE ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, kind, from_month, to_month], |r| {
            Ok(StatutoryRow {
                month: r.get(0)?,
                employee_code: r.get(1)?,
                employee_name: r.get(2)?,
                pan: r.get(3)?,
                uan: r.get(4)?,
                esi_no: r.get(5)?,
                paid_days: r.get(6)?,
                amount: r.get(7)?,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    let mut totals: Vec<StatutoryMonthTotal> = Vec::new();
    for row in &out {
        if let Some(last) = totals.last_mut() {
            if last.month == row.month {
                last.employee_count += 1;
                last.amount += row.amount;
                continue;
            }
        }
        totals.push(StatutoryMonthTotal {
            month: row.month.clone(),
            employee_count: 1,
            amount: row.amount,
        });
    }
    Ok(StatutoryReport {
        kind,
        rows: out,
        totals,
    })
}
