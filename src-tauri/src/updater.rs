//! Update check and install from GitHub Releases.
//!
//! The app reads the latest release of `minatolun-dotcom/ZledgerCraft` from
//! the GitHub API. If the release is newer than this app, the owner can
//! download the file for this computer from GitHub and install it. The file
//! is checked with its SHA-256 checksum from the release before it is used.
//!
//! Linux (AppImage): the new AppImage replaces the running AppImage file.
//! Windows: the installer is downloaded to the app data `updates/` folder and
//! started. Other systems: the file is downloaded to `updates/`.

use crate::commands::AppState;
use crate::models::{UpdateInfo, UpdateInstallResult};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const API_URL: &str = "https://api.github.com/repos/minatolun-dotcom/ZledgerCraft/releases/latest";
pub const API_LIST_URL: &str = "https://api.github.com/repos/minatolun-dotcom/ZledgerCraft/releases?per_page=20";
pub const RELEASES_PAGE: &str = "https://github.com/minatolun-dotcom/ZledgerCraft/releases";

/// True for an update address the app may use. Public updates use HTTPS.
/// A loopback address is also allowed so a test server can act as GitHub.
pub fn allowed_update_url(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("https://") && u.len() > "https://".len())
        || u.starts_with("http://127.0.0.1:")
        || u.starts_with("http://127.0.0.1/")
        || u.starts_with("http://localhost:")
        || u.starts_with("http://localhost/")
}

/// Address of the release API. `beta` reads the release list, which includes
/// pre-releases. `ZC_UPDATE_API_URL` can point to a loopback test server.
/// Other values are ignored.
fn api_url(beta: bool) -> String {
    match std::env::var("ZC_UPDATE_API_URL") {
        Ok(v) if allowed_update_url(&v) => v,
        _ if beta => API_LIST_URL.to_string(),
        _ => API_URL.to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Asset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Release {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// The platform name used to pick a release file.
pub fn platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// Strip a leading `v` from a release tag: `v2.21.0` -> `2.21.0`.
pub fn version_of(tag: &str) -> String {
    let t = tag.trim();
    let t = t.strip_prefix('v').or_else(|| t.strip_prefix('V')).unwrap_or(t);
    t.to_string()
}

fn version_parts(version: &str) -> Option<(Vec<u64>, Vec<String>)> {
    let mut split = version.splitn(2, ['-', '+']);
    let core = split.next().unwrap_or("");
    if core.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in core.split('.') {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out.push(part.parse::<u64>().ok()?);
    }
    while out.len() < 3 {
        out.push(0);
    }
    let pre = split
        .next()
        .filter(|s| !s.is_empty())
        .map(|s| s.split(['+', '.']).map(|p| p.to_string()).collect())
        .unwrap_or_default();
    Some((out, pre))
}

fn compare_pre(a: &[String], b: &[String]) -> Ordering {
    // A version without a suffix is newer than one with a suffix.
    if a.is_empty() && b.is_empty() {
        return Ordering::Equal;
    }
    if a.is_empty() {
        return Ordering::Greater;
    }
    if b.is_empty() {
        return Ordering::Less;
    }
    for (x, y) in a.iter().zip(b.iter()) {
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(nx), Ok(ny)) => nx.cmp(&ny),
            _ => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// True when `latest` is a valid version and is newer than `current`.
/// A plain version is newer than a pre-release of the same version.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (version_parts(latest), version_parts(current)) {
        (Some((core_a, pre_a)), Some((core_b, pre_b))) => match core_a.cmp(&core_b) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => compare_pre(&pre_a, &pre_b) == Ordering::Greater,
        },
        _ => false,
    }
}

/// Read the `sha256:` digest field of a release asset. Other kinds give None.
pub fn digest_sha256(digest: &str) -> Option<String> {
    let rest = digest.trim().strip_prefix("sha256:")?;
    let hex = rest.trim();
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

/// Pick the release file for this computer.
pub fn pick_asset(assets: &[Asset], platform: &str) -> Option<Asset> {
    let matches = |a: &&Asset| {
        let n = a.name.to_ascii_lowercase();
        match platform {
            "linux" => n.ends_with(".appimage"),
            "windows" => n.ends_with("-setup.exe") || n.ends_with(".exe"),
            _ => false,
        }
    };
    let found: Vec<&Asset> = assets.iter().filter(matches).collect();
    if found.is_empty() {
        return None;
    }
    if platform == "windows" {
        if let Some(setup) = found
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
        {
            return Some((*setup).clone());
        }
    }
    let ours = found
        .iter()
        .find(|a| a.name.to_ascii_lowercase().starts_with("zledgercraft"));
    ours.or_else(|| found.first()).map(|a| (*a).clone())
}

pub fn parse_release(json: &str) -> Result<Release, String> {
    let release: Release =
        serde_json::from_str(json).map_err(|_| "GitHub sent an answer the app could not read.".to_string())?;
    if release.tag_name.trim().is_empty() {
        return Err("GitHub sent a release without a version tag.".into());
    }
    Ok(release)
}

/// Read the first release with a version tag from a release list (beta channel).
pub fn parse_release_list(json: &str) -> Result<Release, String> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|_| "GitHub sent an answer the app could not read.".to_string())?;
    let list = value
        .as_array()
        .ok_or_else(|| "GitHub sent an answer the app could not read.".to_string())?;
    for item in list {
        if item.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) {
            continue;
        }
        if let Some(tag) = item.get("tag_name").and_then(|t| t.as_str()) {
            if !tag.trim().is_empty() {
                if let Ok(release) = serde_json::from_value::<Release>(item.clone()) {
                    return Ok(release);
                }
            }
        }
    }
    Err("GitHub has no published ZledgerCraft release yet.".into())
}

