//! Local Wi-Fi remote web control for CX Downloader.
//! Serves a responsive mobile-friendly dark glassmorphic web dashboard
//! allowing users to monitor speeds, pause/resume downloads, and add links from phone or LAN.
//!
//! Security hardening:
//! - Binds to `127.0.0.1` by default (`lan_access = false`); opt-in `0.0.0.0` for Wi-Fi/LAN.
//! - Requires a per-install/user PIN via the `X-CX-Token` header on all `/api/*` endpoints.
//! - Rejects `POST` requests without `Content-Type: application/json` and never emits wildcard CORS.
//! - Reads full HTTP frames up to `Content-Length` with timeouts and size caps.
//! - Escapes all dynamic text in the dashboard UI to prevent XSS.

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, Notify};

const MAX_REQ_BYTES: usize = 64 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Persistent configuration for the Local Remote Web Dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteConfig {
    pub enabled: bool,
    pub port: u16,
    /// When false, binds only to `127.0.0.1`. When true, binds `0.0.0.0` for Wi-Fi devices.
    pub lan_access: bool,
    /// Access PIN / bearer token required for all `/api/*` requests.
    pub pin: String,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 8765,
            lan_access: false,
            pin: generate_pin(),
        }
    }
}

/// Generates a 6-digit numeric PIN for first-run configuration.
pub fn generate_pin() -> String {
    let nanos = chrono::Local::now().timestamp_nanos_opt().unwrap_or(123456) as u64;
    let pid = std::process::id() as u64;
    let mixed = nanos
        .wrapping_mul(6364136223846793005)
        .wrapping_add(pid.wrapping_mul(1442695040888963407));
    format!("{:06}", (mixed >> 16) % 1_000_000)
}

/// Download item snapshot transmitted to the remote web UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteDownloadItem {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub progress_percent: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
}

/// Incoming control action dispatched from the remote web UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RemoteAction {
    AddDownload { url: String },
    Pause { id: u64 },
    Resume { id: u64 },
    Delete { id: u64 },
    StartQueue,
    StopQueue,
}

/// Shared remote state between the egui app and the background HTTP server.
#[derive(Clone)]
pub struct RemoteServerHandle {
    pub running: Arc<AtomicBool>,
    pub config: RemoteConfig,
    pub bound_addr: Arc<std::sync::Mutex<Option<SocketAddr>>>,
    pub last_error: Arc<std::sync::Mutex<Option<String>>>,
    pub items: Arc<Mutex<Vec<RemoteDownloadItem>>>,
    pub action_tx: tokio::sync::mpsc::UnboundedSender<RemoteAction>,
    shutdown: Arc<Notify>,
}

impl RemoteServerHandle {
    /// Cleanly stops the background listener task.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.shutdown.notify_waiters();
    }

    /// URL a user can open in a browser to access the dashboard.
    pub fn dashboard_url(&self) -> String {
        let host = if self.config.lan_access {
            get_local_ip()
        } else {
            "127.0.0.1".to_string()
        };
        format!("http://{host}:{}", self.config.port)
    }
}

