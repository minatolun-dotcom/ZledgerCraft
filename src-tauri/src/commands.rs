use crate::auth;
use crate::core;
use crate::models::*;
use crate::payroll;
use crate::reports;
use rusqlite::Connection;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

/// The desktop window signs in with this fixed token. Each LAN client has its own.
pub const LOCAL_TOKEN: &str = "local";

thread_local! {
    static REQUEST_TOKEN: RefCell<Option<String>> = const { RefCell::new(None) };
    static REQUEST_CLIENT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Run `f` with a session token for the current thread.
pub fn with_token<T>(token: &str, f: impl FnOnce() -> T) -> T {
    with_request(token, "", f)
}

/// Run `f` with a session token and a client address for the current thread.
pub fn with_request<T>(token: &str, client: &str, f: impl FnOnce() -> T) -> T {
    REQUEST_TOKEN.with(|t| *t.borrow_mut() = Some(token.to_string()));
    REQUEST_CLIENT.with(|c| *c.borrow_mut() = Some(client.to_string()));
    let out = f();
    REQUEST_TOKEN.with(|t| *t.borrow_mut() = None);
    REQUEST_CLIENT.with(|c| *c.borrow_mut() = None);
    out
}

pub fn current_client() -> String {
    REQUEST_CLIENT
        .with(|c| c.borrow().clone())
        .unwrap_or_default()
}

pub fn current_token() -> String {
    REQUEST_TOKEN
        .with(|t| t.borrow().clone())
        .unwrap_or_else(|| LOCAL_TOKEN.to_string())
}

pub struct Session {
    pub user: SessionUser,
    pub last_active: Instant,
    pub client: String,
}

/// Running state of the small LAN web server.
pub struct LanHandle {
    pub stop: Option<Arc<AtomicBool>>,
    pub error: String,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub sessions: Mutex<HashMap<String, Session>>,
    pub lan: Mutex<LanHandle>,
    pub login_limit: Mutex<crate::login_limit::LoginLimiter>,
}

impl AppState {
    pub fn new(conn: Connection) -> Self {
        AppState {
            db: Mutex::new(conn),
            sessions: Mutex::new(HashMap::new()),
            login_limit: Mutex::new(crate::login_limit::LoginLimiter::default()),
            lan: Mutex::new(LanHandle {
                stop: None,
                error: String::new(),
            }),
        }
    }
}

fn lock<'a>(state: &'a AppState) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state.db.lock().map_err(|e| e.to_string())
}

/// Check the session, the idle limit and the role permission. Returns the user.
fn idle_limit_minutes(state: &AppState) -> i64 {
    state
        .db
        .lock()
        .ok()
        .and_then(|conn| auth::idle_minutes(&conn).ok())
        .unwrap_or(auth::DEFAULT_IDLE_MINUTES)
}

fn require_session(state: &AppState, perm: &str) -> Result<SessionUser, String> {
    let idle_minutes = idle_limit_minutes(state);
    let token = current_token();
    let mut guard = state.sessions.lock().map_err(|e| e.to_string())?;
    let expired = match guard.get(&token) {
        Some(s) => auth::session_idle(s.last_active, idle_minutes),
        None => true,
    };
    if expired {
        if guard.remove(&token).is_some() {
            auth::set_current_user("");
            return Err("The screen was locked after no activity. Sign in again.".into());
        }
        return Err("Sign in to continue.".into());
    }
    let session = guard.get_mut(&token).unwrap();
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

fn start_session(state: &AppState, user: SessionUser) {
    let token = current_token();
    let addr = current_client();
    let client = if token == LOCAL_TOKEN || addr.is_empty() {
        "This computer".to_string()
    } else {
        addr
    };
    if let Ok(mut guard) = state.sessions.lock() {
        guard.insert(
            token,
            Session {
                user,
                last_active: Instant::now(),
                client,
            },
        );
    }
}

// ---------------- Phase 9: sign in, users, updates ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn auth_status(state: State<AppState>) -> Result<AuthStatus, String> {
    auth_status_inner(state.inner())
}