/// Read a single release object or a release list.
pub fn parse_release_any(json: &str) -> Result<Release, String> {
    if json.trim_start().starts_with('[') {
        parse_release_list(json)
    } else {
        parse_release(json)
    }
}

/// Build the update status shown in the app from one GitHub release.
pub fn build_info(release: &Release, current: &str, platform: &str) -> UpdateInfo {
    let latest = version_of(&release.tag_name);
    let release_url = if release.html_url.starts_with("https://github.com/") {
        release.html_url.clone()
    } else {
        RELEASES_PAGE.to_string()
    };
    let asset = pick_asset(&release.assets, platform);
    let parsed = version_parts(&latest).is_some();
    let newer = parsed && is_newer(&latest, current);
    let (asset_name, asset_size) = match &asset {
        Some(a) => (a.name.clone(), a.size),
        None => (String::new(), 0),
    };
    let message = if !parsed {
        format!(
            "Could not read the release version on GitHub (tag '{}'). Open the release page to look for a newer version.",
            release.tag_name
        )
    } else if newer && asset.is_some() {
        format!("Version {} is available on GitHub. You have {}.", latest, current)
    } else if newer {
        format!(
            "Version {} is available on GitHub, but the release has no file for this computer. Open the release page.",
            latest
        )
    } else {
        format!(
            "You are up to date. The newest GitHub release is {} (you have {}).",
            latest, current
        )
    };
    UpdateInfo {
        current_version: current.to_string(),
        latest_version: latest,
        update_available: newer,
        release_url,
        release_name: release.name.clone(),
        asset_name,
        asset_size,
        message,
        rollback_available: previous_available(),
    }
}

fn fetch_release_from(api_url: &str, user_agent: &str) -> Result<Release, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Could not start the update check: {}", e))?;
    let resp = client
        .get(api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| "Could not reach GitHub. Check the internet connection and try again.".to_string())?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Err("GitHub has no published ZledgerCraft release yet.".into());
    }
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("GitHub refused the update check for now (rate limit). Try again later.".into());
    }
    if !status.is_success() {
        return Err(format!("GitHub answered with status {}.", status.as_u16()));
    }
    let text = resp
        .text()
        .map_err(|_| "Could not read the answer from GitHub.".to_string())?;
    parse_release_any(&text)
}

/// Read the latest GitHub release. `beta` also offers pre-releases.
pub fn fetch_release(current: &str, beta: bool) -> Result<Release, String> {
    let url = api_url(beta);
    if !allowed_update_url(&url) {
        return Err("The update address must start with https://".into());
    }
    fetch_release_from(&url, &format!("ZledgerCraft/{}", current))
}

/// Status shown before the user asks for a GitHub check.
pub fn idle_info(current: &str) -> UpdateInfo {
    UpdateInfo {
        current_version: current.to_string(),
        latest_version: String::new(),
        update_available: false,
        release_url: String::new(),
        release_name: String::new(),
        asset_name: String::new(),
        asset_size: 0,
        message: "Click Check for Updates to look at GitHub Releases.".to_string(),
        rollback_available: previous_available(),
    }
}

/// Check GitHub Releases and return the status for the update panel.
pub fn check_remote(current: &str, beta: bool) -> Result<UpdateInfo, String> {
    let release = fetch_release(current, beta)?;
    Ok(build_info(&release, current, platform()))
}

