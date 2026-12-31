use crate::auth;
use crate::core;
use crate::models::*;
use crate::payroll;
use crate::reports;
use rusqlite::Connection;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

pub struct Session {
    pub user: SessionUser,
    pub last_active: Instant,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub session: Mutex<Option<Session>>,
}

impl AppState {
    pub fn new(conn: Connection) -> Self {
        AppState {
            db: Mutex::new(conn),
            session: Mutex::new(None),
        }
    }
}

fn lock<'a>(state: &'a State<AppState>) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state.db.lock().map_err(|e| e.to_string())
}

/// Check the session, the idle limit and the role permission. Returns the user.
fn idle_limit_minutes(state: &State<AppState>) -> i64 {
    state
        .db
        .lock()
        .ok()
        .and_then(|conn| auth::idle_minutes(&conn).ok())
        .unwrap_or(auth::DEFAULT_IDLE_MINUTES)
}

fn require_session(state: &State<AppState>, perm: &str) -> Result<SessionUser, String> {
    let idle_minutes = idle_limit_minutes(state);
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    let expired = match guard.as_ref() {
        Some(s) => auth::session_idle(s.last_active, idle_minutes),
        None => true,
    };
    if expired {
        if guard.is_some() {
            *guard = None;
            auth::set_current_user("");
            return Err("The screen was locked after no activity. Sign in again.".into());
        }
        return Err("Sign in to continue.".into());
    }
    let session = guard.as_mut().unwrap();
    if !auth::role_allows(&session.user.role, perm) {
        let role = session.user.role.clone();
        return Err(format!(
            "Your role ({}) is not allowed to do this action.",
            role
        ));
    }
    session.last_active = Instant::now();
    let user = session.user.clone();
    auth::set_current_user(&user.name);
    Ok(user)
}

fn start_session(state: &State<AppState>, user: SessionUser) {
    if let Ok(mut guard) = state.session.lock() {
        *guard = Some(Session {
            user,
            last_active: Instant::now(),
        });
    }
}