/// Inner body of `auth_status`, shared by the Tauri command and the LAN API.
pub fn auth_status_inner(state: &AppState) -> Result<AuthStatus, String> {
    let conn = lock(&state)?;
    let needs_setup = !auth::has_users(&conn)?;
    let idle_minutes = auth::idle_minutes(&conn)?;
    let token = current_token();
    let mut guard = state.sessions.lock().map_err(|e| e.to_string())?;
    let session = match guard.get(&token) {
        Some(s) if !auth::session_idle(s.last_active, idle_minutes) => Some(s.user.clone()),
        Some(_) => {
            guard.remove(&token);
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
    setup_owner_inner(state.inner(), input)
}

/// Inner body of `setup_owner`, shared by the Tauri command and the LAN API.
pub fn setup_owner_inner(state: &AppState, input: LoginInput) -> Result<SessionUser, String> {
    let mut conn = lock(&state)?;
    let user = auth::setup_owner(&mut conn, &input)?;
    start_session(&state, user.clone());
    Ok(user)
}

#[tauri::command(rename_all = "snake_case")]
pub fn login(state: State<AppState>, input: LoginInput) -> Result<SessionUser, String> {
    login_inner(state.inner(), input)
}

/// Inner body of `login`, shared by the Tauri command and the LAN API.
pub fn login_inner(state: &AppState, input: LoginInput) -> Result<SessionUser, String> {
    let name = input.name.trim().to_string();
    if !name.is_empty() {
        let mut limiter = state.login_limit.lock().map_err(|e| e.to_string())?;
        limiter.check(&name, std::time::Instant::now())?;
    }
    let result = {
        let conn = lock(&state)?;
        auth::login(&conn, &input)
    };
    match result {
        Ok(user) => {
            if !name.is_empty() {
                if let Ok(mut limiter) = state.login_limit.lock() {
                    limiter.record_ok(&name);
                }
            }
            start_session(&state, user.clone());
            Ok(user)
        }
        Err(err) => {
            if err == "Wrong user name or password." {
                std::thread::sleep(std::time::Duration::from_millis(600));
                if !name.is_empty() {
                    if let Ok(mut limiter) = state.login_limit.lock() {
                        limiter.record_fail(&name, std::time::Instant::now());
                    }
                }
            }
            Err(err)
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn logout(state: State<AppState>) -> Result<(), String> {
    logout_inner(state.inner())
}

/// Inner body of `logout`, shared by the Tauri command and the LAN API.
pub fn logout_inner(state: &AppState) -> Result<(), String> {
    let token = current_token();
    let mut guard = state.sessions.lock().map_err(|e| e.to_string())?;
    guard.remove(&token);
    auth::set_current_user("");
    Ok(())
}

/// Short public id for a session token. The token itself is not shown.
fn client_id(token: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in token.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_lan_clients(state: State<AppState>) -> Result<Vec<LanClient>, String> {
    list_lan_clients_inner(state.inner())
}

/// Inner body of `list_lan_clients`, shared by the Tauri command and the LAN API.
pub fn list_lan_clients_inner(state: &AppState) -> Result<Vec<LanClient>, String> {
    require_session(&state, auth::PERM_USERS)?;
    let idle_minutes = idle_limit_minutes(state);
    let me = current_token();
    let mut guard = state.sessions.lock().map_err(|e| e.to_string())?;
    guard.retain(|_, s| !auth::session_idle(s.last_active, idle_minutes));
    let mut out: Vec<LanClient> = guard
        .iter()
        .map(|(token, s)| LanClient {
            id: client_id(token),
            user: s.user.name.clone(),
            role: s.user.role.clone(),
            client: s.client.clone(),
            last_active_secs: s.last_active.elapsed().as_secs(),
            current: *token == me,
        })
        .collect();
    out.sort_by(|a, b| {
        b.current
            .cmp(&a.current)
            .then_with(|| a.user.to_lowercase().cmp(&b.user.to_lowercase()))
            .then_with(|| a.client.cmp(&b.client))
    });
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub fn sign_out_client(state: State<AppState>, id: String) -> Result<(), String> {
    sign_out_client_inner(state.inner(), id)
}

/// Inner body of `sign_out_client`, shared by the Tauri command and the LAN API.
pub fn sign_out_client_inner(state: &AppState, id: String) -> Result<(), String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    let me = current_token();
    let (user, client) = {
        let mut guard = state.sessions.lock().map_err(|e| e.to_string())?;
        let found = guard.keys().find(|t| client_id(t) == id).cloned();
        match found {
            None => return Err("That client is no longer signed in.".into()),
            Some(t) if t == me => {
                return Err("You cannot sign out this screen from here. Use Lock instead.".into())
            }
            Some(t) => {
                let s = guard.remove(&t).unwrap();
                (s.user.name, s.client)
            }
        }
    };
    let conn = lock(&state)?;
    auth::log_event(
        &conn,
        &actor.name,
        "set",
        "session",
        None,
        &format!("Signed out {} on {}", user, client),
    )?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_users(state: State<AppState>) -> Result<Vec<User>, String> {
    list_users_inner(state.inner())
}

/// Inner body of `list_users`, shared by the Tauri command and the LAN API.
pub fn list_users_inner(state: &AppState) -> Result<Vec<User>, String> {
    require_session(&state, auth::PERM_USERS)?;
    let conn = lock(&state)?;
    auth::list_users(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_user(state: State<AppState>, input: UserInput) -> Result<User, String> {
    create_user_inner(state.inner(), input)
}

/// Inner body of `create_user`, shared by the Tauri command and the LAN API.
pub fn create_user_inner(state: &AppState, input: UserInput) -> Result<User, String> {
    require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    auth::create_user(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_user(state: State<AppState>, user_id: i64, input: UpdateUserInput) -> Result<User, String> {
    update_user_inner(state.inner(), user_id, input)
}

/// Inner body of `update_user`, shared by the Tauri command and the LAN API.
pub fn update_user_inner(state: &AppState, user_id: i64, input: UpdateUserInput) -> Result<User, String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    if user_id == actor.id && !input.active {
        return Err("You cannot switch off your own account.".into());
    }
    auth::update_user(&mut conn, user_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_user(state: State<AppState>, user_id: i64) -> Result<(), String> {
    delete_user_inner(state.inner(), user_id)
}

/// Inner body of `delete_user`, shared by the Tauri command and the LAN API.
pub fn delete_user_inner(state: &AppState, user_id: i64) -> Result<(), String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    let mut conn = lock(&state)?;
    auth::delete_user(&mut conn, user_id, actor.id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn change_password( state: State<AppState>, old_password: String, new_password: String, ) -> Result<(), String> {
    change_password_inner(state.inner(), old_password, new_password)
}

/// Inner body of `change_password`, shared by the Tauri command and the LAN API.
pub fn change_password_inner(state: &AppState, old_password: String, new_password: String) -> Result<(), String> {
    let actor = require_session(&state, auth::PERM_READ)?;
    let mut conn = lock(&state)?;
    auth::change_password(&mut conn, actor.id, &old_password, &new_password)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_app_settings(state: State<AppState>) -> Result<AppSettings, String> {
    get_app_settings_inner(state.inner())
}

/// Inner body of `get_app_settings`, shared by the Tauri command and the LAN API.
pub fn get_app_settings_inner(state: &AppState) -> Result<AppSettings, String> {
    require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    auth::app_settings(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_app_settings( state: State<AppState>, idle_minutes: i64, auto_backup_keep: i64, auto_backup_hours: i64, update_check_on_startup: bool, update_beta_channel: bool, ) -> Result<AppSettings, String> {
    set_app_settings_inner(state.inner(), idle_minutes, auto_backup_keep, auto_backup_hours, update_check_on_startup, update_beta_channel)
}

/// Inner body of `set_app_settings`, shared by the Tauri command and the LAN API.
pub fn set_app_settings_inner(state: &AppState, idle_minutes: i64, auto_backup_keep: i64, auto_backup_hours: i64, update_check_on_startup: bool, update_beta_channel: bool) -> Result<AppSettings, String> {
    require_session(&state, auth::PERM_SETTINGS)?;
    let conn = lock(&state)?;
    auth::set_app_settings(&conn, idle_minutes, auto_backup_keep, auto_backup_hours, update_check_on_startup, update_beta_channel)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_recovery_code(state: State<AppState>, user_id: i64) -> Result<String, String> {
    create_recovery_code_inner(state.inner(), user_id)
}

/// Inner body of `create_recovery_code`, shared by the Tauri command and the LAN API.
pub fn create_recovery_code_inner(state: &AppState, user_id: i64) -> Result<String, String> {
    let actor = require_session(&state, auth::PERM_USERS)?;
    if user_id != actor.id {
        return Err("You can create a recovery code only for your own account.".into());
    }
    let conn = lock(&state)?;
    auth::create_recovery_code(&conn, user_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn recover_password( state: State<AppState>, name: String, code: String, new_password: String, ) -> Result<(), String> {
    recover_password_inner(state.inner(), name, code, new_password)
}

/// Inner body of `recover_password`, shared by the Tauri command and the LAN API.
pub fn recover_password_inner(state: &AppState, name: String, code: String, new_password: String) -> Result<(), String> {
    let mut conn = lock(&state)?;
    auth::recover_password(&mut conn, &name, &code, &new_password)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_updates(state: State<'_, AppState>, online: bool) -> Result<UpdateInfo, String> {
    require_session(&state, auth::PERM_READ)?;
    let beta = {
        let conn = lock(&state)?;
        auth::update_beta_channel(&conn)?
    };
    tauri::async_runtime::spawn_blocking(move || {
        let current = env!("CARGO_PKG_VERSION");
        if online {
            crate::updater::check_remote(current, beta)
        } else {
            Ok(crate::updater::idle_info(current))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inner body of `check_updates`, shared by the Tauri command and the LAN API.
pub fn check_updates_inner(state: &AppState, online: bool) -> Result<UpdateInfo, String> {
    require_session(&state, auth::PERM_READ)?;
    let current = env!("CARGO_PKG_VERSION");
    if online {
        let beta = {
            let conn = lock(&state)?;
            auth::update_beta_channel(&conn)?
        };
        crate::updater::check_remote(current, beta)
    } else {
        Ok(crate::updater::idle_info(current))
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateInstallResult, String> {
    require_session(&state, auth::PERM_SETTINGS)?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let inner_state = worker.state::<AppState>();
        install_update_inner(worker.clone(), inner_state.inner())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inner body of `install_update`, shared by the Tauri command and the LAN API.
pub fn install_update_inner(
    app: AppHandle,
    state: &AppState,
) -> Result<UpdateInstallResult, String> {
    if current_token() != LOCAL_TOKEN {
        return Err(
            "Install the update on the computer that runs the app. Open ZledgerCraft there and try again."
                .into(),
        );
    }
    let actor = require_session(&state, auth::PERM_SETTINGS)?;
    crate::updater::install(&app, state, &actor.name)
}

#[tauri::command(rename_all = "snake_case")]
pub fn rollback_update(state: State<AppState>) -> Result<UpdateInstallResult, String> {
    rollback_update_inner(state.inner())
}

/// Inner body of `rollback_update`, shared by the Tauri command and the LAN API.
pub fn rollback_update_inner(state: &AppState) -> Result<UpdateInstallResult, String> {
    if current_token() != LOCAL_TOKEN {
        return Err(
            "Roll back the update on the computer that runs the app. Open ZledgerCraft there and try again."
                .into(),
        );
    }
    let actor = require_session(&state, auth::PERM_SETTINGS)?;
    crate::updater::rollback(state, &actor.name)
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_update_page(state: State<AppState>) -> Result<(), String> {
    open_update_page_inner(state.inner())
}

/// Inner body of `open_update_page`, shared by the Tauri command and the LAN API.
pub fn open_update_page_inner(state: &AppState) -> Result<(), String> {
    require_session(&state, auth::PERM_READ)?;
    let beta = {
        let conn = lock(&state)?;
        auth::update_beta_channel(&conn)?
    };
    let url = crate::updater::latest_release_page(env!("CARGO_PKG_VERSION"), beta)?;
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
pub fn restart_app(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    require_session(&state, auth::PERM_READ)?;
    if current_token() != LOCAL_TOKEN {
        return Err("Restart the app on the computer that runs it.".into());
    }
    app.restart()
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_companies(state: State<AppState>) -> Result<Vec<Company>, String> {
    list_companies_inner(state.inner())
}

/// Inner body of `list_companies`, shared by the Tauri command and the LAN API.
pub fn list_companies_inner(state: &AppState) -> Result<Vec<Company>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_companies(&conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_company(state: State<AppState>, input: CompanyInput) -> Result<Company, String> {
    create_company_inner(state.inner(), input)
}

/// Inner body of `create_company`, shared by the Tauri command and the LAN API.
pub fn create_company_inner(state: &AppState, input: CompanyInput) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_company(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_company(state: State<AppState>, company_id: i64) -> Result<(), String> {
    delete_company_inner(state.inner(), company_id)
}

/// Inner body of `delete_company`, shared by the Tauri command and the LAN API.
pub fn delete_company_inner(state: &AppState, company_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_company(&mut conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_demo_company(state: State<AppState>) -> Result<Company, String> {
    create_demo_company_inner(state.inner())
}

/// Inner body of `create_demo_company`, shared by the Tauri command and the LAN API.
pub fn create_demo_company_inner(state: &AppState) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_demo_company(&mut conn)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_lock_date(state: State<AppState>, company_id: i64, lock_date: String) -> Result<Company, String> {
    set_lock_date_inner(state.inner(), company_id, lock_date)
}

/// Inner body of `set_lock_date`, shared by the Tauri command and the LAN API.
pub fn set_lock_date_inner(state: &AppState, company_id: i64, lock_date: String) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_LOCK_DATE)?;
    let mut conn = lock(&state)?;
    core::set_lock_date(&mut conn, company_id, &lock_date)
}

#[tauri::command(rename_all = "snake_case")]
pub fn company_overview(state: State<AppState>, company_id: i64) -> Result<CompanyOverview, String> {
    company_overview_inner(state.inner(), company_id)
}

/// Inner body of `company_overview`, shared by the Tauri command and the LAN API.
pub fn company_overview_inner(state: &AppState, company_id: i64) -> Result<CompanyOverview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::company_overview(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_groups(state: State<AppState>, company_id: i64) -> Result<Vec<Group>, String> {
    list_groups_inner(state.inner(), company_id)
}

/// Inner body of `list_groups`, shared by the Tauri command and the LAN API.
pub fn list_groups_inner(state: &AppState, company_id: i64) -> Result<Vec<Group>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_groups(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_group(state: State<AppState>, input: GroupInput) -> Result<Group, String> {
    create_group_inner(state.inner(), input)
}

/// Inner body of `create_group`, shared by the Tauri command and the LAN API.
pub fn create_group_inner(state: &AppState, input: GroupInput) -> Result<Group, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_group(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_group(state: State<AppState>, group_id: i64) -> Result<(), String> {
    delete_group_inner(state.inner(), group_id)
}

/// Inner body of `delete_group`, shared by the Tauri command and the LAN API.
pub fn delete_group_inner(state: &AppState, group_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_group(&mut conn, group_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_ledgers(state: State<AppState>, company_id: i64) -> Result<Vec<Ledger>, String> {
    list_ledgers_inner(state.inner(), company_id)
}

/// Inner body of `list_ledgers`, shared by the Tauri command and the LAN API.
pub fn list_ledgers_inner(state: &AppState, company_id: i64) -> Result<Vec<Ledger>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_ledgers(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_ledger(state: State<AppState>, input: LedgerInput) -> Result<Ledger, String> {
    create_ledger_inner(state.inner(), input)
}

/// Inner body of `create_ledger`, shared by the Tauri command and the LAN API.
pub fn create_ledger_inner(state: &AppState, input: LedgerInput) -> Result<Ledger, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_ledger(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_ledger(state: State<AppState>, ledger_id: i64, input: LedgerInput) -> Result<Ledger, String> {
    update_ledger_inner(state.inner(), ledger_id, input)
}

/// Inner body of `update_ledger`, shared by the Tauri command and the LAN API.
pub fn update_ledger_inner(state: &AppState, ledger_id: i64, input: LedgerInput) -> Result<Ledger, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::update_ledger(&mut conn, ledger_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_ledger(state: State<AppState>, ledger_id: i64) -> Result<(), String> {
    delete_ledger_inner(state.inner(), ledger_id)
}

/// Inner body of `delete_ledger`, shared by the Tauri command and the LAN API.
pub fn delete_ledger_inner(state: &AppState, ledger_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_ledger(&mut conn, ledger_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_stock_groups(state: State<AppState>, company_id: i64) -> Result<Vec<StockGroup>, String> {
    list_stock_groups_inner(state.inner(), company_id)
}

/// Inner body of `list_stock_groups`, shared by the Tauri command and the LAN API.
pub fn list_stock_groups_inner(state: &AppState, company_id: i64) -> Result<Vec<StockGroup>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_stock_groups(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_stock_group(state: State<AppState>, input: StockGroupInput) -> Result<StockGroup, String> {
    create_stock_group_inner(state.inner(), input)
}

/// Inner body of `create_stock_group`, shared by the Tauri command and the LAN API.
pub fn create_stock_group_inner(state: &AppState, input: StockGroupInput) -> Result<StockGroup, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_stock_group(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_stock_group(state: State<AppState>, group_id: i64) -> Result<(), String> {
    delete_stock_group_inner(state.inner(), group_id)
}

/// Inner body of `delete_stock_group`, shared by the Tauri command and the LAN API.
pub fn delete_stock_group_inner(state: &AppState, group_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_stock_group(&mut conn, group_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_units(state: State<AppState>, company_id: i64) -> Result<Vec<Unit>, String> {
    list_units_inner(state.inner(), company_id)
}

/// Inner body of `list_units`, shared by the Tauri command and the LAN API.
pub fn list_units_inner(state: &AppState, company_id: i64) -> Result<Vec<Unit>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_units(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_unit(state: State<AppState>, input: UnitInput) -> Result<Unit, String> {
    create_unit_inner(state.inner(), input)
}

/// Inner body of `create_unit`, shared by the Tauri command and the LAN API.
pub fn create_unit_inner(state: &AppState, input: UnitInput) -> Result<Unit, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_unit(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_unit(state: State<AppState>, unit_id: i64) -> Result<(), String> {
    delete_unit_inner(state.inner(), unit_id)
}

/// Inner body of `delete_unit`, shared by the Tauri command and the LAN API.
pub fn delete_unit_inner(state: &AppState, unit_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_unit(&mut conn, unit_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_stock_items(state: State<AppState>, company_id: i64) -> Result<Vec<StockItem>, String> {
    list_stock_items_inner(state.inner(), company_id)
}

/// Inner body of `list_stock_items`, shared by the Tauri command and the LAN API.
pub fn list_stock_items_inner(state: &AppState, company_id: i64) -> Result<Vec<StockItem>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_stock_items(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_stock_item(state: State<AppState>, input: StockItemInput) -> Result<StockItem, String> {
    create_stock_item_inner(state.inner(), input)
}

/// Inner body of `create_stock_item`, shared by the Tauri command and the LAN API.
pub fn create_stock_item_inner(state: &AppState, input: StockItemInput) -> Result<StockItem, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_stock_item(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_stock_item(state: State<AppState>, item_id: i64, input: StockItemInput) -> Result<StockItem, String> {
    update_stock_item_inner(state.inner(), item_id, input)
}

/// Inner body of `update_stock_item`, shared by the Tauri command and the LAN API.
pub fn update_stock_item_inner(state: &AppState, item_id: i64, input: StockItemInput) -> Result<StockItem, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::update_stock_item(&mut conn, item_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_stock_item(state: State<AppState>, item_id: i64) -> Result<(), String> {
    delete_stock_item_inner(state.inner(), item_id)
}

/// Inner body of `delete_stock_item`, shared by the Tauri command and the LAN API.
pub fn delete_stock_item_inner(state: &AppState, item_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_stock_item(&mut conn, item_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_godowns(state: State<AppState>, company_id: i64) -> Result<Vec<Godown>, String> {
    list_godowns_inner(state.inner(), company_id)
}

/// Inner body of `list_godowns`, shared by the Tauri command and the LAN API.
pub fn list_godowns_inner(state: &AppState, company_id: i64) -> Result<Vec<Godown>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_godowns(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_godown(state: State<AppState>, input: GodownInput) -> Result<Godown, String> {
    create_godown_inner(state.inner(), input)
}

/// Inner body of `create_godown`, shared by the Tauri command and the LAN API.
pub fn create_godown_inner(state: &AppState, input: GodownInput) -> Result<Godown, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_godown(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_godown(state: State<AppState>, godown_id: i64) -> Result<(), String> {
    delete_godown_inner(state.inner(), godown_id)
}

/// Inner body of `delete_godown`, shared by the Tauri command and the LAN API.
pub fn delete_godown_inner(state: &AppState, godown_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_godown(&mut conn, godown_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn next_voucher_no(state: State<AppState>, company_id: i64, voucher_type: String) -> Result<i64, String> {
    next_voucher_no_inner(state.inner(), company_id, voucher_type)
}

/// Inner body of `next_voucher_no`, shared by the Tauri command and the LAN API.
pub fn next_voucher_no_inner(state: &AppState, company_id: i64, voucher_type: String) -> Result<i64, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::next_voucher_no(&conn, company_id, &voucher_type)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_voucher(state: State<AppState>, input: VoucherInput) -> Result<VoucherDetail, String> {
    create_voucher_inner(state.inner(), input)
}

/// Inner body of `create_voucher`, shared by the Tauri command and the LAN API.
pub fn create_voucher_inner(state: &AppState, input: VoucherInput) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::create_voucher(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_voucher(state: State<AppState>, voucher_id: i64, input: VoucherInput) -> Result<VoucherDetail, String> {
    update_voucher_inner(state.inner(), voucher_id, input)
}

/// Inner body of `update_voucher`, shared by the Tauri command and the LAN API.
pub fn update_voucher_inner(state: &AppState, voucher_id: i64, input: VoucherInput) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::update_voucher(&mut conn, voucher_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_voucher(state: State<AppState>, voucher_id: i64) -> Result<(), String> {
    delete_voucher_inner(state.inner(), voucher_id)
}

/// Inner body of `delete_voucher`, shared by the Tauri command and the LAN API.
pub fn delete_voucher_inner(state: &AppState, voucher_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::delete_voucher(&mut conn, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_voucher(state: State<AppState>, voucher_id: i64) -> Result<VoucherDetail, String> {
    get_voucher_inner(state.inner(), voucher_id)
}

/// Inner body of `get_voucher`, shared by the Tauri command and the LAN API.
pub fn get_voucher_inner(state: &AppState, voucher_id: i64) -> Result<VoucherDetail, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::get_voucher(&conn, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_invoice_options( state: State<AppState>, company_id: i64, kind: String, ) -> Result<Vec<InvoiceOption>, String> {
    list_invoice_options_inner(state.inner(), company_id, kind)
}

/// Inner body of `list_invoice_options`, shared by the Tauri command and the LAN API.
pub fn list_invoice_options_inner(state: &AppState, company_id: i64, kind: String) -> Result<Vec<InvoiceOption>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_invoice_options(&conn, company_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn return_source( state: State<AppState>, voucher_id: i64, exclude_voucher_id: Option<i64>, ) -> Result<ReturnSource, String> {
    return_source_inner(state.inner(), voucher_id, exclude_voucher_id)
}

/// Inner body of `return_source`, shared by the Tauri command and the LAN API.
pub fn return_source_inner(state: &AppState, voucher_id: i64, exclude_voucher_id: Option<i64>) -> Result<ReturnSource, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::return_source(&conn, voucher_id, exclude_voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_bills( state: State<AppState>, company_id: i64, kind: String, ledger_id: i64, ) -> Result<Vec<OpenBill>, String> {
    open_bills_inner(state.inner(), company_id, kind, ledger_id)
}

/// Inner body of `open_bills`, shared by the Tauri command and the LAN API.
pub fn open_bills_inner(state: &AppState, company_id: i64, kind: String, ledger_id: i64) -> Result<Vec<OpenBill>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::open_bills(&conn, company_id, &kind, ledger_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn day_book(state: State<AppState>, company_id: i64, from: String, to: String) -> Result<Vec<VoucherDetail>, String> {
    day_book_inner(state.inner(), company_id, from, to)
}

/// Inner body of `day_book`, shared by the Tauri command and the LAN API.
pub fn day_book_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<Vec<VoucherDetail>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::day_book(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn trial_balance(state: State<AppState>, company_id: i64, as_on: String) -> Result<TrialBalance, String> {
    trial_balance_inner(state.inner(), company_id, as_on)
}

/// Inner body of `trial_balance`, shared by the Tauri command and the LAN API.
pub fn trial_balance_inner(state: &AppState, company_id: i64, as_on: String) -> Result<TrialBalance, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::trial_balance(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn profit_and_loss(state: State<AppState>, company_id: i64, from: String, to: String) -> Result<ProfitAndLoss, String> {
    profit_and_loss_inner(state.inner(), company_id, from, to)
}

/// Inner body of `profit_and_loss`, shared by the Tauri command and the LAN API.
pub fn profit_and_loss_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<ProfitAndLoss, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::profit_and_loss(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn balance_sheet(state: State<AppState>, company_id: i64, as_on: String) -> Result<BalanceSheet, String> {
    balance_sheet_inner(state.inner(), company_id, as_on)
}

/// Inner body of `balance_sheet`, shared by the Tauri command and the LAN API.
pub fn balance_sheet_inner(state: &AppState, company_id: i64, as_on: String) -> Result<BalanceSheet, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::balance_sheet(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_summary(state: State<AppState>, company_id: i64, as_on: String) -> Result<StockSummary, String> {
    stock_summary_inner(state.inner(), company_id, as_on)
}

/// Inner body of `stock_summary`, shared by the Tauri command and the LAN API.
pub fn stock_summary_inner(state: &AppState, company_id: i64, as_on: String) -> Result<StockSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::stock_summary(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn batch_summary(state: State<AppState>, company_id: i64, as_on: String) -> Result<BatchSummary, String> {
    batch_summary_inner(state.inner(), company_id, as_on)
}

/// Inner body of `batch_summary`, shared by the Tauri command and the LAN API.
pub fn batch_summary_inner(state: &AppState, company_id: i64, as_on: String) -> Result<BatchSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::batch_summary(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_reorder(state: State<AppState>, company_id: i64, as_on: String) -> Result<StockReorder, String> {
    stock_reorder_inner(state.inner(), company_id, as_on)
}

/// Inner body of `stock_reorder`, shared by the Tauri command and the LAN API.
pub fn stock_reorder_inner(state: &AppState, company_id: i64, as_on: String) -> Result<StockReorder, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::stock_reorder(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn ledger_report( state: State<AppState>, company_id: i64, ledger_id: i64, from: String, to: String, ) -> Result<LedgerReport, String> {
    ledger_report_inner(state.inner(), company_id, ledger_id, from, to)
}

/// Inner body of `ledger_report`, shared by the Tauri command and the LAN API.
pub fn ledger_report_inner(state: &AppState, company_id: i64, ledger_id: i64, from: String, to: String) -> Result<LedgerReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::ledger_report(&conn, company_id, ledger_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_audit( state: State<AppState>, company_id: i64, limit: i64, user_name: Option<String>, from: Option<String>, to: Option<String>, ) -> Result<Vec<AuditRow>, String> {
    list_audit_inner(state.inner(), company_id, limit, user_name, from, to)
}

/// Inner body of `list_audit`, shared by the Tauri command and the LAN API.
pub fn list_audit_inner(state: &AppState, company_id: i64, limit: i64, user_name: Option<String>, from: Option<String>, to: Option<String>) -> Result<Vec<AuditRow>, String> {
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
    gst_summary_inner(state.inner(), company_id, from, to)
}

/// Inner body of `gst_summary`, shared by the Tauri command and the LAN API.
pub fn gst_summary_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<GstSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gst_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gst_register( state: State<AppState>, company_id: i64, from: String, to: String, kind: String, ) -> Result<GstRegister, String> {
    gst_register_inner(state.inner(), company_id, from, to, kind)
}

/// Inner body of `gst_register`, shared by the Tauri command and the LAN API.
pub fn gst_register_inner(state: &AppState, company_id: i64, from: String, to: String, kind: String) -> Result<GstRegister, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gst_register(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn outstanding( state: State<AppState>, company_id: i64, as_on: String, kind: String, ) -> Result<OutstandingReport, String> {
    outstanding_inner(state.inner(), company_id, as_on, kind)
}

/// Inner body of `outstanding`, shared by the Tauri command and the LAN API.
pub fn outstanding_inner(state: &AppState, company_id: i64, as_on: String, kind: String) -> Result<OutstandingReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::outstanding(&conn, company_id, &as_on, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn post_interest( state: State<AppState>, company_id: i64, as_on: String, kind: String, ) -> Result<InterestPostingResult, String> {
    post_interest_inner(state.inner(), company_id, as_on, kind)
}

/// Inner body of `post_interest`, shared by the Tauri command and the LAN API.
pub fn post_interest_inner(state: &AppState, company_id: i64, as_on: String, kind: String) -> Result<InterestPostingResult, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::post_interest(&mut conn, company_id, &kind, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn sale_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    sale_expired_batches_inner(state.inner(), company_id, date, items, voucher_id)
}

/// Inner body of `sale_expired_batches`, shared by the Tauri command and the LAN API.
pub fn sale_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::sale_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn voucher_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    voucher_expired_batches_inner(state.inner(), company_id, date, items, voucher_id)
}

/// Inner body of `voucher_expired_batches`, shared by the Tauri command and the LAN API.
pub fn voucher_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::voucher_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn purchase_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    purchase_expired_batches_inner(state.inner(), company_id, date, items)
}

/// Inner body of `purchase_expired_batches`, shared by the Tauri command and the LAN API.
pub fn purchase_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::purchase_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn inbound_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    inbound_expired_batches_inner(state.inner(), company_id, date, items)
}

/// Inner body of `inbound_expired_batches`, shared by the Tauri command and the LAN API.
pub fn inbound_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::inbound_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn return_expired_batches( state: State<AppState>, company_id: i64, vtype: String, date: String, items: Vec<ItemInput>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    return_expired_batches_inner(state.inner(), company_id, vtype, date, items)
}

/// Inner body of `return_expired_batches`, shared by the Tauri command and the LAN API.
pub fn return_expired_batches_inner(state: &AppState, company_id: i64, vtype: String, date: String, items: Vec<ItemInput>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::return_expired_batches(&conn, company_id, &vtype, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn stock_journal_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    stock_journal_expired_batches_inner(state.inner(), company_id, date, items)
}

/// Inner body of `stock_journal_expired_batches`, shared by the Tauri command and the LAN API.
pub fn stock_journal_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::stock_journal_expired_batches(&conn, company_id, &date, &items)
}

#[tauri::command(rename_all = "snake_case")]
pub fn manufacturing_expired_batches( state: State<AppState>, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>, ) -> Result<Vec<ExpiredBatchRow>, String> {
    manufacturing_expired_batches_inner(state.inner(), company_id, date, items, voucher_id)
}

/// Inner body of `manufacturing_expired_batches`, shared by the Tauri command and the LAN API.
pub fn manufacturing_expired_batches_inner(state: &AppState, company_id: i64, date: String, items: Vec<ItemInput>, voucher_id: Option<i64>) -> Result<Vec<ExpiredBatchRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::manufacturing_expired_batches(&conn, company_id, &date, &items, voucher_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn hsn_summary( state: State<AppState>, company_id: i64, from: String, to: String, kind: String, ) -> Result<HsnSummary, String> {
    hsn_summary_inner(state.inner(), company_id, from, to, kind)
}

/// Inner body of `hsn_summary`, shared by the Tauri command and the LAN API.
pub fn hsn_summary_inner(state: &AppState, company_id: i64, from: String, to: String, kind: String) -> Result<HsnSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::hsn_summary(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn bank_reconciliation( state: State<AppState>, company_id: i64, ledger_id: i64, as_on: String, ) -> Result<BankReconReport, String> {
    bank_reconciliation_inner(state.inner(), company_id, ledger_id, as_on)
}

/// Inner body of `bank_reconciliation`, shared by the Tauri command and the LAN API.
pub fn bank_reconciliation_inner(state: &AppState, company_id: i64, ledger_id: i64, as_on: String) -> Result<BankReconReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::bank_reconciliation(&conn, company_id, ledger_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_bank_reconciled( state: State<AppState>, entry_id: i64, reconciled: bool, cleared_date: String, ) -> Result<(), String> {
    set_bank_reconciled_inner(state.inner(), entry_id, reconciled, cleared_date)
}

/// Inner body of `set_bank_reconciled`, shared by the Tauri command and the LAN API.
pub fn set_bank_reconciled_inner(state: &AppState, entry_id: i64, reconciled: bool, cleared_date: String) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    core::set_bank_reconciled(&mut conn, entry_id, reconciled, &cleared_date)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_voucher_prefixes( state: State<AppState>, company_id: i64, ) -> Result<Vec<VoucherPrefix>, String> {
    list_voucher_prefixes_inner(state.inner(), company_id)
}

/// Inner body of `list_voucher_prefixes`, shared by the Tauri command and the LAN API.
pub fn list_voucher_prefixes_inner(state: &AppState, company_id: i64) -> Result<Vec<VoucherPrefix>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_voucher_prefixes(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_voucher_prefix( state: State<AppState>, company_id: i64, voucher_type: String, prefix: String, ) -> Result<VoucherPrefix, String> {
    set_voucher_prefix_inner(state.inner(), company_id, voucher_type, prefix)
}

/// Inner body of `set_voucher_prefix`, shared by the Tauri command and the LAN API.
pub fn set_voucher_prefix_inner(state: &AppState, company_id: i64, voucher_type: String, prefix: String) -> Result<VoucherPrefix, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::set_voucher_prefix(&mut conn, company_id, &voucher_type, &prefix)
}

#[tauri::command(rename_all = "snake_case")]
pub fn party_statement( state: State<AppState>, company_id: i64, ledger_id: i64, from: String, to: String, ) -> Result<PartyStatement, String> {
    party_statement_inner(state.inner(), company_id, ledger_id, from, to)
}

/// Inner body of `party_statement`, shared by the Tauri command and the LAN API.
pub fn party_statement_inner(state: &AppState, company_id: i64, ledger_id: i64, from: String, to: String) -> Result<PartyStatement, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::party_statement(&conn, company_id, ledger_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn outstanding_summary( state: State<AppState>, company_id: i64, as_on: String, kind: String, ) -> Result<OutstandingSummary, String> {
    outstanding_summary_inner(state.inner(), company_id, as_on, kind)
}

/// Inner body of `outstanding_summary`, shared by the Tauri command and the LAN API.
pub fn outstanding_summary_inner(state: &AppState, company_id: i64, as_on: String, kind: String) -> Result<OutstandingSummary, String> {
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
    list_import_files_inner(state.inner(), app)
}

/// Inner body of `list_import_files`, shared by the Tauri command and the LAN API.
pub fn list_import_files_inner(state: &AppState, app: AppHandle) -> Result<ImportFileList, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let dir = imports_dir(&app)?;
    let files = core::list_import_files(&dir)?;
    Ok(ImportFileList {
        dir: dir.to_string_lossy().to_string(),
        files,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn preview_import_csv( app: AppHandle, state: State<AppState>, company_id: i64, kind: String, file_name: String, update_existing: bool, ) -> Result<ImportPreview, String> {
    preview_import_csv_inner(app, state.inner(), company_id, kind, file_name, update_existing)
}

/// Inner body of `preview_import_csv`, shared by the Tauri command and the LAN API.
pub fn preview_import_csv_inner(app: AppHandle, state: &AppState, company_id: i64, kind: String, file_name: String, update_existing: bool) -> Result<ImportPreview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::preview_import(&conn, &dir, company_id, &kind, &file_name, update_existing)
}

#[tauri::command(rename_all = "snake_case")]
pub fn import_csv( app: AppHandle, state: State<AppState>, company_id: i64, kind: String, file_name: String, update_existing: bool, ) -> Result<ImportResult, String> {
    import_csv_inner(app, state.inner(), company_id, kind, file_name, update_existing)
}

/// Inner body of `import_csv`, shared by the Tauri command and the LAN API.
pub fn import_csv_inner(app: AppHandle, state: &AppState, company_id: i64, kind: String, file_name: String, update_existing: bool) -> Result<ImportResult, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::import_masters(&mut conn, &dir, company_id, &kind, &file_name, update_existing)
}

#[tauri::command(rename_all = "snake_case")]
pub fn preview_bank_statement( app: AppHandle, state: State<AppState>, company_id: i64, ledger_id: i64, file_name: String, ) -> Result<BankStatementPreview, String> {
    preview_bank_statement_inner(app, state.inner(), company_id, ledger_id, file_name)
}

/// Inner body of `preview_bank_statement`, shared by the Tauri command and the LAN API.
pub fn preview_bank_statement_inner(app: AppHandle, state: &AppState, company_id: i64, ledger_id: i64, file_name: String) -> Result<BankStatementPreview, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    let dir = imports_dir(&app)?;
    core::preview_bank_statement(&conn, &dir, company_id, ledger_id, &file_name)
}

#[tauri::command(rename_all = "snake_case")]
pub fn apply_bank_statement( app: AppHandle, state: State<AppState>, company_id: i64, ledger_id: i64, file_name: String, manual_matches: Option<Vec<crate::models::BankStatementManualMatch>>, ) -> Result<BankStatementResult, String> {
    apply_bank_statement_inner(app, state.inner(), company_id, ledger_id, file_name, manual_matches)
}

/// Inner body of `apply_bank_statement`, shared by the Tauri command and the LAN API.
pub fn apply_bank_statement_inner(app: AppHandle, state: &AppState, company_id: i64, ledger_id: i64, file_name: String, manual_matches: Option<Vec<crate::models::BankStatementManualMatch>>) -> Result<BankStatementResult, String> {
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

/// Export folder: the chosen folder when given, else the app exports folder.
fn export_dir(app: &AppHandle, folder: Option<String>) -> Result<std::path::PathBuf, String> {
    match folder {
        Some(f) if !f.trim().is_empty() => {
            let p = std::path::PathBuf::from(f.trim());
            if !p.is_dir() {
                return Err(format!("Export folder does not exist: {}", p.display()));
            }
            Ok(p)
        }
        _ => exports_dir(app),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_csv( app: AppHandle, state: State<AppState>, file_stem: String, header: Vec<String>, rows: Vec<Vec<String>>, folder: Option<String>, ) -> Result<String, String> {
    export_csv_inner(app, state.inner(), file_stem, header, rows, folder)
}

/// Inner body of `export_csv`, shared by the Tauri command and the LAN API.
pub fn export_csv_inner(app: AppHandle, state: &AppState, file_stem: String, header: Vec<String>, rows: Vec<Vec<String>>, folder: Option<String>) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let dir = export_dir(&app, folder)?;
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
    backup_database_inner(app, state.inner())
}

/// Inner body of `backup_database`, shared by the Tauri command and the LAN API.
pub fn backup_database_inner(app: AppHandle, state: &AppState) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_BACKUP)?;
    let conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::export_backup(&conn, &dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn scheduled_backup(app: AppHandle, state: State<AppState>) -> Result<Option<String>, String> {
    scheduled_backup_inner(app, state.inner())
}

/// Inner body of `scheduled_backup`, shared by the Tauri command and the LAN API.
pub fn scheduled_backup_inner(app: AppHandle, state: &AppState) -> Result<Option<String>, String> {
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
pub fn backup_database_encrypted( app: AppHandle, state: State<AppState>, passphrase: String, ) -> Result<String, String> {
    backup_database_encrypted_inner(app, state.inner(), passphrase)
}

/// Inner body of `backup_database_encrypted`, shared by the Tauri command and the LAN API.
pub fn backup_database_encrypted_inner(app: AppHandle, state: &AppState, passphrase: String) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_BACKUP)?;
    let conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::encrypted_backup(&conn, &dir, &passphrase)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_backups(state: State<AppState>, app: AppHandle) -> Result<Vec<BackupInfo>, String> {
    list_backups_inner(state.inner(), app)
}

/// Inner body of `list_backups`, shared by the Tauri command and the LAN API.
pub fn list_backups_inner(state: &AppState, app: AppHandle) -> Result<Vec<BackupInfo>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let dir = backups_dir(&app)?;
    core::list_backups(&dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn restore_backup( app: AppHandle, state: State<AppState>, name: String, ) -> Result<String, String> {
    restore_backup_inner(app, state.inner(), name)
}

/// Inner body of `restore_backup`, shared by the Tauri command and the LAN API.
pub fn restore_backup_inner(app: AppHandle, state: &AppState, name: String) -> Result<String, String> {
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
pub fn restore_encrypted_backup( app: AppHandle, state: State<AppState>, name: String, passphrase: String, ) -> Result<String, String> {
    restore_encrypted_backup_inner(app, state.inner(), name, passphrase)
}

/// Inner body of `restore_encrypted_backup`, shared by the Tauri command and the LAN API.
pub fn restore_encrypted_backup_inner(app: AppHandle, state: &AppState, name: String, passphrase: String) -> Result<String, String> {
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
pub fn merge_backup(app: AppHandle, state: State<AppState>, name: String) -> Result<MergeResult, String> {
    merge_backup_inner(app, state.inner(), name)
}

/// Inner body of `merge_backup`, shared by the Tauri command and the LAN API.
/// Adds companies from a backup file that are not in the live books yet.
pub fn merge_backup_inner(app: AppHandle, state: &AppState, name: String) -> Result<MergeResult, String> {
    let _user = require_session(&state, auth::PERM_RESTORE)?;
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.ends_with(".db")
    {
        return Err("Choose a .db backup file to merge.".into());
    }
    let dir = backups_dir(&app)?;
    let path = dir.join(name);
    if !path.is_file() {
        return Err("Backup file not found.".into());
    }
    let mut conn = lock(&state)?;
    crate::merge::merge_backup(&mut conn, &path, name, &dir)
}

#[tauri::command(rename_all = "snake_case")]
pub fn verify_database(state: State<AppState>) -> Result<DbHealth, String> {
    verify_database_inner(state.inner())
}

/// Inner body of `verify_database`, shared by the Tauri command and the LAN API.
pub fn verify_database_inner(state: &AppState) -> Result<DbHealth, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::verify_database(&conn)
}


// ---------------- Phase 6 commands ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn set_cost_centres_enabled( state: State<AppState>, company_id: i64, enabled: bool, ) -> Result<Company, String> {
    set_cost_centres_enabled_inner(state.inner(), company_id, enabled)
}

/// Inner body of `set_cost_centres_enabled`, shared by the Tauri command and the LAN API.
pub fn set_cost_centres_enabled_inner(state: &AppState, company_id: i64, enabled: bool) -> Result<Company, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::set_cost_centres_enabled(&mut conn, company_id, enabled)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_cost_categories(state: State<AppState>, company_id: i64) -> Result<Vec<CostCategory>, String> {
    list_cost_categories_inner(state.inner(), company_id)
}

/// Inner body of `list_cost_categories`, shared by the Tauri command and the LAN API.
pub fn list_cost_categories_inner(state: &AppState, company_id: i64) -> Result<Vec<CostCategory>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_cost_categories(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_cost_category( state: State<AppState>, input: CostCategoryInput, ) -> Result<CostCategory, String> {
    create_cost_category_inner(state.inner(), input)
}

/// Inner body of `create_cost_category`, shared by the Tauri command and the LAN API.
pub fn create_cost_category_inner(state: &AppState, input: CostCategoryInput) -> Result<CostCategory, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_cost_category(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_cost_category(state: State<AppState>, category_id: i64) -> Result<(), String> {
    delete_cost_category_inner(state.inner(), category_id)
}

/// Inner body of `delete_cost_category`, shared by the Tauri command and the LAN API.
pub fn delete_cost_category_inner(state: &AppState, category_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_cost_category(&mut conn, category_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_cost_centres(state: State<AppState>, company_id: i64) -> Result<Vec<CostCentre>, String> {
    list_cost_centres_inner(state.inner(), company_id)
}

/// Inner body of `list_cost_centres`, shared by the Tauri command and the LAN API.
pub fn list_cost_centres_inner(state: &AppState, company_id: i64) -> Result<Vec<CostCentre>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_cost_centres(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_cost_centre( state: State<AppState>, input: CostCentreInput, ) -> Result<CostCentre, String> {
    create_cost_centre_inner(state.inner(), input)
}

/// Inner body of `create_cost_centre`, shared by the Tauri command and the LAN API.
pub fn create_cost_centre_inner(state: &AppState, input: CostCentreInput) -> Result<CostCentre, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::create_cost_centre(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_cost_centre(state: State<AppState>, centre_id: i64) -> Result<(), String> {
    delete_cost_centre_inner(state.inner(), centre_id)
}

/// Inner body of `delete_cost_centre`, shared by the Tauri command and the LAN API.
pub fn delete_cost_centre_inner(state: &AppState, centre_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::delete_cost_centre(&mut conn, centre_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_bom( state: State<AppState>, company_id: i64, parent_item_id: i64, ) -> Result<BomView, String> {
    get_bom_inner(state.inner(), company_id, parent_item_id)
}

/// Inner body of `get_bom`, shared by the Tauri command and the LAN API.
pub fn get_bom_inner(state: &AppState, company_id: i64, parent_item_id: i64) -> Result<BomView, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::get_bom(&conn, company_id, parent_item_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_bom(state: State<AppState>, input: BomSaveInput) -> Result<BomView, String> {
    save_bom_inner(state.inner(), input)
}

/// Inner body of `save_bom`, shared by the Tauri command and the LAN API.
pub fn save_bom_inner(state: &AppState, input: BomSaveInput) -> Result<BomView, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    core::save_bom(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_order_options( state: State<AppState>, company_id: i64, kind: String, ) -> Result<Vec<OrderOption>, String> {
    list_order_options_inner(state.inner(), company_id, kind)
}

/// Inner body of `list_order_options`, shared by the Tauri command and the LAN API.
pub fn list_order_options_inner(state: &AppState, company_id: i64, kind: String) -> Result<Vec<OrderOption>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_order_options(&conn, company_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn order_book( state: State<AppState>, company_id: i64, from: String, to: String, kind: String, ) -> Result<OrderBook, String> {
    order_book_inner(state.inner(), company_id, from, to, kind)
}

/// Inner body of `order_book`, shared by the Tauri command and the LAN API.
pub fn order_book_inner(state: &AppState, company_id: i64, from: String, to: String, kind: String) -> Result<OrderBook, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::order_book(&conn, company_id, &from, &to, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cost_centre_summary( state: State<AppState>, company_id: i64, from: String, to: String, ) -> Result<CostCentreSummary, String> {
    cost_centre_summary_inner(state.inner(), company_id, from, to)
}

/// Inner body of `cost_centre_summary`, shared by the Tauri command and the LAN API.
pub fn cost_centre_summary_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<CostCentreSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::cost_centre_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cost_centre_allocation( state: State<AppState>, company_id: i64, from: String, to: String, cost_centre_id: Option<i64>, ) -> Result<CostCentreAllocation, String> {
    cost_centre_allocation_inner(state.inner(), company_id, from, to, cost_centre_id)
}

/// Inner body of `cost_centre_allocation`, shared by the Tauri command and the LAN API.
pub fn cost_centre_allocation_inner(state: &AppState, company_id: i64, from: String, to: String, cost_centre_id: Option<i64>) -> Result<CostCentreAllocation, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::cost_centre_allocation(&conn, company_id, &from, &to, cost_centre_id)
}

// ---------------- Phase 7 commands ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn list_financial_years( state: State<AppState>, company_id: i64, ) -> Result<Vec<FinancialYear>, String> {
    list_financial_years_inner(state.inner(), company_id)
}

/// Inner body of `list_financial_years`, shared by the Tauri command and the LAN API.
pub fn list_financial_years_inner(state: &AppState, company_id: i64) -> Result<Vec<FinancialYear>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    core::list_financial_years(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn close_financial_year( app: AppHandle, state: State<AppState>, company_id: i64, ) -> Result<CloseYearResult, String> {
    close_financial_year_inner(app, state.inner(), company_id)
}

/// Inner body of `close_financial_year`, shared by the Tauri command and the LAN API.
pub fn close_financial_year_inner(app: AppHandle, state: &AppState, company_id: i64) -> Result<CloseYearResult, String> {
    let _user = require_session(&state, auth::PERM_YEAR_CLOSE)?;
    let mut conn = lock(&state)?;
    let dir = backups_dir(&app)?;
    core::close_financial_year(&mut conn, &dir, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gstr1_working_file( state: State<AppState>, company_id: i64, from: String, to: String, ) -> Result<Gstr1Report, String> {
    gstr1_working_file_inner(state.inner(), company_id, from, to)
}

/// Inner body of `gstr1_working_file`, shared by the Tauri command and the LAN API.
pub fn gstr1_working_file_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<Gstr1Report, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gstr1_working_file(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_gstr1_json( app: AppHandle, state: State<AppState>, company_id: i64, from: String, to: String, ) -> Result<String, String> {
    export_gstr1_json_inner(app, state.inner(), company_id, from, to)
}

/// Inner body of `export_gstr1_json`, shared by the Tauri command and the LAN API.
pub fn export_gstr1_json_inner(app: AppHandle, state: &AppState, company_id: i64, from: String, to: String) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let report = reports::gstr1_working_file(&conn, company_id, &from, &to)?;
    let json = reports::gstr1_json(&report);
    let dir = exports_dir(&app)?;
    core::export_json(&conn, &dir, "gstr1-working-file", &json)
}

#[tauri::command(rename_all = "snake_case")]
pub fn gstr3b_summary( state: State<AppState>, company_id: i64, from: String, to: String, ) -> Result<Gstr3bSummary, String> {
    gstr3b_summary_inner(state.inner(), company_id, from, to)
}

/// Inner body of `gstr3b_summary`, shared by the Tauri command and the LAN API.
pub fn gstr3b_summary_inner(state: &AppState, company_id: i64, from: String, to: String) -> Result<Gstr3bSummary, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::gstr3b_summary(&conn, company_id, &from, &to)
}

#[tauri::command(rename_all = "snake_case")]
pub fn einvoice_file( state: State<AppState>, company_id: i64, voucher_id: i64, kind: String, ) -> Result<EInvoiceFile, String> {
    einvoice_file_inner(state.inner(), company_id, voucher_id, kind)
}

/// Inner body of `einvoice_file`, shared by the Tauri command and the LAN API.
pub fn einvoice_file_inner(state: &AppState, company_id: i64, voucher_id: i64, kind: String) -> Result<EInvoiceFile, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::einvoice_file(&conn, company_id, voucher_id, &kind)
}

#[tauri::command(rename_all = "snake_case")]
pub fn exception_report( state: State<AppState>, company_id: i64, as_on: String, ) -> Result<ExceptionReport, String> {
    exception_report_inner(state.inner(), company_id, as_on)
}

/// Inner body of `exception_report`, shared by the Tauri command and the LAN API.
pub fn exception_report_inner(state: &AppState, company_id: i64, as_on: String) -> Result<ExceptionReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::exception_report(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn health_check( state: State<AppState>, company_id: i64, as_on: String, ) -> Result<HealthCheckReport, String> {
    health_check_inner(state.inner(), company_id, as_on)
}

/// Inner body of `health_check`, shared by the Tauri command and the LAN API.
pub fn health_check_inner(state: &AppState, company_id: i64, as_on: String) -> Result<HealthCheckReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    reports::health_check(&conn, company_id, &as_on)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_json( app: AppHandle, state: State<AppState>, file_stem: String, content: String, folder: Option<String>, ) -> Result<String, String> {
    export_json_inner(app, state.inner(), file_stem, content, folder)
}

/// Inner body of `export_json`, shared by the Tauri command and the LAN API.
pub fn export_json_inner(app: AppHandle, state: &AppState, file_stem: String, content: String, folder: Option<String>) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let dir = export_dir(&app, folder)?;
    core::export_json(&conn, &dir, &file_stem, &content)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_pdf( app: AppHandle, state: State<AppState>, file_stem: String, title: String, lines: Vec<String>, tables: Vec<crate::pdf::PdfTable>, folder: Option<String>, ) -> Result<String, String> {
    save_pdf_inner(app, state.inner(), file_stem, title, lines, tables, folder)
}

/// Inner body of `save_pdf`, shared by the Tauri command and the LAN API.
pub fn save_pdf_inner(app: AppHandle, state: &AppState, file_stem: String, title: String, lines: Vec<String>, tables: Vec<crate::pdf::PdfTable>, folder: Option<String>) -> Result<String, String> {
    let _user = require_session(&state, auth::PERM_EXPORT)?;
    let conn = lock(&state)?;
    let dir = export_dir(&app, folder)?;
    let bytes = crate::pdf::build_pdf(&title, &lines, &tables)?;
    core::export_pdf(&conn, &dir, &file_stem, &bytes)
}


// ---------------- Phase 8: Payroll ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn list_pay_heads(state: State<AppState>, company_id: i64) -> Result<Vec<PayHead>, String> {
    list_pay_heads_inner(state.inner(), company_id)
}

/// Inner body of `list_pay_heads`, shared by the Tauri command and the LAN API.
pub fn list_pay_heads_inner(state: &AppState, company_id: i64) -> Result<Vec<PayHead>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::list_pay_heads(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_pay_head(state: State<AppState>, input: PayHeadInput) -> Result<PayHead, String> {
    create_pay_head_inner(state.inner(), input)
}

/// Inner body of `create_pay_head`, shared by the Tauri command and the LAN API.
pub fn create_pay_head_inner(state: &AppState, input: PayHeadInput) -> Result<PayHead, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::create_pay_head(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_pay_head( state: State<AppState>, pay_head_id: i64, input: PayHeadInput, ) -> Result<PayHead, String> {
    update_pay_head_inner(state.inner(), pay_head_id, input)
}

/// Inner body of `update_pay_head`, shared by the Tauri command and the LAN API.
pub fn update_pay_head_inner(state: &AppState, pay_head_id: i64, input: PayHeadInput) -> Result<PayHead, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::update_pay_head(&mut conn, pay_head_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_pay_head(state: State<AppState>, pay_head_id: i64) -> Result<(), String> {
    delete_pay_head_inner(state.inner(), pay_head_id)
}

/// Inner body of `delete_pay_head`, shared by the Tauri command and the LAN API.
pub fn delete_pay_head_inner(state: &AppState, pay_head_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::delete_pay_head(&mut conn, pay_head_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_employees(state: State<AppState>, company_id: i64) -> Result<Vec<Employee>, String> {
    list_employees_inner(state.inner(), company_id)
}

/// Inner body of `list_employees`, shared by the Tauri command and the LAN API.
pub fn list_employees_inner(state: &AppState, company_id: i64) -> Result<Vec<Employee>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::list_employees(&conn, company_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_employee(state: State<AppState>, input: EmployeeInput) -> Result<Employee, String> {
    create_employee_inner(state.inner(), input)
}

/// Inner body of `create_employee`, shared by the Tauri command and the LAN API.
pub fn create_employee_inner(state: &AppState, input: EmployeeInput) -> Result<Employee, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::create_employee(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_employee( state: State<AppState>, employee_id: i64, input: EmployeeInput, ) -> Result<Employee, String> {
    update_employee_inner(state.inner(), employee_id, input)
}

/// Inner body of `update_employee`, shared by the Tauri command and the LAN API.
pub fn update_employee_inner(state: &AppState, employee_id: i64, input: EmployeeInput) -> Result<Employee, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::update_employee(&mut conn, employee_id, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_employee(state: State<AppState>, employee_id: i64) -> Result<(), String> {
    delete_employee_inner(state.inner(), employee_id)
}

/// Inner body of `delete_employee`, shared by the Tauri command and the LAN API.
pub fn delete_employee_inner(state: &AppState, employee_id: i64) -> Result<(), String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::delete_employee(&mut conn, employee_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_attendance( state: State<AppState>, company_id: i64, month: String, ) -> Result<Vec<AttendanceRow>, String> {
    get_attendance_inner(state.inner(), company_id, month)
}

/// Inner body of `get_attendance`, shared by the Tauri command and the LAN API.
pub fn get_attendance_inner(state: &AppState, company_id: i64, month: String) -> Result<Vec<AttendanceRow>, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::get_attendance(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_attendance( state: State<AppState>, input: AttendanceSaveInput, ) -> Result<Vec<AttendanceRow>, String> {
    save_attendance_inner(state.inner(), input)
}

/// Inner body of `save_attendance`, shared by the Tauri command and the LAN API.
pub fn save_attendance_inner(state: &AppState, input: AttendanceSaveInput) -> Result<Vec<AttendanceRow>, String> {
    let _user = require_session(&state, auth::PERM_MASTERS)?;
    let mut conn = lock(&state)?;
    payroll::save_attendance(&mut conn, &input)
}

#[tauri::command(rename_all = "snake_case")]
pub fn run_payroll(state: State<AppState>, company_id: i64, month: String) -> Result<PayrollRunResult, String> {
    run_payroll_inner(state.inner(), company_id, month)
}

/// Inner body of `run_payroll`, shared by the Tauri command and the LAN API.
pub fn run_payroll_inner(state: &AppState, company_id: i64, month: String) -> Result<PayrollRunResult, String> {
    let _user = require_session(&state, auth::PERM_VOUCHERS)?;
    let mut conn = lock(&state)?;
    payroll::run_payroll(&mut conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn payroll_month_view( state: State<AppState>, company_id: i64, month: String, ) -> Result<PayrollMonthView, String> {
    payroll_month_view_inner(state.inner(), company_id, month)
}

/// Inner body of `payroll_month_view`, shared by the Tauri command and the LAN API.
pub fn payroll_month_view_inner(state: &AppState, company_id: i64, month: String) -> Result<PayrollMonthView, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::payroll_month_view(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn payslip( state: State<AppState>, company_id: i64, employee_id: i64, month: String, ) -> Result<Payslip, String> {
    payslip_inner(state.inner(), company_id, employee_id, month)
}

/// Inner body of `payslip`, shared by the Tauri command and the LAN API.
pub fn payslip_inner(state: &AppState, company_id: i64, employee_id: i64, month: String) -> Result<Payslip, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::payslip(&conn, company_id, employee_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn salary_register( state: State<AppState>, company_id: i64, from_month: String, to_month: String, ) -> Result<SalaryRegister, String> {
    salary_register_inner(state.inner(), company_id, from_month, to_month)
}

/// Inner body of `salary_register`, shared by the Tauri command and the LAN API.
pub fn salary_register_inner(state: &AppState, company_id: i64, from_month: String, to_month: String) -> Result<SalaryRegister, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::salary_register(&conn, company_id, &from_month, &to_month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn pay_head_breakup( state: State<AppState>, company_id: i64, month: String, ) -> Result<PayHeadBreakup, String> {
    pay_head_breakup_inner(state.inner(), company_id, month)
}

/// Inner body of `pay_head_breakup`, shared by the Tauri command and the LAN API.
pub fn pay_head_breakup_inner(state: &AppState, company_id: i64, month: String) -> Result<PayHeadBreakup, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::pay_head_breakup(&conn, company_id, &month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn employee_ledger( state: State<AppState>, company_id: i64, employee_id: i64, from_month: String, to_month: String, ) -> Result<EmployeeLedger, String> {
    employee_ledger_inner(state.inner(), company_id, employee_id, from_month, to_month)
}

/// Inner body of `employee_ledger`, shared by the Tauri command and the LAN API.
pub fn employee_ledger_inner(state: &AppState, company_id: i64, employee_id: i64, from_month: String, to_month: String) -> Result<EmployeeLedger, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::employee_ledger(&conn, company_id, employee_id, &from_month, &to_month)
}

#[tauri::command(rename_all = "snake_case")]
pub fn statutory_report( state: State<AppState>, company_id: i64, kind: String, from_month: String, to_month: String, ) -> Result<StatutoryReport, String> {
    statutory_report_inner(state.inner(), company_id, kind, from_month, to_month)
}

/// Inner body of `statutory_report`, shared by the Tauri command and the LAN API.
pub fn statutory_report_inner(state: &AppState, company_id: i64, kind: String, from_month: String, to_month: String) -> Result<StatutoryReport, String> {
    let _user = require_session(&state, auth::PERM_READ)?;
    let conn = lock(&state)?;
    payroll::statutory_report(&conn, company_id, &kind, &from_month, &to_month)
}

// ---------------- Phase 29: LAN sharing ----------------

#[tauri::command(rename_all = "snake_case")]
pub fn lan_info(state: State<AppState>) -> Result<LanInfo, String> {
    lan_info_inner(state.inner())
}

/// Inner body of `lan_info`, shared by the Tauri command and the LAN API.
pub fn lan_info_inner(state: &AppState) -> Result<LanInfo, String> {
    require_session(&state, auth::PERM_SETTINGS)?;
    let (running, error) = {
        let handle = state.lan.lock().map_err(|e| e.to_string())?;
        (handle.stop.is_some(), handle.error.clone())
    };
    let port = crate::lan::LAN_PORT;
    Ok(LanInfo {
        enabled: running,
        port,
        urls: if running {
            crate::lan::local_urls(port)
        } else {
            Vec::new()
        },
        error,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_lan_share(app: AppHandle, state: State<AppState>, enabled: bool) -> Result<LanInfo, String> {
    set_lan_share_inner(app, state.inner(), enabled)
}

/// Inner body of `set_lan_share`, shared by the Tauri command and the LAN API.
pub fn set_lan_share_inner(app: AppHandle, state: &AppState, enabled: bool) -> Result<LanInfo, String> {
    let actor = require_session(&state, auth::PERM_SETTINGS)?;
    let conn = lock(&state)?;
    if enabled {
        if let Err(err) = crate::lan::start(state, &app, crate::lan::LAN_PORT) {
            if let Ok(mut handle) = state.lan.lock() {
                handle.error = err.clone();
            }
            return Err(err);
        }
        auth::set_lan_share(&conn, true, &actor.name)?;
    } else {
        crate::lan::stop(state, crate::lan::LAN_PORT);
        if let Ok(mut handle) = state.lan.lock() {
            handle.error.clear();
        }
        if let Ok(mut sessions) = state.sessions.lock() {
            sessions.retain(|token, s| token == LOCAL_TOKEN || s.client == "This computer");
        }
        auth::set_lan_share(&conn, false, &actor.name)?;
    }
    drop(conn);
    lan_info_inner(state)
}