/// The web address of the latest release page on GitHub.
pub fn latest_release_page(current: &str, beta: bool) -> Result<String, String> {
    let release = fetch_release(current, beta)?;
    let url = release.html_url;
    if url.starts_with("https://github.com/minatolun-dotcom/ZledgerCraft/") {
        Ok(url)
    } else {
        Ok(RELEASES_PAGE.to_string())
    }
}

/// Download a release file. HTTPS only, or a loopback test server.
pub fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    if !allowed_update_url(url) {
        return Err("The update file address must start with https://".into());
    }
    download_file_any(url, dest)
}

pub(crate) fn download_file_any(url: &str, dest: &Path) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("ZledgerCraft/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| format!("Could not start the download: {}", e))?;
    let mut resp = client.get(url).send().map_err(|_| {
        "Could not reach GitHub to download the update. Check the internet connection and try again."
            .to_string()
    })?;
    if !resp.status().is_success() {
        return Err(format!(
            "GitHub answered with status {} for the update file.",
            resp.status().as_u16()
        ));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("Could not write the update file: {}", e))?;
    std::io::copy(&mut resp, &mut file)
        .map_err(|_| "The download stopped before it was complete.".to_string())?;
    file.sync_all().ok();
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Check the file size and SHA-256 checksum of a downloaded update.
pub fn verify_file(path: &Path, expected_size: u64, expected_sha256: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if expected_size > 0 && meta.len() != expected_size {
        return Err(format!(
            "The update file has the wrong size ({} bytes instead of {}).",
            meta.len(),
            expected_size
        ));
    }
    if expected_sha256.is_empty() {
        return Err(
            "The release has no SHA-256 checksum, so the update was not installed. Open the release page."
                .into(),
        );
    }
    let got = sha256_file(path)?;
    if !got.eq_ignore_ascii_case(expected_sha256) {
        return Err(
            "The update file failed the SHA-256 checksum check. The update was not installed.".into(),
        );
    }
    Ok(got)
}

fn safe_file_name(name: &str) -> Result<String, String> {
    let t = name.trim();
    if t.is_empty()
        || t.len() > 200
        || t.starts_with('.')
        || t.contains('/')
        || t.contains('\\')
        || t.contains("..")
        || !t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("The release file name is not safe.".into());
    }
    Ok(t.to_string())
}

fn set_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// The running AppImage file, when the app runs from an AppImage.
fn current_appimage() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        std::env::var("APPIMAGE")
            .ok()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Hidden file that holds the AppImage from before the last update.
pub fn backup_path(target: &Path) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let stem = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("ZledgerCraft.AppImage");
    parent.join(format!(".{}.old", stem))
}

/// True when the app can put the previous AppImage back in place.
pub fn previous_available() -> bool {
    current_appimage()
        .map(|p| backup_path(&p).is_file())
        .unwrap_or(false)
}

/// Put the new AppImage in place of the current AppImage file. The old file
/// is kept as `.<name>.old` so the user can roll back.
#[cfg(target_os = "linux")]
pub fn replace_file(new_file: &Path, target: &Path, expected_sha256: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "The app file path is not valid.".to_string())?;
    let stem = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("ZledgerCraft.AppImage");
    let tmp = parent.join(format!(".{}.new", stem));
    let _ = std::fs::remove_file(&tmp);
    std::fs::copy(new_file, &tmp).map_err(|e| format!("{}", e))?;
    set_executable(&tmp);
    let got = match sha256_file(&tmp) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    if !got.eq_ignore_ascii_case(expected_sha256) {
        let _ = std::fs::remove_file(&tmp);
        return Err("the copied file failed the checksum check".into());
    }
    let backup = backup_path(target);
    let _ = std::fs::remove_file(&backup);
    if target.exists() {
        if let Err(e) = std::fs::rename(target, &backup) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("could not keep the old app file: {}", e));
        }
    }
    if let Err(e) = std::fs::rename(&tmp, target) {
        let _ = std::fs::rename(&backup, target);
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}", e));
    }
    Ok(())
}

/// Put the saved AppImage back in place of the current one.
#[cfg(target_os = "linux")]
pub fn rollback_file(target: &Path) -> Result<(), String> {
    let backup = backup_path(target);
    if !backup.is_file() {
        return Err("There is no previous version to roll back to.".into());
    }
    let parent = target
        .parent()
        .ok_or_else(|| "The app file path is not valid.".to_string())?;
    let stem = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("ZledgerCraft.AppImage");
    let held = parent.join(format!(".{}.rolled", stem));
    let _ = std::fs::remove_file(&held);
    if target.exists() {
        std::fs::rename(target, &held).map_err(|e| format!("Could not move the current app file: {}", e))?;
    }
    if let Err(e) = std::fs::rename(&backup, target) {
        let _ = std::fs::rename(&held, target);
        return Err(format!("Could not put the previous version back: {}", e));
    }
    set_executable(target);
    let _ = std::fs::remove_file(&held);
    Ok(())
}

