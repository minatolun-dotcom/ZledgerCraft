//! Local network (LAN) sharing.
//!
//! When the owner turns on sharing, the desktop app starts a small HTTP server
//! on port 48120. Other computers in the same local network open
//! `http://<host-ip>:48120/` in a browser and get the same screens. Every
//! client signs in with its own user and gets its own session token, carried
//! in an HttpOnly cookie. The database stays on the host and every write still
//! goes through the same command bodies and the same database lock.
//!
//! The traffic is plain HTTP. Share only on a trusted local network.

use crate::commands::{self, AppState};
use crate::lan_dispatch;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Fixed port for the LAN web server.
pub const LAN_PORT: u16 = 48120;
const COOKIE_NAME: &str = "zc_token";
const MAX_HEADER: usize = 64 * 1024;
const MAX_BODY: usize = 32 * 1024 * 1024;

/// Web addresses other computers in the local network can open.
pub fn local_urls(port: u16) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        // A UDP connect sends no packet. It only asks the system which local
        // address the computer would use to reach the network.
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip();
                if !ip.is_loopback() && !ip.is_unspecified() {
                    out.push(format!("http://{}:{}/", ip, port));
                }
            }
        }
    }
    out
}

/// Start the LAN server. Does nothing if it is already running.
pub fn start(state: &AppState, app: &AppHandle, port: u16) -> Result<(), String> {
    stop(state, port);
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|_| format!("Cannot share the books: port {} is already in use on this computer.", port))?;
    let flag = Arc::new(AtomicBool::new(false));
    let worker_flag = flag.clone();
    let handle = app.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if worker_flag.load(Ordering::SeqCst) {
                break;
            }
            match stream {
                Ok(stream) => {
                    let h = handle.clone();
                    std::thread::spawn(move || {
                        let _ = serve(&h, stream);
                    });
                }
                Err(_) => break,
            }
        }
    });
    let mut handle = state.lan.lock().map_err(|e| e.to_string())?;
    handle.stop = Some(flag);
    handle.error.clear();
    Ok(())
}

/// Stop the LAN server if it is running.
pub fn stop(state: &AppState, port: u16) {
    let old = state
        .lan
        .lock()
        .ok()
        .and_then(|mut handle| handle.stop.take());
    if let Some(flag) = old {
        flag.store(true, Ordering::SeqCst);
        // Wake the blocking accept call so the thread can end.
        let _ = TcpStream::connect(("127.0.0.1", port));
    }
}

fn fresh_token() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    if SystemRandom::new().fill(&mut bytes).is_err() {
        // Almost never happens. Keep the value hard to guess with the clock.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        return format!("{:032x}", nanos);
    }
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn valid_token(token: &str) -> bool {
    token.len() == 32 && token.chars().all(|c| c.is_ascii_hexdigit())
}

