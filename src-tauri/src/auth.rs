use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

pub const IDLE_TIMEOUT_SECS: u64 = 15 * 60;

// Permission names. A role either has a permission or it does not.
pub const PERM_READ: &str = "read";
pub const PERM_MASTERS: &str = "masters";
pub const PERM_VOUCHERS: &str = "vouchers";
pub const PERM_EXPORT: &str = "export";
pub const PERM_BACKUP: &str = "backup";
pub const PERM_RESTORE: &str = "restore";
pub const PERM_LOCK_DATE: &str = "lock_date";
pub const PERM_YEAR_CLOSE: &str = "year_close";
pub const PERM_USERS: &str = "users";
pub const PERM_SETTINGS: &str = "settings";

pub const ROLES: &[&str] = &["owner", "operator", "viewer"];

thread_local! {
    static CURRENT_USER: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The signed-in user name for this thread. Audit rows read this value.
pub fn current_user() -> String {
    CURRENT_USER.with(|c| c.borrow().clone())
}

pub fn set_current_user(name: &str) {
    CURRENT_USER.with(|c| *c.borrow_mut() = name.to_string());
}

/// Role permission table.
pub fn role_allows(role: &str, perm: &str) -> bool {
    match role {
        "owner" => true,
        "operator" => matches!(perm, PERM_READ | PERM_MASTERS | PERM_VOUCHERS | PERM_EXPORT),
        "viewer" => perm == PERM_READ,
        _ => false,
    }
}

fn db_err(e: rusqlite::Error) -> String {
    format!("Database error: {}", e)
}

fn valid_role(role: &str) -> Result<(), String> {
    if ROLES.contains(&role) {
        Ok(())
    } else {
        Err("Role must be owner, operator or viewer.".into())
    }
}

fn clean_user_name(name: &str) -> Result<String, String> {
    let t = name.trim();
    if t.is_empty() {
        return Err("User name is required.".into());
    }
    if t.chars().count() > 60 {
        return Err("User name is too long.".into());
    }
    if t.chars().any(|c| c == ':' || c == '\n' || c == '\r') {
        return Err("User name has a character that is not allowed.".into());
    }
    Ok(t.to_string())
}

fn check_password(password: &str) -> Result<(), String> {
    let p = password.trim();
    if p.chars().count() < PASSWORD_MIN_LEN {
        return Err(format!("Password must have at least {} characters.", PASSWORD_MIN_LEN));
    }
    if p.chars().count() > 100 {
        return Err("Password is too long.".into());
    }
    // A leading or trailing space is almost always a typing mistake.
    if p != password {
        return Err("Password must not start or end with a space.".into());
    }
    Ok(())
}

static SALT_COUNTER: AtomicU64 = AtomicU64::new(1);

fn new_salt() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let n = SALT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let seed = format!("{}:{}:{}", nanos, pid, n);
    let mut h = Sha256::new();
    h.update(seed.as_bytes());
    format!("{:x}", h.finalize())
}

const PASSWORD_SCHEME: &str = "pbkdf2-sha256";
const PASSWORD_MIN_LEN: usize = 8;
#[cfg(test)]
const PASSWORD_ITERATIONS: u32 = 1_000;
#[cfg(not(test))]
const PASSWORD_ITERATIONS: u32 = 120_000;
const LEGACY_ROUNDS: usize = 20_000;

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256_bytes(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = block[i] ^ 0x36;
        opad[i] = block[i] ^ 0x5c;
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn pbkdf2_sha256(password: &str, salt: &str, iterations: u32) -> String {
    let mut first = Vec::with_capacity(salt.len() + 4);
    first.extend_from_slice(salt.as_bytes());
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password.as_bytes(), &first);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password.as_bytes(), &u);
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    t.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hash_password(password: &str, salt: &str) -> String {
    format!(
        "{}${}${}",
        PASSWORD_SCHEME,
        PASSWORD_ITERATIONS,
        pbkdf2_sha256(password, salt, PASSWORD_ITERATIONS)
    )
}

pub(crate) fn legacy_hash_password(password: &str, salt: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(salt.as_bytes());
    digest.update(b":");
    digest.update(password.as_bytes());
    let mut out = format!("{:x}", digest.finalize());
    for _ in 1..LEGACY_ROUNDS {
        let mut h = Sha256::new();
        h.update(salt.as_bytes());
        h.update(out.as_bytes());
        out = format!("{:x}", h.finalize());
    }
    out
}