// ---------------- Phase 9: sign in, users, updates ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn auth_status(state: State<AppState>) -> Result<AuthStatus, String> {
    let conn = lock(&state)?;
    let needs_setup = !auth::has_users(&conn)?;
    let idle_minutes = auth::idle_minutes(&conn)?;
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    let session = match guard.as_ref() {
        Some(s) if !auth::session_idle(s.last_active, idle_minutes) => Some(s.user.clone()),
        Some(_) => {
            *guard = None;
            None
        }
        None => None,
    };
    if let Some(u) = &session {
        auth::set_current_user(&u.name);
    }
    Ok(AuthStatus {
        needs_setup,
        session,
        idle_minutes,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn setup_owner(state: State<AppState>, input: LoginInput) -> Result<SessionUser, String> {
    let mut conn = lock(&state)?;
    let user = auth::setup_owner(&mut conn, &input)?;
    start_session(&state, user.clone());
    Ok(user)
}

#[tauri::command(rename_all = "snake_case")]
pub fn login(state: State<AppState>, input: LoginInput) -> Result<SessionUser, String> {
    let result = {
        let conn = lock(&state)?;
        auth::login(&conn, &input)
    };
    match result {
        Ok(user) => {
            start_session(&state, user.clone());
            Ok(user)
        }
        Err(err) => {
            if err == "Wrong user name or password." {
                std::thread::sleep(std::time::Duration::from_millis(600));
            }
            Err(err)
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn logout(state: State<AppState>) -> Result<(), String> {
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    *guard = None;
    auth::set_current_user("");
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_users(state: State<AppState>) -> Result<Vec<User>, String> {
    require_session(&state, auth::PERM_USERS)?;
    let conn = lock(&state)?;
    auth::list_users(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_user(state: State<AppState>, input: UserInput) -> Result<User, String> {
    require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    auth::create_user(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_user(state: State<AppState>, user_id: i64, input: UpdateUserInput) -> Result<User, String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    if user_id == actor.id && !input.active {
        return Err("You cannot switch off your own account.".into());
    }
    auth::update_user(&mut conn, user_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_user(state: State<AppState>, user_id: i64) -> Result<(), String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    auth::delete_user(&mut conn, user_id, actor.id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn change_password(
    state: State<AppState>,
    old_password: String,
    new_password: String,
) -> Result<(), String> {
    let actor = require_session(&state, auth::PERM_READ)?;
    let mut conn = lock(&state)?;
    auth::change_password(&mut conn, actor.id, &old_password, &new_password)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_app_settings(state: State<AppState>) -> Result<AppSettings, String> {
    require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    auth::app_settings(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_app_settings(
    state: State<AppState>,
    idle_minutes: i64,
    auto_backup_keep: i64,
    auto_backup_hours: i64,
) -> Result<AppSettings, String> {
    require_session(&state, auth::PERM_SETTINGS)?;
    let conn = lock(&state)?;
    auth::set_app_settings(&conn, idle_minutes, auto_backup_keep, auto_backup_hours)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_recovery_code(state: State<AppState>, user_id: i64) -> Result<String, String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    if user_id != actor.id {
        return Err("You can create a recovery code only for your own account.".into());
    }
    let conn = lock(&state)?;
    auth::create_recovery_code(&conn, user_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn recover_password(
    state: State<AppState>,
    name: String,
    code: String,
    new_password: String,
) -> Result<(), String> {
    let mut conn = lock(&state)?;
    auth::recover_password(&mut conn, &name, &code, &new_password)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_update_url(state: State<AppState>, url: String) -> Result<String, String> {
    require_session(&state, auth::PERM_SETTINGS)?;
    let conn = lock(&state)?;
    auth::set_update_url(&conn, &url)
}

#[tauri::command(rename_all = "snake_case")]
pub fn check_updates(state: State<AppState>) -> Result<UpdateInfo, String> {
    require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    auth::update_info(&conn, env!("CARGO_PKG_VERSION"))
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_update_page(state: State<AppState>) -> Result<(), String> {
    require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let url = auth::get_setting(&conn, "update_url")?.unwrap_or_default();
    if url.is_empty() {
        return Err("No update page is set. Ask the owner to set it.".into());
    }
    let url = auth::valid_update_url(&url)?;
    #[cfg(target_os = "linux")]
    let spawned = std::process::Command::new("xdg-open").arg(&url).spawn();
    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn();
    spawned.map_err(|e| format!("Could not open the web browser: {}", e))?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_companies(state: State<AppState>) -> Result<Vec<Company>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_companies(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_company(state: State<AppState>, input: CompanyInput) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_company(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_company(state: State<AppState>, company_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_company(&mut conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_demo_company(state: State<AppState>) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_demo_company(&mut conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_lock_date(state: State<AppState>, company_id: i64, lock_date: String) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_LOCK_DATE)?;
    let mut conn = lock(&state)?;
    core::set_lock_date(&mut conn, company_id, &lock_date)
}

#[tauri::command(rename_all = "snake_case")]
pub fn company_overview(state: State<AppState>, company_id: i64) -> Result<CompanyOverview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::company_overview(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_groups(state: State<AppState>, company_id: i64) -> Result<Vec<Group>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_groups(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_group(state: State<AppState>, input: GroupInput) -> Result<Group, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_group(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_group(state: State<AppState>, group_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_group(&mut conn, group_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_ledgers(state: State<AppState>, company_id: i64) -> Result<Vec<Ledger>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_ledgers(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_ledger(state: State<AppState>, input: LedgerInput) -> Result<Ledger, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_ledger(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_ledger(state: State<AppState>, ledger_id: i64, input: LedgerInput) -> Result<Ledger, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::update_ledger(&mut conn, ledger_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_ledger(state: State<AppState>, ledger_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_ledger(&mut conn, ledger_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_stock_groups(state: State<AppState>, company_id: i64) -> Result<Vec<StockGroup>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_stock_groups(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_stock_group(state: State<AppState>, input: StockGroupInput) -> Result<StockGroup, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_stock_group(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_stock_group(state: State<AppState>, group_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_stock_group(&mut conn, group_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_units(state: State<AppState>, company_id: i64) -> Result<Vec<Unit>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_units(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_unit(state: State<AppState>, input: UnitInput) -> Result<Unit, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_unit(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_unit(state: State<AppState>, unit_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_unit(&mut conn, unit_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_stock_items(state: State<AppState>, company_id: i64) -> Result<Vec<StockItem>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_stock_items(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_stock_item(state: State<AppState>, input: StockItemInput) -> Result<StockItem, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_stock_item(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_stock_item(state: State<AppState>, item_id: i64, input: StockItemInput) -> Result<StockItem, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::update_stock_item(&mut conn, item_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_stock_item(state: State<AppState>, item_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_stock_item(&mut conn, item_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_godowns(state: State<AppState>, company_id: i64) -> Result<Vec<Godown>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_godowns(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_godown(state: State<AppState>, input: GodownInput) -> Result<Godown, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_godown(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_godown(state: State<AppState>, godown_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_godown(&mut conn, godown_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn next_voucher_no(state: State<AppState>, company_id: i64, voucher_type: String) -> Result<i64, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::next_voucher_no(&conn, company_id, &voucher_type)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_voucher(state: State<AppState>, input: VoucherInput) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::create_voucher(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_voucher(state: State<AppState>, voucher_id: i64, input: VoucherInput) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::update_voucher(&mut conn, voucher_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_voucher(state: State<AppState>, voucher_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::delete_voucher(&mut conn, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_voucher(state: State<AppState>, voucher_id: i64) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::get_voucher(&conn, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_invoice_options(
    state: State<AppState>,
    company_id: i64,
    kind: String,
) -> Result<Vec<InvoiceOption>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_invoice_options(&conn, company_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn return_source(
    state: State<AppState>,
    voucher_id: i64,
    exclude_voucher_id: Option<i64>,
) -> Result<ReturnSource, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::return_source(&conn, voucher_id, exclude_voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_bills(
    state: State<AppState>,
    company_id: i64,
    kind: String,
    ledger_id: i64,
) -> Result<Vec<OpenBill>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::open_bills(&conn, company_id, &kind, ledger_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn day_book(state: State<AppState>, company_id: i64, from: String, to: String) -> Result<Vec<VoucherDetail>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::day_book(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn trial_balance(state: State<AppState>, company_id: i64, as_on: String) -> Result<TrialBalance, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::trial_balance(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn profit_and_loss(state: State<AppState>, company_id: i64, from: String, to: String) -> Result<ProfitAndLoss, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::profit_and_loss(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn balance_sheet(state: State<AppState>, company_id: i64, as_on: String) -> Result<BalanceSheet, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::balance_sheet(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_summary(state: State<AppState>, company_id: i64, as_on: String) -> Result<StockSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::stock_summary(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn batch_summary(state: State<AppState>, company_id: i64, as_on: String) -> Result<BatchSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::batch_summary(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_reorder(state: State<AppState>, company_id: i64, as_on: String) -> Result<StockReorder, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::stock_reorder(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn ledger_report(
    state: State<AppState>,
    company_id: i64,
    ledger_id: i64,
    from: String,
    to: String,
) -> Result<LedgerReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::ledger_report(&conn, company_id, ledger_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_audit(
    state: State<AppState>,
    company_id: i64,
    limit: i64,
    user_name: Option<String>,
    from: Option<String>,
    to: Option<String>,
) -> Result<Vec<AuditRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_audit(
        &conn,
        company_id,
        limit,
        user_name.as_deref(),
        from.as_deref(),
        to.as_deref(),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn gst_summary(state: State<AppState>, company_id: i64, from: String, to: String) -> Result<GstSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gst_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gst_register(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
    kind: String,
) -> Result<GstRegister, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gst_register(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn outstanding(
    state: State<AppState>,
    company_id: i64,
    as_on: String,
    kind: String,
) -> Result<OutstandingReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::outstanding(&conn, company_id, &as_on, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn post_interest(
    state: State<AppState>,
    company_id: i64,
    as_on: String,
    kind: String,
) -> Result<InterestPostingResult, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::post_interest(&mut conn, company_id, &kind, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn sale_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
    voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::sale_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn voucher_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
    voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::voucher_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn purchase_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::purchase_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn inbound_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::inbound_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn return_expired_batches(
    state: State<AppState>,
    company_id: i64,
    vtype: String,
    date: String,
    items: Vec<ItemInput>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::return_expired_batches(&conn, company_id, &vtype, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_journal_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::stock_journal_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn manufacturing_expired_batches(
    state: State<AppState>,
    company_id: i64,
    date: String,
    items: Vec<ItemInput>,
    voucher_id: Option<i64>,
) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::manufacturing_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn hsn_summary(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
    kind: String,
) -> Result<HsnSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::hsn_summary(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn bank_reconciliation(
    state: State<AppState>,
    company_id: i64,
    ledger_id: i64,
    as_on: String,
) -> Result<BankReconReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::bank_reconciliation(&conn, company_id, ledger_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_bank_reconciled(
    state: State<AppState>,
    entry_id: i64,
    reconciled: bool,
    cleared_date: String,
) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::set_bank_reconciled(&mut conn, entry_id, reconciled, &cleared_date)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_voucher_prefixes(
    state: State<AppState>,
    company_id: i64,
) -> Result<Vec<VoucherPrefix>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_voucher_prefixes(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_voucher_prefix(
    state: State<AppState>,
    company_id: i64,
    voucher_type: String,
    prefix: String,
) -> Result<VoucherPrefix, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::set_voucher_prefix(&mut conn, company_id, &voucher_type, &prefix)
}

#[tauri::command(rename_all = "snake_case")]
pub fn party_statement(
    state: State<AppState>,
    company_id: i64,
    ledger_id: i64,
    from: String,
    to: String,
) -> Result<PartyStatement, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::party_statement(&conn, company_id, ledger_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn outstanding_summary(
    state: State<AppState>,
    company_id: i64,
    as_on: String,
    kind: String,
) -> Result<OutstandingSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::outstanding_summary(&conn, company_id, &as_on, &kind)
}

fn imports_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("imports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_import_files(state: State<AppState>, app: AppHandle) -> Result<ImportFileList, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let dir = imports_dir(&app)?;
    let files = core::list_import_files(&dir)?;
    Ok(ImportFileList {
        dir: dir.to_string_lossy().to_string(),
        files,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn preview_import_csv(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
    kind: String,
    file_name: String,
    update_existing: bool,
) -> Result<ImportPreview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::preview_import(&conn, &dir, company_id, &kind, &file_name, update_existing)
}

#[tauri::command(rename_all = "snake_case")]
pub fn import_csv(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
    kind: String,
    file_name: String,
    update_existing: bool,
) -> Result<ImportResult, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::import_masters(&mut conn, &dir, company_id, &kind, &file_name, update_existing)
}

#[tauri::command(rename_all = "snake_case")]
pub fn preview_bank_statement(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
    ledger_id: i64,
    file_name: String,
) -> Result<BankStatementPreview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::preview_bank_statement(&conn, &dir, company_id, ledger_id, &file_name)
}

#[tauri::command(rename_all = "snake_case")]
pub fn apply_bank_statement(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
    ledger_id: i64,
    file_name: String,
    manual_matches: Option<Vec<crate::models::BankStatementManualMatch>>,
) -> Result<BankStatementResult, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::apply_bank_statement(
        &mut conn,
        &dir,
        company_id,
        ledger_id,
        &file_name,
        manual_matches.as_deref().unwrap_or(&[]),
    )
}

fn exports_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_csv(
    app: AppHandle,
    state: State<AppState>,
    file_stem: String,
    header: Vec<String>,
    rows: Vec<Vec<String>>,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let dir = exports_dir(&app)?;
    core::export_csv(&conn, &dir, &file_stem, &header, &rows)
}

fn backups_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::db::secure_dir(&dir);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if entry.path().is_file() {
                crate::db::secure_file(&entry.path());
            }
        }
    }
    Ok(dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn backup_database(app: AppHandle, state: State<AppState>) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_BACKUP)?;
    let conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::export_backup(&conn, &dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn scheduled_backup(app: AppHandle, state: State<AppState>) -> Result<Option<String>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let hours = auth::auto_backup_hours(&conn)?;
    if hours <= 0 {
        return Ok(None);
    }
    let dir = backups_dir(&app)?;
    let keep = auth::auto_backup_keep(&conn)
        .map(|k| k.max(1) as usize)
        .unwrap_or(core::AUTO_BACKUP_KEEP);
    core::scheduled_backup(&conn, &dir, keep, hours)
}

#[tauri::command(rename_all = "snake_case")]
pub fn backup_database_encrypted(
    app: AppHandle,
    state: State<AppState>,
    passphrase: String,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_BACKUP)?;
    let conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::encrypted_backup(&conn, &dir, &passphrase)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_backups(state: State<AppState>, app: AppHandle) -> Result<Vec<BackupInfo>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let dir = backups_dir(&app)?;
    core::list_backups(&dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn restore_backup(
    app: AppHandle,
    state: State<AppState>,
    name: String,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_RESTORE)?;
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.ends_with(".db")
    {
        return Err("Invalid backup file name.".into());
    }
    let dir = backups_dir(&app)?;
    let path = dir.join(name);
    if !path.is_file() {
        return Err("Backup file not found.".into());
    }
    let mut conn = lock(&state)?;
    core::restore_backup(&mut conn, &path, &dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn restore_encrypted_backup(
    app: AppHandle,
    state: State<AppState>,
    name: String,
    passphrase: String,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_RESTORE)?;
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.ends_with(".zcb")
    {
        return Err("Invalid backup file name.".into());
    }
    let dir = backups_dir(&app)?;
    let path = dir.join(name);
    if !path.is_file() {
        return Err("Backup file not found.".into());
    }
    let mut conn = lock(&state)?;
    core::restore_encrypted_backup(&mut conn, &path, &dir, &passphrase)
}

#[tauri::command(rename_all = "snake_case")]
pub fn verify_database(state: State<AppState>) -> Result<DbHealth, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::verify_database(&conn)
}


// ---------------- Phase 6 commands ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn set_cost_centres_enabled(
    state: State<AppState>,
    company_id: i64,
    enabled: bool,
) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::set_cost_centres_enabled(&mut conn, company_id, enabled)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_cost_categories(state: State<AppState>, company_id: i64) -> Result<Vec<CostCategory>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_cost_categories(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_cost_category(
    state: State<AppState>,
    input: CostCategoryInput,
) -> Result<CostCategory, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_cost_category(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_cost_category(state: State<AppState>, category_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_cost_category(&mut conn, category_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_cost_centres(state: State<AppState>, company_id: i64) -> Result<Vec<CostCentre>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_cost_centres(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_cost_centre(
    state: State<AppState>,
    input: CostCentreInput,
) -> Result<CostCentre, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_cost_centre(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_cost_centre(state: State<AppState>, centre_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_cost_centre(&mut conn, centre_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_bom(
    state: State<AppState>,
    company_id: i64,
    parent_item_id: i64,
) -> Result<BomView, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::get_bom(&conn, company_id, parent_item_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_bom(state: State<AppState>, input: BomSaveInput) -> Result<BomView, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::save_bom(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_order_options(
    state: State<AppState>,
    company_id: i64,
    kind: String,
) -> Result<Vec<OrderOption>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_order_options(&conn, company_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn order_book(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
    kind: String,
) -> Result<OrderBook, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::order_book(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cost_centre_summary(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
) -> Result<CostCentreSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::cost_centre_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cost_centre_allocation(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
    cost_centre_id: Option<i64>,
) -> Result<CostCentreAllocation, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::cost_centre_allocation(&conn, company_id, &from, &to, cost_centre_id)
}

// ---------------- Phase 7 commands ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn list_financial_years(
    state: State<AppState>,
    company_id: i64,
) -> Result<Vec<FinancialYear>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_financial_years(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn close_financial_year(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
) -> Result<CloseYearResult, String> {
    let _user = require_session(&state, auth::PERM_YEAR_CLOSE)?;
    let mut conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::close_financial_year(&mut conn, &dir, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gstr1_working_file(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
) -> Result<Gstr1Report, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gstr1_working_file(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_gstr1_json(
    app: AppHandle,
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let report = reports::gstr1_working_file(&conn, company_id, &from, &to)?;
    let json = reports::gstr1_json(&report);
    let dir = exports_dir(&app)?;
    core::export_json(&conn, &dir, "gstr1-working-file", &json)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gstr3b_summary(
    state: State<AppState>,
    company_id: i64,
    from: String,
    to: String,
) -> Result<Gstr3bSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gstr3b_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn einvoice_file(
    state: State<AppState>,
    company_id: i64,
    voucher_id: i64,
    kind: String,
) -> Result<EInvoiceFile, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::einvoice_file(&conn, company_id, voucher_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn exception_report(
    state: State<AppState>,
    company_id: i64,
    as_on: String,
) -> Result<ExceptionReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::exception_report(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn health_check(
    state: State<AppState>,
    company_id: i64,
    as_on: String,
) -> Result<HealthCheckReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::health_check(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_json(
    app: AppHandle,
    state: State<AppState>,
    file_stem: String,
    content: String,
) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let dir = exports_dir(&app)?;
    core::export_json(&conn, &dir, &file_stem, &content)
}


// ---------------- Phase 8: Payroll ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn list_pay_heads(state: State<AppState>, company_id: i64) -> Result<Vec<PayHead>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::list_pay_heads(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_pay_head(state: State<AppState>, input: PayHeadInput) -> Result<PayHead, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::create_pay_head(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_pay_head(
    state: State<AppState>,
    pay_head_id: i64,
    input: PayHeadInput,
) -> Result<PayHead, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::update_pay_head(&mut conn, pay_head_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_pay_head(state: State<AppState>, pay_head_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::delete_pay_head(&mut conn, pay_head_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_employees(state: State<AppState>, company_id: i64) -> Result<Vec<Employee>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::list_employees(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_employee(state: State<AppState>, input: EmployeeInput) -> Result<Employee, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::create_employee(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_employee(
    state: State<AppState>,
    employee_id: i64,
    input: EmployeeInput,
) -> Result<Employee, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::update_employee(&mut conn, employee_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_employee(state: State<AppState>, employee_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::delete_employee(&mut conn, employee_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_attendance(
    state: State<AppState>,
    company_id: i64,
    month: String,
) -> Result<Vec<AttendanceRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::get_attendance(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_attendance(
    state: State<AppState>,
    input: AttendanceSaveInput,
) -> Result<Vec<AttendanceRow>, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::save_attendance(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn run_payroll(state: State<AppState>, company_id: i64, month: String) -> Result<PayrollRunResult, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    payroll::run_payroll(&mut conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn payroll_month_view(
    state: State<AppState>,
    company_id: i64,
    month: String,
) -> Result<PayrollMonthView, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::payroll_month_view(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn payslip(
    state: State<AppState>,
    company_id: i64,
    employee_id: i64,
    month: String,
) -> Result<Payslip, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::payslip(&conn, company_id, employee_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn salary_register(
    state: State<AppState>,
    company_id: i64,
    from_month: String,
    to_month: String,
) -> Result<SalaryRegister, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::salary_register(&conn, company_id, &from_month, &to_month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn pay_head_breakup(
    state: State<AppState>,
    company_id: i64,
    month: String,
) -> Result<PayHeadBreakup, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::pay_head_breakup(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn employee_ledger(
    state: State<AppState>,
    company_id: i64,
    employee_id: i64,
    from_month: String,
    to_month: String,
) -> Result<EmployeeLedger, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::employee_ledger(&conn, company_id, employee_id, &from_month, &to_month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn statutory_report(
    state: State<AppState>,
    company_id: i64,
    kind: String,
    from_month: String,
    to_month: String,
) -> Result<StatutoryReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::statutory_report(&conn, company_id, &kind, &from_month, &to_month)
}