/// Launches the hardened remote web server task on the provided Tokio runtime.
pub fn start_remote_server(
    rt: &tokio::runtime::Runtime,
    mut config: RemoteConfig,
    items: Arc<Mutex<Vec<RemoteDownloadItem>>>,
    action_tx: tokio::sync::mpsc::UnboundedSender<RemoteAction>,
) -> RemoteServerHandle {
    config.port = config.port.max(1024);
    if config.pin.trim().is_empty() {
        config.pin = generate_pin();
    }
    let running = Arc::new(AtomicBool::new(true));
    let shutdown = Arc::new(Notify::new());
    let bound_addr = Arc::new(std::sync::Mutex::new(None));
    let last_error = Arc::new(std::sync::Mutex::new(None));

    let handle = RemoteServerHandle {
        running: running.clone(),
        config: config.clone(),
        bound_addr: bound_addr.clone(),
        last_error: last_error.clone(),
        items: items.clone(),
        action_tx: action_tx.clone(),
        shutdown: shutdown.clone(),
    };

    rt.spawn(async move {
        let bind_ip = if config.lan_access {
            [0, 0, 0, 0]
        } else {
            [127, 0, 0, 1]
        };
        let addr = SocketAddr::from((bind_ip, config.port));
        let listener = match TcpListener::bind(addr).await {
            Ok(l) => {
                if let Ok(local) = l.local_addr() {
                    if let Ok(mut g) = bound_addr.lock() {
                        *g = Some(local);
                    }
                }
                l
            }
            Err(e) => {
                let msg = format!("Failed to bind remote server on {addr}: {e}");
                eprintln!("[Remote] {msg}");
                if let Ok(mut g) = last_error.lock() {
                    *g = Some(msg);
                }
                running.store(false, Ordering::SeqCst);
                return;
            }
        };

        let expected_token = Arc::new(config.pin.trim().to_string());

        loop {
            if !running.load(Ordering::SeqCst) {
                break;
            }
            let accepted = tokio::select! {
                _ = shutdown.notified() => break,
                res = listener.accept() => res,
            };
            let (socket, _) = match accepted {
                Ok(conn) => conn,
                Err(_) => continue,
            };

            let items_ref = items.clone();
            let action_tx_ref = action_tx.clone();
            let token_ref = expected_token.clone();

            tokio::spawn(async move {
                handle_client(socket, items_ref, action_tx_ref, &token_ref).await;
            });
        }
        running.store(false, Ordering::SeqCst);
    });

    handle
}

struct ParsedRequest {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl ParsedRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn read_http_request<S: AsyncReadExt + Unpin>(socket: &mut S) -> Option<ParsedRequest> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;

    loop {
        if let Some(end) = header_end {
            let body_have = buf.len().saturating_sub(end + 4);
            if body_have >= content_len {
                break;
            }
        }
        if buf.len() >= MAX_REQ_BYTES {
            return None;
        }
        let n = match tokio::time::timeout(READ_TIMEOUT, socket.read(&mut tmp)).await {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => n,
            _ => return None,
        };
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos);
                let head_str = String::from_utf8_lossy(&buf[..pos]);
                for line in head_str.lines().skip(1) {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse::<usize>().unwrap_or(0);
                            if content_len > MAX_REQ_BYTES {
                                return None;
                            }
                        }
                    }
                }
                if content_len == 0 {
                    break;
                }
            }
        }
    }

    let end = header_end?;
    let head_str = String::from_utf8_lossy(&buf[..end]);
    let mut lines = head_str.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let raw_path = parts.next()?;
    let path = raw_path.split('?').next().unwrap_or(raw_path).to_string();

    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }

    let body_start = end + 4;
    let body_end = (body_start + content_len).min(buf.len());
    let body = if body_start <= body_end {
        String::from_utf8_lossy(&buf[body_start..body_end]).to_string()
    } else {
        String::new()
    };

    Some(ParsedRequest {
        method,
        path,
        headers,
        body,
    })
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn is_authorized(req: &ParsedRequest, expected_token: &str) -> bool {
    if expected_token.is_empty() {
        return false;
    }
    if let Some(tok) = req.header("X-CX-Token") {
        if constant_time_eq(tok.trim(), expected_token) {
            return true;
        }
    }
    if let Some(auth) = req.header("Authorization") {
        if let Some(bearer) = auth.strip_prefix("Bearer ") {
            if constant_time_eq(bearer.trim(), expected_token) {
                return true;
            }
        }
    }
    false
}

fn is_json_content_type(req: &ParsedRequest) -> bool {
    req.header("Content-Type")
        .map(|ct| ct.to_ascii_lowercase().starts_with("application/json"))
        .unwrap_or(false)
}

async fn write_response<S: AsyncWriteExt + Unpin>(
    socket: &mut S,
    status: &str,
    content_type: &str,
    body: &str,
) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(resp.as_bytes()).await;
}