fn verify_password(password: &str, salt: &str, expected: &str) -> bool {
    if let Some(rest) = expected.strip_prefix("pbkdf2-sha256$") {
        let mut parts = rest.splitn(2, '$');
        let iterations = match parts.next().and_then(|v| v.parse::<u32>().ok()) {
            Some(v) if v > 0 && v <= 10_000_000 => v,
            _ => return false,
        };
        let stored = match parts.next() {
            Some(v) if v.len() == 64 => v,
            _ => return false,
        };
        let got = pbkdf2_sha256(password, salt, iterations);
        return got == stored;
    }
    // Old databases use the older salted SHA-256 hash. Verify, then upgrade on login.
    legacy_hash_password(password, salt) == expected
}

fn is_legacy_hash(stored: &str) -> bool {
    !stored.starts_with("pbkdf2-sha256$")
}

/// Write one auth event to the audit log with an explicit user name.
fn log_event(
    conn: &Connection,
    user_name: &str,
    action: &str,
    entity: &str,
    entity_id: Option<i64>,
    detail: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO audit_log (company_id, user_name, action, entity, entity_id, detail) VALUES (0, ?1, ?2, ?3, ?4, ?5)",
        params![user_name, action, entity, entity_id, detail],
    )
    .map_err(db_err)?;
    Ok(())
}

fn map_user(row: &rusqlite::Row) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        name: row.get(1)?,
        role: row.get(2)?,
        active: row.get::<_, i64>(3)? != 0,
        created_at: row.get(4)?,
    })
}

pub fn has_users(conn: &Connection) -> Result<bool, String> {
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(db_err)?;
    Ok(n > 0)
}

/// First-run setup. Only allowed when the database has no users yet.
pub fn setup_owner(conn: &mut Connection, input: &LoginInput) -> Result<SessionUser, String> {
    if has_users(conn)? {
        return Err("A user already exists. Sign in instead.".into());
    }
    let name = clean_user_name(&input.name)?;
    check_password(&input.password)?;
    let salt = new_salt();
    let hash = hash_password(&input.password, &salt);
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO users (name, role, password_hash, password_salt, active) VALUES (?1, 'owner', ?2, ?3, 1)",
        params![name, hash, salt],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    log_event(&tx, &name, "setup_owner", "user", Some(id), &format!("Owner '{}' created", name))?;
    tx.commit().map_err(db_err)?;
    Ok(SessionUser {
        id,
        name,
        role: "owner".into(),
    })
}

/// Check a name and password and return the session user.
pub fn login(conn: &Connection, input: &LoginInput) -> Result<SessionUser, String> {
    let name = input.name.trim();
    if name.is_empty() || input.password.is_empty() {
        return Err("Enter your user name and password.".into());
    }
    let row: Option<(i64, String, String, String, String, i64)> = conn
        .query_row(
            "SELECT id, name, role, password_hash, password_salt, active FROM users WHERE name = ?1",
            params![name],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (id, real_name, role, hash, salt, active) = match row {
        Some(v) => v,
        None => return Err("Wrong user name or password.".into()),
    };
    if !verify_password(&input.password, &salt, &hash) {
        return Err("Wrong user name or password.".into());
    }
    if active == 0 {
        return Err("This user is switched off. Ask the owner to turn it on.".into());
    }
    if is_legacy_hash(&hash) {
        let fresh_salt = new_salt();
        let fresh_hash = hash_password(&input.password, &fresh_salt);
        conn.execute(
            "UPDATE users SET password_hash = ?1, password_salt = ?2 WHERE id = ?3",
            params![fresh_hash, fresh_salt, id],
        )
        .map_err(db_err)?;
    }
    log_event(conn, &real_name, "login", "user", Some(id), "Signed in")?;
    Ok(SessionUser {
        id,
        name: real_name,
        role,
    })
}

pub fn list_users(conn: &Connection) -> Result<Vec<User>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, role, active, created_at FROM users ORDER BY CASE role WHEN 'owner' THEN 0 WHEN 'operator' THEN 1 ELSE 2 END, name COLLATE NOCASE")
        .map_err(db_err)?;
    let rows = stmt.query_map([], map_user).map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    Ok(out)
}

fn active_owner_count(conn: &Connection, except_id: Option<i64>) -> Result<i64, String> {
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'owner' AND active = 1 AND id <> ?1",
            params![except_id.unwrap_or(0)],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(n)
}

fn find_user(conn: &Connection, id: i64) -> Result<User, String> {
    conn.query_row(
        "SELECT id, name, role, active, created_at FROM users WHERE id = ?1",
        params![id],
        map_user,
    )
    .optional()
    .map_err(db_err)?
    .ok_or_else(|| "User not found.".to_string())
}