/// Read the session token from a Cookie header value.
pub fn cookie_token(cookie: &str) -> Option<String> {
    for part in cookie.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&format!("{}=", COOKIE_NAME)) {
            let value = value.trim();
            if valid_token(value) {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn mime_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".woff") {
        "font/woff"
    } else {
        "application/octet-stream"
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    extra: &[(String, String)],
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n",
        status,
        reason,
        content_type,
        body.len()
    );
    for (k, v) in extra {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn json_error(message: &str) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let body = json!({ "ok": false, "error": message }).to_string();
    (
        400,
        vec![
            (
                "Content-Type".to_string(),
                "application/json; charset=utf-8".to_string(),
            ),
            ("Cache-Control".to_string(), "no-store".to_string()),
        ],
        body.into_bytes(),
    )
}

/// Handle one `/api/<cmd>` call. Returns the status, extra headers and body.
/// `cookie_token` is the session token from the request cookie, if any.
pub fn api_core(
    state: &AppState,
    app: Option<&AppHandle>,
    cookie_token: Option<&str>,
    cmd: &str,
    body: &[u8],
) -> (u16, Vec<(String, String)>, Vec<u8>) {
    api_core_from(state, app, cookie_token, cmd, body, None)
}

/// Same as `api_core`, with the address of the client computer.
pub fn api_core_from(
    state: &AppState,
    app: Option<&AppHandle>,
    cookie_token: Option<&str>,
    cmd: &str,
    body: &[u8],
    client: Option<&str>,
) -> (u16, Vec<(String, String)>, Vec<u8>) {
    if !cmd.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return json_error("The request was not valid.");
    }
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return json_error("The request was not valid."),
    };
    let args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
    if !args.is_object() {
        return json_error("The request was not valid.");
    }
    let starts_session = matches!(cmd, "login" | "setup_owner");
    let token = match cookie_token {
        Some(t) if valid_token(t) => t.to_string(),
        _ => fresh_token(),
    };
    let result = commands::with_request(&token, client.unwrap_or(""), || {
        lan_dispatch::dispatch(app, state, cmd, &args)
    });
    let mut headers = vec![
        (
            "Content-Type".to_string(),
            "application/json; charset=utf-8".to_string(),
        ),
        ("Cache-Control".to_string(), "no-store".to_string()),
    ];
    let (status, ok, payload) = match result {
        Ok(value) => (200u16, true, json!({ "ok": true, "data": value }).to_string()),
        Err(err) => {
            let status = if err == "Sign in to continue."
                || err.starts_with("The screen was locked after no activity")
            {
                401
            } else if err.starts_with("Unknown action") {
                404
            } else {
                400
            };
            (status, false, json!({ "ok": false, "error": err }).to_string())
        }
    };
    if ok && starts_session {
        headers.push((
            "Set-Cookie".to_string(),
            format!("{}={}; HttpOnly; SameSite=Strict; Path=/", COOKIE_NAME, token),
        ));
    }
    if cmd == "logout" {
        headers.push((
            "Set-Cookie".to_string(),
            format!(
                "{}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
                COOKIE_NAME
            ),
        ));
    }
    (status, headers, payload.into_bytes())
}

fn serve(app: &AppHandle, mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_header_end(&buf) {
            header_end = pos;
            break;
        }
        if buf.len() > MAX_HEADER {
            return write_response(
                &mut stream,
                431,
                "text/plain; charset=utf-8",
                &[],
                b"Request header is too large.",
            );
        }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut content_length: usize = 0;
    let mut cookie = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            if key == "content-length" {
                content_length = v.trim().parse().unwrap_or(0);
            } else if key == "cookie" {
                cookie = v.trim().to_string();
            }
        }
    }
    if content_length > MAX_BODY {
        return write_response(
            &mut stream,
            413,
            "text/plain; charset=utf-8",
            &[],
            b"Request is too large.",
        );
    }
    let mut body: Vec<u8> = buf[header_end + 4..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_length);

    let path = target.split('?').next().unwrap_or("/");
    if path.starts_with("/api/") {
        if method != "POST" {
            return write_response(
                &mut stream,
                405,
                "application/json; charset=utf-8",
                &[("Cache-Control".to_string(), "no-store".to_string())],
                b"{\"ok\":false,\"error\":\"Use POST for this address.\"}",
            );
        }
        let token = cookie_token(&cookie);
        let state = app.state::<AppState>();
        let peer = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
        let (status, headers, out) = api_core_from(
            state.inner(),
            Some(app),
            token.as_deref(),
            &path[5..],
            &body,
            Some(&peer),
        );
        write_response(&mut stream, status, "application/json; charset=utf-8", &headers, &out)
    } else if method == "GET" || method == "HEAD" {
        let clean = path.trim_start_matches('/');
        let resolver = app.asset_resolver();
        let mut asset = resolver.get(clean.to_string());
        let mut mime = mime_for(clean);
        if asset.is_none() && !clean.contains('.') {
            // Single-page app: unknown page paths get index.html.
            asset = resolver.get("index.html".to_string());
            mime = "text/html; charset=utf-8";
        }
        match asset {
            Some(a) => {
                let content_type = if a.mime_type.is_empty() {
                    mime.to_string()
                } else if a.mime_type.starts_with("text/") && !a.mime_type.contains("charset") {
                    format!("{}; charset=utf-8", a.mime_type)
                } else {
                    a.mime_type.clone()
                };
                let out: &[u8] = if method == "HEAD" { b"" } else { &a.bytes };
                let headers = vec![("Cache-Control".to_string(), "no-store".to_string())];
                write_response(&mut stream, 200, &content_type, &headers, out)
            }
            None => write_response(
                &mut stream,
                404,
                "text/plain; charset=utf-8",
                &[],
                b"Not found.",
            ),
        }
    } else {
        write_response(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            &[],
            b"Use GET or POST.",
        )
    }
}