async fn handle_client<S: AsyncReadExt + AsyncWriteExt + Unpin>(
    mut socket: S,
    items_ref: Arc<Mutex<Vec<RemoteDownloadItem>>>,
    action_tx_ref: tokio::sync::mpsc::UnboundedSender<RemoteAction>,
    expected_token: &str,
) {
    let Some(req) = read_http_request(&mut socket).await else {
        return;
    };

    if req.method == "GET" && (req.path == "/" || req.path == "/index.html") {
        write_response(
            &mut socket,
            "200 OK",
            "text/html; charset=utf-8",
            render_dashboard_html(),
        )
        .await;
        return;
    }

    if req.path.starts_with("/api/") {
        if !is_authorized(&req, expected_token) {
            write_response(
                &mut socket,
                "401 Unauthorized",
                "application/json",
                r#"{"error":"unauthorized"}"#,
            )
            .await;
            return;
        }
        if req.method == "POST" && !is_json_content_type(&req) {
            write_response(
                &mut socket,
                "415 Unsupported Media Type",
                "application/json",
                r#"{"error":"Content-Type must be application/json"}"#,
            )
            .await;
            return;
        }
    }

    if req.method == "GET" && req.path == "/api/downloads" {
        let guard = items_ref.lock().await;
        let json = serde_json::to_string(&*guard).unwrap_or_else(|_| "[]".to_string());
        write_response(&mut socket, "200 OK", "application/json", &json).await;
    } else if req.method == "POST" && req.path == "/api/add" {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&req.body) {
            if let Some(url) = v.get("url").and_then(|u| u.as_str()) {
                let trimmed = url.trim();
                if !trimmed.is_empty() && trimmed.len() <= 4096 {
                    let _ = action_tx_ref.send(RemoteAction::AddDownload {
                        url: trimmed.to_string(),
                    });
                    write_response(&mut socket, "200 OK", "application/json", r#"{"status":"ok"}"#).await;
                    return;
                }
            }
        }
        write_response(
            &mut socket,
            "400 Bad Request",
            "application/json",
            r#"{"error":"missing url"}"#,
        )
        .await;
    } else if req.method == "POST" && req.path == "/api/action" {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&req.body) {
            let id = v.get("id").and_then(|i| i.as_u64()).unwrap_or(0);
            let act = v.get("action").and_then(|a| a.as_str()).unwrap_or("");
            match act {
                "pause" => {
                    let _ = action_tx_ref.send(RemoteAction::Pause { id });
                }
                "resume" => {
                    let _ = action_tx_ref.send(RemoteAction::Resume { id });
                }
                "delete" => {
                    let _ = action_tx_ref.send(RemoteAction::Delete { id });
                }
                _ => {
                    write_response(
                        &mut socket,
                        "400 Bad Request",
                        "application/json",
                        r#"{"error":"unknown action"}"#,
                    )
                    .await;
                    return;
                }
            }
            write_response(&mut socket, "200 OK", "application/json", r#"{"status":"ok"}"#).await;
        } else {
            write_response(
                &mut socket,
                "400 Bad Request",
                "application/json",
                r#"{"error":"invalid json"}"#,
            )
            .await;
        }
    } else if req.method == "POST" && req.path == "/api/queue" {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&req.body) {
            let act = v.get("action").and_then(|a| a.as_str()).unwrap_or("");
            if act == "start" {
                let _ = action_tx_ref.send(RemoteAction::StartQueue);
            } else if act == "stop" {
                let _ = action_tx_ref.send(RemoteAction::StopQueue);
            } else {
                write_response(
                    &mut socket,
                    "400 Bad Request",
                    "application/json",
                    r#"{"error":"unknown queue action"}"#,
                )
                .await;
                return;
            }
            write_response(&mut socket, "200 OK", "application/json", r#"{"status":"ok"}"#).await;
        } else {
            write_response(
                &mut socket,
                "400 Bad Request",
                "application/json",
                r#"{"error":"invalid json"}"#,
            )
            .await;
        }
    } else {
        write_response(&mut socket, "404 Not Found", "text/plain; charset=utf-8", "Not Found").await;
    }
}