/// Put the previous AppImage back in place after an update.
pub fn rollback(state: &AppState, actor: &str) -> Result<UpdateInstallResult, String> {
    #[allow(unused_variables)]
    let target = current_appimage();
    #[cfg(target_os = "linux")]
    {
        let target = target.ok_or_else(|| {
            "Roll back works only for the Linux AppImage. Open the release page to download an older version."
                .to_string()
        })?;
        rollback_file(&target)?;
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let detail = "Previous ZledgerCraft version put back";
        let _ = crate::auth::log_app_event(&conn, actor, "rollback_update", "app", detail);
        Ok(UpdateInstallResult {
            version: String::new(),
            installed: true,
            needs_restart: true,
            path: target.display().to_string(),
            sha256: String::new(),
            message: "The previous version was put back. Restart the app to use it.".into(),
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (target, state, actor);
        Err("Roll back is only for the Linux AppImage. Open the release page to download an older version."
            .to_string())
    }
}

/// Download and install the newest GitHub release. Caller sets the audit user.
pub fn install(app: &AppHandle, state: &AppState, actor: &str) -> Result<UpdateInstallResult, String> {
    let current = env!("CARGO_PKG_VERSION");
    let beta = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        crate::auth::update_beta_channel(&conn)?
    };
    let release = fetch_release(current, beta)?;
    let latest = version_of(&release.tag_name);
    if !is_newer(&latest, current) {
        return Err(format!("You already have the newest version ({}).", current));
    }
    let asset = pick_asset(&release.assets, platform()).ok_or_else(|| {
        "This release has no file for this computer. Open the release page.".to_string()
    })?;
    let sha = asset
        .digest
        .as_deref()
        .and_then(digest_sha256)
        .ok_or_else(|| {
            "The release has no SHA-256 checksum, so the update was not installed. Open the release page."
                .to_string()
        })?;
    let file_name = safe_file_name(&asset.name)?;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::db::secure_dir(&dir);
    let download = dir.join(format!("{}.part", file_name));
    let _ = std::fs::remove_file(&download);
    download_file(&asset.browser_download_url, &download)?;
    let sha_got = match verify_file(&download, asset.size, &sha) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&download);
            return Err(e);
        }
    };
    let final_path = dir.join(&file_name);
    let _ = std::fs::remove_file(&final_path);
    std::fs::rename(&download, &final_path)
        .map_err(|e| format!("Could not save the update file: {}", e))?;
    set_executable(&final_path);
    let mut installed = false;
    let mut needs_restart = false;
    let mut path = final_path.clone();
    #[allow(unused_mut, unused_assignments)]
    let mut message;

    #[cfg(target_os = "linux")]
    {
        let appimage = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty());
        if let Some(target) = appimage {
            let target_path = std::path::PathBuf::from(&target);
            match replace_file(&final_path, &target_path, &sha) {
                Ok(()) => {
                    installed = true;
                    needs_restart = true;
                    path = target_path;
                    message = format!(
                        "ZledgerCraft {} was installed. Restart the app to use it.",
                        latest
                    );
                }
                Err(e) => {
                    message = format!(
                        "The update was downloaded to {}, but the app file could not be replaced: {}. Close the app and run the new file yourself.",
                        final_path.display(),
                        e
                    );
                }
            }
        } else {
            message = format!(
                "ZledgerCraft {} was downloaded to {}. Run it in place of the old app.",
                latest,
                final_path.display()
            );
        }
    }

    #[cfg(target_os = "windows")]
    {
        match std::process::Command::new(&final_path).spawn() {
            Ok(_) => {
                installed = true;
                message = format!(
                    "The installer for ZledgerCraft {} was started. Follow the steps in the installer window.",
                    latest
                );
            }
            Err(e) => {
                message = format!(
                    "ZledgerCraft {} was downloaded to {}, but the installer did not start: {}. Open the file yourself.",
                    latest,
                    final_path.display(),
                    e
                );
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        message = format!(
            "ZledgerCraft {} was downloaded to {}.",
            latest,
            final_path.display()
        );
    }

    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let detail = format!("ZledgerCraft {} update downloaded", latest);
        let _ = crate::auth::log_app_event(&conn, actor, "install_update", "app", &detail);
    }
    Ok(UpdateInstallResult {
        version: latest,
        installed,
        needs_restart,
        path: path.display().to_string(),
        sha256: sha_got,
        message,
    })
}