pub fn create_user(conn: &mut Connection, input: &UserInput) -> Result<User, String> {
    let actor = current_user();
    let name = clean_user_name(&input.name)?;
    valid_role(&input.role)?;
    check_password(&input.password)?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE name = ?1",
            params![name],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if exists > 0 {
        return Err(format!("A user named '{}' already exists.", name));
    }
    let salt = new_salt();
    let hash = hash_password(&input.password, &salt);
    let active = input.active.unwrap_or(true);
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO users (name, role, password_hash, password_salt, active) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![name, input.role, hash, salt, if active { 1 } else { 0 }],
    )
    .map_err(db_err)?;
    let id = tx.last_insert_rowid();
    log_event(
        &tx,
        &actor,
        "create",
        "user",
        Some(id),
        &format!("User '{}' with role {}", name, input.role),
    )?;
    tx.commit().map_err(db_err)?;
    find_user(conn, id)
}

pub fn update_user(conn: &mut Connection, user_id: i64, input: &UpdateUserInput) -> Result<User, String> {
    let actor = current_user();
    let existing = find_user(conn, user_id)?;
    let name = clean_user_name(&input.name)?;
    valid_role(&input.role)?;
    let last_owner = existing.role == "owner" && existing.active;
    let still_owner = input.role == "owner" && input.active;
    if last_owner && !still_owner && active_owner_count(conn, Some(user_id))? == 0 {
        return Err("You cannot remove the last owner. Make another user an owner first.".into());
    }
    let dup: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE name = ?1 AND id <> ?2",
            params![name, user_id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if dup > 0 {
        return Err(format!("A user named '{}' already exists.", name));
    }
    let tx = conn.transaction().map_err(db_err)?;
    if let Some(pw) = input.password.as_deref() {
        if !pw.is_empty() {
            check_password(pw)?;
            let salt = new_salt();
            let hash = hash_password(pw, &salt);
            tx.execute(
                "UPDATE users SET name = ?1, role = ?2, active = ?3, password_hash = ?4, password_salt = ?5 WHERE id = ?6",
                params![name, input.role, if input.active { 1 } else { 0 }, hash, salt, user_id],
            )
            .map_err(db_err)?;
        } else {
            tx.execute(
                "UPDATE users SET name = ?1, role = ?2, active = ?3 WHERE id = ?4",
                params![name, input.role, if input.active { 1 } else { 0 }, user_id],
            )
            .map_err(db_err)?;
        }
    } else {
        tx.execute(
            "UPDATE users SET name = ?1, role = ?2, active = ?3 WHERE id = ?4",
            params![name, input.role, if input.active { 1 } else { 0 }, user_id],
        )
        .map_err(db_err)?;
    }
    let detail = format!(
        "User '{}' role {}, {}{}",
        name,
        input.role,
        if input.active { "on" } else { "off" },
        if input.password.as_deref().map(|p| !p.is_empty()).unwrap_or(false) {
            ", password changed"
        } else {
            ""
        }
    );
    log_event(&tx, &actor, "update", "user", Some(user_id), &detail)?;
    tx.commit().map_err(db_err)?;
    find_user(conn, user_id)
}

pub fn delete_user(conn: &mut Connection, user_id: i64, acting_user_id: i64) -> Result<(), String> {
    let actor = current_user();
    if user_id == acting_user_id {
        return Err("You cannot delete your own account.".into());
    }
    let existing = find_user(conn, user_id)?;
    if existing.role == "owner" && existing.active && active_owner_count(conn, Some(user_id))? == 0 {
        return Err("You cannot delete the last owner.".into());
    }
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute("DELETE FROM users WHERE id = ?1", params![user_id])
        .map_err(db_err)?;
    log_event(
        &tx,
        &actor,
        "delete",
        "user",
        Some(user_id),
        &format!("User '{}'", existing.name),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

pub fn change_password(
    conn: &mut Connection,
    user_id: i64,
    old_password: &str,
    new_password: &str,
) -> Result<(), String> {
    let actor = current_user();
    let user = find_user(conn, user_id)?;
    let row: (String, String) = conn
        .query_row(
            "SELECT password_hash, password_salt FROM users WHERE id = ?1",
            params![user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_err)?;
    if !verify_password(old_password, &row.1, &row.0) {
        return Err("The current password is not correct.".into());
    }
    check_password(new_password)?;
    let salt = new_salt();
    let hash = hash_password(new_password, &salt);
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE users SET password_hash = ?1, password_salt = ?2 WHERE id = ?3",
        params![hash, salt, user_id],
    )
    .map_err(db_err)?;
    log_event(&tx, &actor, "change_password", "user", Some(user_id), &format!("User '{}'", user.name))?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- Recovery code ----------------

const RECOVERY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

fn new_recovery_code() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut seed = String::new();
    for i in 0..4 {
        let mut h = Sha256::new();
        h.update(format!("recovery-{}-{}-{}-{}", nanos, std::process::id(), c, i).as_bytes());
        seed.push_str(&format!("{:x}", h.finalize()));
    }
    let bytes = seed.as_bytes();
    let mut out = String::new();
    for i in 0..16 {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(RECOVERY_ALPHABET[(bytes[i] as usize) % RECOVERY_ALPHABET.len()] as char);
    }
    out
}

fn normalize_recovery(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Make a new one-time recovery code for a user and return it in plain text.
/// Only the hash is stored.
pub fn create_recovery_code(conn: &Connection, user_id: i64) -> Result<String, String> {
    let actor = current_user();
    let user = find_user(conn, user_id)?;
    let code = new_recovery_code();
    let salt = new_salt();
    let hash = hash_password(&normalize_recovery(&code), &salt);
    conn.execute(
        "UPDATE users SET recovery_hash = ?1, recovery_salt = ?2 WHERE id = ?3",
        params![hash, salt, user_id],
    )
    .map_err(db_err)?;
    log_event(
        conn,
        &actor,
        "create_recovery_code",
        "user",
        Some(user_id),
        &format!("Recovery code for '{}'", user.name),
    )?;
    Ok(code)
}

/// Set a new password with a one-time recovery code. The code is cleared after use.
pub fn recover_password(
    conn: &mut Connection,
    name: &str,
    code: &str,
    new_password: &str,
) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() || code.trim().is_empty() {
        return Err("Enter your user name and recovery code.".into());
    }
    let row: Option<(i64, String, String, String, i64)> = conn
        .query_row(
            "SELECT id, name, recovery_hash, recovery_salt, active FROM users WHERE name = ?1",
            params![n],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (id, real_name, hash, salt, active) = match row {
        Some(v) => v,
        None => return Err("Wrong user name or recovery code.".into()),
    };
    if hash.is_empty() || !verify_password(&normalize_recovery(code), &salt, &hash) {
        return Err("Wrong user name or recovery code.".into());
    }
    if active == 0 {
        return Err("This user is switched off. Ask the owner to turn it on.".into());
    }
    check_password(new_password)?;
    let fresh_salt = new_salt();
    let fresh_hash = hash_password(new_password, &fresh_salt);
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE users SET password_hash = ?1, password_salt = ?2, recovery_hash = '', recovery_salt = '' WHERE id = ?3",
        params![fresh_hash, fresh_salt, id],
    )
    .map_err(db_err)?;
    log_event(
        &tx,
        &real_name,
        "recover_password",
        "user",
        Some(id),
        &format!("Password reset with recovery code for '{}'", real_name),
    )?;
    tx.commit().map_err(db_err)?;
    Ok(())
}

// ---------------- App settings and update check ----------------

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(db_err)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(db_err)?;
    Ok(())
}

pub fn valid_update_url(url: &str) -> Result<String, String> {
    let t = url.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    if !t.starts_with("https://") {
        return Err("Update page address must start with https://".into());
    }
    if t.chars().count() > 300 || t.chars().any(|c| c.is_whitespace()) {
        return Err("Update page address is not valid.".into());
    }
    Ok(t.to_string())
}

pub fn set_update_url(conn: &Connection, url: &str) -> Result<String, String> {
    let actor = current_user();
    let clean = valid_update_url(url)?;
    set_setting(conn, "update_url", &clean)?;
    log_event(
        conn,
        &actor,
        "set",
        "setting",
        None,
        if clean.is_empty() {
            "Update page address cleared"
        } else {
            "Update page address set"
        },
    )?;
    Ok(clean)
}

pub fn update_info(conn: &Connection, current_version: &str) -> Result<UpdateInfo, String> {
    let url = get_setting(conn, "update_url")?.unwrap_or_default();
    let message = if url.is_empty() {
        "No update page is set. The owner can set it in Users and Settings.".to_string()
    } else {
        format!(
            "You are on version {}. Open the update page to look for a newer version. ZledgerCraft never downloads or installs an update by itself.",
            current_version
        )
    };
    Ok(UpdateInfo {
        current_version: current_version.to_string(),
        update_url: url,
        message,
    })
}

// ---------------- App settings ----------------

pub const DEFAULT_IDLE_MINUTES: i64 = 15;
pub const MIN_IDLE_MINUTES: i64 = 5;
pub const MAX_IDLE_MINUTES: i64 = 120;
pub const DEFAULT_AUTO_BACKUP_KEEP: i64 = 5;
pub const MIN_AUTO_BACKUP_KEEP: i64 = 1;
pub const MAX_AUTO_BACKUP_KEEP: i64 = 20;
pub const DEFAULT_AUTO_BACKUP_HOURS: i64 = 0;
pub const MAX_AUTO_BACKUP_HOURS: i64 = 24;

pub fn idle_minutes(conn: &Connection) -> Result<i64, String> {
    let v = get_setting(conn, "idle_minutes")?
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(DEFAULT_IDLE_MINUTES);
    if (MIN_IDLE_MINUTES..=MAX_IDLE_MINUTES).contains(&v) {
        Ok(v)
    } else {
        Ok(DEFAULT_IDLE_MINUTES)
    }
}

pub fn auto_backup_keep(conn: &Connection) -> Result<i64, String> {
    let v = get_setting(conn, "auto_backup_keep")?
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(DEFAULT_AUTO_BACKUP_KEEP);
    if (MIN_AUTO_BACKUP_KEEP..=MAX_AUTO_BACKUP_KEEP).contains(&v) {
        Ok(v)
    } else {
        Ok(DEFAULT_AUTO_BACKUP_KEEP)
    }
}

/// Hours between backups while the app stays open. 0 means on exit only.
pub fn auto_backup_hours(conn: &Connection) -> Result<i64, String> {
    let v = get_setting(conn, "auto_backup_hours")?
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(DEFAULT_AUTO_BACKUP_HOURS);
    if (0..=MAX_AUTO_BACKUP_HOURS).contains(&v) {
        Ok(v)
    } else {
        Ok(DEFAULT_AUTO_BACKUP_HOURS)
    }
}

/// True when the owner turned on sharing the books on the local network.
pub fn lan_share(conn: &Connection) -> Result<bool, String> {
    Ok(get_setting(conn, "lan_share")?
        .map(|v| v.trim() == "1")
        .unwrap_or(false))
}

pub fn set_lan_share(conn: &Connection, enabled: bool, actor: &str) -> Result<(), String> {
    set_setting(conn, "lan_share", if enabled { "1" } else { "0" })?;
    log_event(
        conn,
        actor,
        "set",
        "setting",
        None,
        if enabled {
            "LAN sharing on"
        } else {
            "LAN sharing off"
        },
    )?;
    Ok(())
}

pub fn app_settings(conn: &Connection) -> Result<AppSettings, String> {
    Ok(AppSettings {
        idle_minutes: idle_minutes(conn)?,
        auto_backup_keep: auto_backup_keep(conn)?,
        auto_backup_hours: auto_backup_hours(conn)?,
    })
}

pub fn set_app_settings(
    conn: &Connection,
    idle: i64,
    keep: i64,
    hours: i64,
) -> Result<AppSettings, String> {
    let actor = current_user();
    if !(MIN_IDLE_MINUTES..=MAX_IDLE_MINUTES).contains(&idle) {
        return Err(format!(
            "Idle lock must be between {} and {} minutes.",
            MIN_IDLE_MINUTES, MAX_IDLE_MINUTES
        ));
    }
    if !(MIN_AUTO_BACKUP_KEEP..=MAX_AUTO_BACKUP_KEEP).contains(&keep) {
        return Err(format!(
            "Auto-backup copies kept must be between {} and {}.",
            MIN_AUTO_BACKUP_KEEP, MAX_AUTO_BACKUP_KEEP
        ));
    }
    if !(0..=MAX_AUTO_BACKUP_HOURS).contains(&hours) {
        return Err(format!(
            "Scheduled backup hours must be between 0 and {} (0 is off).",
            MAX_AUTO_BACKUP_HOURS
        ));
    }
    set_setting(conn, "idle_minutes", &idle.to_string())?;
    set_setting(conn, "auto_backup_keep", &keep.to_string())?;
    set_setting(conn, "auto_backup_hours", &hours.to_string())?;
    log_event(
        conn,
        &actor,
        "set",
        "setting",
        None,
        &format!(
            "Idle lock {} min, keep {} auto backups, scheduled backup every {} h",
            idle, keep, hours
        ),
    )?;
    Ok(AppSettings {
        idle_minutes: idle,
        auto_backup_keep: keep,
        auto_backup_hours: hours,
    })
}

// ---------------- Session idle check ----------------

/// Returns true when the last activity is older than the idle limit.
pub fn session_idle(last_active: std::time::Instant, minutes: i64) -> bool {
    let limit = (minutes.max(1) as u64) * 60;
    last_active.elapsed().as_secs() >= limit
}