/// Detects local network IP of this machine (e.g. 192.168.1.100).
pub fn get_local_ip() -> String {
    use std::net::UdpSocket;
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

/// Formats byte counts into human readable strings (e.g. 14.5 MB).
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Embedded responsive HTML5 + CSS glassmorphism dashboard (XSS-safe + PIN gated).
fn render_dashboard_html() -> &'static str {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no">
<title>CX Downloader Remote</title>
<style>
:root {
  --bg: #09090b; --card: rgba(255,255,255,0.04); --border: rgba(255,255,255,0.1);
  --text: #f4f4f5; --dim: #a1a1aa; --ok: #22c55e; --err: #f87171;
}
* { box-sizing: border-box; margin: 0; padding: 0; -webkit-tap-highlight-color: transparent; }
body { background: radial-gradient(ellipse 90% 40% at 50% -10%, rgba(255,255,255,0.06), transparent 70%), var(--bg); color: var(--text); font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; padding: 18px; max-width: 680px; margin: 0 auto; min-height: 100vh; }
header { display: flex; align-items: center; justify-content: space-between; padding-bottom: 14px; border-bottom: 1px solid var(--border); margin-bottom: 16px; }
.brand { display: flex; align-items: center; gap: 9px; font-weight: 700; font-size: 17px; letter-spacing: -0.02em; }
.brand-pill { font-size: 11px; font-weight: 800; padding: 3px 7px; border-radius: 6px; background: #18181f; border: 1px solid rgba(255,255,255,0.16); color: #fff; }
.badge { font-size: 11px; padding: 4px 10px; border-radius: 99px; background: rgba(34,197,94,0.15); border: 1px solid rgba(34,197,94,0.3); color: var(--ok); font-weight: 600; }
.badge.locked { background: rgba(248,113,113,0.15); border-color: rgba(248,113,113,0.3); color: var(--err); }
.card { background: var(--card); border: 1px solid var(--border); border-radius: 14px; padding: 14px; margin-bottom: 12px; backdrop-filter: blur(12px); box-shadow: 0 8px 24px rgba(0,0,0,0.35); }
.add-form { display: flex; gap: 8px; }
input[type=text], input[type=password] { flex: 1; height: 40px; background: rgba(255,255,255,0.06); border: 1px solid var(--border); border-radius: 9px; color: #fff; padding: 0 13px; font-size: 13px; transition: border-color 0.15s; }
input:focus { outline: none; border-color: rgba(255,255,255,0.38); }
button { height: 40px; padding: 0 16px; border-radius: 9px; background: #f4f4f6; border: 1px solid #ffffff; color: #09090b; font-weight: 700; font-size: 12.5px; cursor: pointer; display: flex; align-items: center; gap: 5px; transition: transform 0.12s, background 0.15s; }
button:hover { background: #ffffff; }
button:active { transform: scale(0.97); }
.queue-bar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; font-size: 12px; color: var(--dim); }
.item { background: var(--card); border: 1px solid var(--border); border-radius: 12px; padding: 13px; margin-bottom: 10px; transition: border-color 0.15s; }
.item:hover { border-color: rgba(255,255,255,0.18); }
.item-title { font-size: 13.5px; font-weight: 600; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-bottom: 7px; }
.prog-bg { width: 100%; height: 6px; border-radius: 99px; background: rgba(255,255,255,0.08); overflow: hidden; margin-bottom: 8px; }
.prog-fill { height: 100%; background: linear-gradient(90deg, #38bdf8, #34d399); border-radius: 99px; transition: width 0.3s; }
.meta { display: flex; justify-content: space-between; font-size: 11px; color: var(--dim); }
.actions { display: flex; gap: 6px; margin-top: 9px; justify-content: flex-end; }
.btn-sm { height: 29px; padding: 0 11px; font-size: 11px; font-weight: 600; border-radius: 7px; background: rgba(255,255,255,0.08); border: 1px solid rgba(255,255,255,0.14); color: #f4f4f5; }
.btn-sm:hover { background: rgba(255,255,255,0.15); }
.err { color: var(--err); font-size: 12px; margin-top: 8px; }
.hidden { display: none; }
</style>
</head>
<body>
<header>
  <div class="brand"><span class="brand-pill">CX</span><span>CX Downloader</span></div>
  <div id="statusBadge" class="badge locked">Locked</div>
</header>

<div id="authCard" class="card">
  <div style="font-size:13px;margin-bottom:8px;color:#d4d4d8;">Enter Access PIN (shown in Settings &rarr; Pro Tools)</div>
  <div class="add-form">
    <input type="password" id="pinInput" placeholder="6-digit PIN..." autocomplete="off">
    <button onclick="savePin()">Unlock</button>
  </div>
  <div id="authErr" class="err hidden"></div>
</div>

<div id="appArea" class="hidden">
  <div class="card">
    <div class="add-form">
      <input type="text" id="url" placeholder="Paste link (HTTP, Magnet, Video)...">
      <button onclick="addUrl()">Download</button>
    </div>
  </div>

  <div class="queue-bar">
    <span id="summary">Loading downloads...</span>
    <div style="display:flex;gap:6px;">
      <button class="btn-sm" onclick="queue('start')">Start All</button>
      <button class="btn-sm" onclick="queue('stop')">Pause All</button>
      <button class="btn-sm" onclick="logout()">Lock</button>
    </div>
  </div>

  <div id="list"></div>
</div>

<script>
let token = sessionStorage.getItem('cx_pin') || '';

function setLocked(errMsg) {
  document.getElementById('authCard').classList.remove('hidden');
  document.getElementById('appArea').classList.add('hidden');
  const b = document.getElementById('statusBadge');
  b.textContent = 'Locked';
  b.classList.add('locked');
  const e = document.getElementById('authErr');
  if (errMsg) { e.textContent = errMsg; e.classList.remove('hidden'); }
  else { e.classList.add('hidden'); }
}

function setUnlocked() {
  document.getElementById('authCard').classList.add('hidden');
  document.getElementById('appArea').classList.remove('hidden');
  const b = document.getElementById('statusBadge');
  b.textContent = 'Online';
  b.classList.remove('locked');
}

function savePin() {
  const v = document.getElementById('pinInput').value.trim();
  if (!v) return;
  token = v;
  sessionStorage.setItem('cx_pin', token);
  refresh();
}

function logout() {
  token = '';
  sessionStorage.removeItem('cx_pin');
  setLocked('');
}

async function apiFetch(path, opts) {
  const headers = Object.assign({ 'X-CX-Token': token }, (opts && opts.headers) || {});
  return fetch(path, Object.assign({}, opts || {}, { headers }));
}

function buildItemNode(d) {
  const item = document.createElement('div');
  item.className = 'item';

  const title = document.createElement('div');
  title.className = 'item-title';
  title.textContent = d.name || '';
  item.appendChild(title);

  const bg = document.createElement('div');
  bg.className = 'prog-bg';
  const fill = document.createElement('div');
  fill.className = 'prog-fill';
  const pct = Math.max(0, Math.min(100, Number(d.progress_percent) || 0));
  fill.style.width = pct.toFixed(1) + '%';
  bg.appendChild(fill);
  item.appendChild(bg);

  const meta = document.createElement('div');
  meta.className = 'meta';
  const left = document.createElement('span');
  const mbps = ((Number(d.speed_bytes_per_sec) || 0) / 1024 / 1024).toFixed(2);
  left.textContent = pct.toFixed(1) + '% · ' + mbps + ' MB/s';
  const right = document.createElement('span');
  right.textContent = d.status || '';
  meta.appendChild(left);
  meta.appendChild(right);
  item.appendChild(meta);

  const acts = document.createElement('div');
  acts.className = 'actions';
  const toggleBtn = document.createElement('button');
  toggleBtn.className = 'btn-sm';
  if (d.status === 'Downloading') {
    toggleBtn.textContent = 'Pause';
    toggleBtn.onclick = () => act(d.id, 'pause');
  } else {
    toggleBtn.textContent = 'Resume';
    toggleBtn.onclick = () => act(d.id, 'resume');
  }
  const delBtn = document.createElement('button');
  delBtn.className = 'btn-sm';
  delBtn.style.color = '#f87171';
  delBtn.textContent = 'Delete';
  delBtn.onclick = () => act(d.id, 'delete');
  acts.appendChild(toggleBtn);
  acts.appendChild(delBtn);
  item.appendChild(acts);
  return item;
}

async function refresh() {
  if (!token) { setLocked(''); return; }
  try {
    const res = await apiFetch('/api/downloads');
    if (res.status === 401) { setLocked('Invalid PIN. Check Settings -> Pro Tools.'); return; }
    if (!res.ok) return;
    setUnlocked();
    const data = await res.json();
    const list = document.getElementById('list');
    const totalSpeed = data.reduce((a, d) => a + (Number(d.speed_bytes_per_sec) || 0), 0);
    const speedTxt = totalSpeed > 0 ? ` · ↓ ${(totalSpeed / 1024 / 1024).toFixed(2)} MB/s` : '';
    document.getElementById('summary').textContent = `${data.length} task(s)${speedTxt}`;
    list.replaceChildren();
    if (data.length === 0) {
      const empty = document.createElement('div');
      empty.style.cssText = 'text-align:center;padding:30px;color:#71717a;font-size:13px;';
      empty.textContent = 'No downloads in queue';
      list.appendChild(empty);
      return;
    }
    for (const d of data) list.appendChild(buildItemNode(d));
  } catch (e) {}
}

async function addUrl() {
  const inp = document.getElementById('url');
  const u = inp.value.trim();
  if (!u) return;
  await apiFetch('/api/add', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ url: u })
  });
  inp.value = '';
  refresh();
}

async function act(id, action) {
  await apiFetch('/api/action', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ id, action })
  });
  refresh();
}

async function queue(action) {
  await apiFetch('/api/queue', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action })
  });
  refresh();
}

setInterval(refresh, 1500);
refresh();
</script>
</body>
</html>"#
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(10485760), "10.00 MB");
        assert_eq!(format_bytes(2147483648), "2.00 GB");
    }

    #[test]
    fn test_dashboard_uses_safe_dom_no_innerhtml() {
        let html = render_dashboard_html();
        assert!(!html.contains("innerHTML"));
        assert!(html.contains("X-CX-Token"));
        assert!(html.contains("application/json"));
    }

    #[tokio::test]
    async fn test_remote_auth_and_framing() {
        let items = Arc::new(Mutex::new(vec![RemoteDownloadItem {
            id: 1,
            name: "<img src=x onerror=alert(1)>".to_string(),
            status: "Downloading".to_string(),
            progress_percent: 42.5,
            downloaded_bytes: 100,
            total_bytes: Some(200),
            speed_bytes_per_sec: 1024,
            eta_seconds: Some(1),
        }]));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        // 1. Unauthorized GET must return 401
        let (mut client, server) = tokio::io::duplex(4096);
        let items_c = items.clone();
        let tx_c = tx.clone();
        let srv = tokio::spawn(async move {
            handle_client(server, items_c, tx_c, "654321").await;
        });
        client
            .write_all(b"GET /api/downloads HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut out = String::new();
        client.read_to_string(&mut out).await.unwrap();
        srv.await.unwrap();
        assert!(out.starts_with("HTTP/1.1 401 Unauthorized"));
        assert!(!out.contains("Access-Control-Allow-Origin: *"));

        // 2. Authorized POST with split TCP packets and application/json must succeed
        let (mut client, server) = tokio::io::duplex(4096);
        let items_c = items.clone();
        let tx_c = tx.clone();
        let srv = tokio::spawn(async move {
            handle_client(server, items_c, tx_c, "654321").await;
        });
        let body = r#"{"url":"https://example.com/a.zip"}"#;
        let head = format!(
            "POST /api/add HTTP/1.1\r\nHost: localhost\r\nX-CX-Token: 654321\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        client.write_all(head.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(15)).await;
        client.write_all(body.as_bytes()).await.unwrap();
        let mut out = String::new();
        client.read_to_string(&mut out).await.unwrap();
        srv.await.unwrap();
        assert!(out.starts_with("HTTP/1.1 200 OK"));
        let act = rx.try_recv().expect("action received");
        assert!(matches!(act, RemoteAction::AddDownload { url } if url == "https://example.com/a.zip"));

        // 3. POST without application/json must be rejected with 415
        let (mut client, server) = tokio::io::duplex(4096);
        let srv = tokio::spawn(async move {
            handle_client(server, items, tx, "654321").await;
        });
        client
            .write_all(b"POST /api/add HTTP/1.1\r\nHost: localhost\r\nX-CX-Token: 654321\r\nContent-Length: 2\r\n\r\n{}")
            .await
            .unwrap();
        let mut out = String::new();
        client.read_to_string(&mut out).await.unwrap();
        srv.await.unwrap();
        assert!(out.starts_with("HTTP/1.1 415 Unsupported Media Type"));
    }
}
