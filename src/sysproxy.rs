//! Universal live Proxy, SOCKS5, Local Tunnel, and VPN routing layer.
//!
//! Supports every common VPN and proxy setup on Windows/Linux/macOS without
//! restarting CX Downloader:
//! 1. **Windows System Proxy & PAC/WPAD** (WinHTTP + HKCU `Internet Settings`
//!    + `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY` env vars), honoring bypass lists.
//! 2. **Manual IDM-style HTTP / HTTPS / SOCKS4a / SOCKS5h** proxy (with optional
//!    username/password and custom bypass exceptions).
//! 3. **Verified Local SOCKS5 / HTTP Tunnel Auto-Detection** (v2rayN, Clash /
//!    Mihomo, Sing-box, Shadowsocks, NekoBox/NekoRay, Hiddify, Tor, SSH `-D`,
//!    Psiphon, Privoxy) using real SOCKS5 protocol handshakes so random local dev
//!    servers are never misidentified.
//! 4. **Live VPN / TUN Adapter Detection** (WireGuard, Wintun, OpenVPN, TAP,
//!    Cloudflare WARP, ProtonVPN, NordLynx, Tailscale, ZeroTier, Clash/Sing-box
//!    TUN, Cisco AnyConnect, FortiGate, etc.) + optional network interface IP
//!    binding.
//! 5. **Async TCP Tunnel Connector** (`connect_tcp_through_proxy`) so even raw
//!    TCP protocols (FTP, BitTorrent peers) tunnel cleanly over SOCKS5 / HTTP
//!    CONNECT proxies.

use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream as StdTcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long OS proxy settings are cached before re-reading (3s = instant VPN toggle response).
const SYS_CFG_TTL_SECS: u64 = 3;
/// How long local tunnel auto-probe results are cached (5s).
const LOCAL_TUNNEL_TTL_SECS: u64 = 5;
/// How long active VPN adapter detection is cached (3s).
const ADAPTER_TTL_SECS: u64 = 3;
/// How long per-host PAC script results are cached.
const PAC_CACHE_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyMode {
    /// Use explicit manual proxy if configured, else Windows System Proxy / PAC / env,
    /// else verified active local SOCKS5 tunnel (if enabled), else Direct / VPN TUN.
    Auto,
    /// Use Windows System Proxy / PAC / env vars only (no local tunnel scan).
    System,
    /// Use explicit manual HTTP/HTTPS/SOCKS4/SOCKS5 proxy only.
    Manual,
    /// Direct / OS routing only (uses VPN TUN adapter directly, ignores system proxy).
    Direct,
}

impl ProxyMode {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "system" => Self::System,
            "manual" => Self::Manual,
            "direct" | "none" | "off" => Self::Direct,
            _ => Self::Auto,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::System => "system",
            Self::Manual => "manual",
            Self::Direct => "direct",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProxyPrefs {
    pub mode: ProxyMode,
    pub proxy_url: String,
    pub bypass: String,
    pub auto_detect_local_tunnel: bool,
    pub bind_interface_ip: String,
}

impl Default for ProxyPrefs {
    fn default() -> Self {
        Self {
            mode: ProxyMode::Auto,
            proxy_url: String::new(),
            bypass: "localhost;127.*;10.*;192.168.*;<local>".to_string(),
            auto_detect_local_tunnel: true,
            bind_interface_ip: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalTunnel {
    pub name: &'static str,
    pub protocol: &'static str,
    pub addr: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkAdapter {
    pub friendly_name: String,
    pub description: String,
    pub ipv4: String,
    pub is_vpn: bool,
}

#[derive(Debug, Clone)]
pub struct ProxyTestResult {
    pub route_label: String,
    pub exit_ip: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Default)]
struct SystemProxyConfig {
    fixed_proxy: Option<String>,
    bypass: Option<String>,
    auto_detect: bool,
    pac_url: Option<String>,
}

/// Normalize a user-supplied or system proxy string into a valid URL for
/// `reqwest::Proxy` and `yt-dlp --proxy`.
/// - Bare `127.0.0.1:7890` -> `http://127.0.0.1:7890`
/// - `socks5://host:port` -> `socks5h://host:port` (remote DNS over proxy)
/// - `socks4://host:port` -> `socks4a://host:port` (remote DNS over proxy)
/// - Preserves `http://`, `https://`, `socks4a://`, `socks5h://` and `user:pass@`.
pub fn normalize_proxy_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.contains(['\r', '\n', ' ']) {
        return None;
    }
    let with_scheme = if s.contains("://") {
        let low = s.to_ascii_lowercase();
        if low.starts_with("socks5://") {
            format!("socks5h://{}", &s[9..])
        } else if low.starts_with("socks://") {
            format!("socks5h://{}", &s[8..])
        } else if low.starts_with("socks4://") {
            format!("socks4a://{}", &s[9..])
        } else {
            s.to_string()
        }
    } else {
        format!("http://{s}")
    };
    reqwest::Url::parse(&with_scheme)
        .ok()
        .map(|_| with_scheme.trim_end_matches('/').to_string())
}

fn pct_encode_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn pct_decode(s: &str) -> String {
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(hi), Some(lo)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Split a proxy URL into `(protocol, host, port, username, password)` for IDM-style Settings fields.
pub fn parse_proxy_parts(raw: &str) -> (String, String, String, String, String) {
    let Some(norm) = normalize_proxy_url(raw) else {
        return ("socks5h".into(), String::new(), String::new(), String::new(), String::new());
    };
    let Ok(u) = reqwest::Url::parse(&norm) else {
        return ("socks5h".into(), String::new(), String::new(), String::new(), String::new());
    };
    let proto = match u.scheme() {
        "socks5" | "socks5h" => "socks5h",
        "socks4" | "socks4a" => "socks4a",
        "https" => "https",
        _ => "http",
    }
    .to_string();
    let host = u.host_str().unwrap_or("").trim_matches(|c| c == '[' || c == ']').to_string();
    let port = u.port().map(|p| p.to_string()).unwrap_or_default();
    let user = pct_decode(u.username());
    let pass = pct_decode(u.password().unwrap_or(""));
    (proto, host, port, user, pass)
}

/// Compose a normalized proxy URL from separate IDM-style fields.
pub fn compose_proxy_url(proto: &str, host: &str, port: &str, user: &str, pass: &str) -> Option<String> {
    let host = host.trim().trim_matches(|c| c == '[' || c == ']');
    if host.is_empty() {
        return None;
    }
    let scheme = match proto.trim().to_ascii_lowercase().as_str() {
        "socks5" | "socks5h" | "socks" => "socks5h",
        "socks4" | "socks4a" => "socks4a",
        "https" => "https",
        _ => "http",
    };
    let host_part = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    let port_trim = port.trim();
    let host_port = if port_trim.is_empty() {
        host_part
    } else {
        format!("{host_part}:{port_trim}")
    };
    let auth = if !user.trim().is_empty() {
        let eu = pct_encode_userinfo(user.trim());
        if pass.is_empty() {
            format!("{eu}@")
        } else {
            let ep = pct_encode_userinfo(pass);
            format!("{eu}:{ep}@")
        }
    } else {
        String::new()
    };
    normalize_proxy_url(&format!("{scheme}://{auth}{host_port}"))
}

/// Read live proxy preferences from `ui.json` (cached 2s so Settings saves take effect immediately).
pub fn current_prefs() -> ProxyPrefs {
    static CACHE: OnceLock<Mutex<(Instant, ProxyPrefs)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now()
                .checked_sub(Duration::from_secs(60))
                .unwrap_or_else(Instant::now),
            ProxyPrefs::default(),
        ))
    });
    if let Ok(mut g) = cache.lock() {
        if g.0.elapsed().as_secs() < 2 {
            return g.1.clone();
        }
        let fresh = read_prefs_from_disk();
        *g = (Instant::now(), fresh.clone());
        return fresh;
    }
    read_prefs_from_disk()
}

fn read_prefs_from_disk() -> ProxyPrefs {
    let mut out = ProxyPrefs::default();
    let Some(path) = crate::model::config_dir().map(|d| d.join("ui.json")) else {
        return out;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return out;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return out;
    };
    if let Some(m) = v.get("proxy_mode").and_then(|x| x.as_str()) {
        out.mode = ProxyMode::from_str(m);
    }
    if let Some(u) = v.get("proxy_url").and_then(|x| x.as_str()) {
        out.proxy_url = u.trim().to_string();
    }
    if let Some(b) = v.get("proxy_bypass").and_then(|x| x.as_str()) {
        out.bypass = b.to_string();
    }
    if let Some(a) = v.get("auto_detect_local_tunnel").and_then(|x| x.as_bool()) {
        out.auto_detect_local_tunnel = a;
    }
    if let Some(ip) = v.get("bind_interface_ip").and_then(|x| x.as_str()) {
        out.bind_interface_ip = ip.trim().to_string();
    }
    out
}

fn current_sys_config() -> SystemProxyConfig {
    static CACHE: OnceLock<Mutex<(Instant, SystemProxyConfig)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now()
                .checked_sub(Duration::from_secs(60))
                .unwrap_or_else(Instant::now),
            SystemProxyConfig::default(),
        ))
    });
    if let Ok(mut g) = cache.lock() {
        if g.0.elapsed().as_secs() < SYS_CFG_TTL_SECS {
            return g.1.clone();
        }
        let fresh = imp::read_config();
        *g = (Instant::now(), fresh.clone());
        return fresh;
    }
    imp::read_config()
}

/// Probe a single localhost port to confirm it speaks SOCKS5 (RFC 1928).
/// Sends `[0x05, 0x01, 0x00]` (SOCKS5, 1 method, no-auth) and checks for
/// exact `[0x05, 0x00]` (or `[0x05, 0x02]` when `allow_auth` is true).
fn probe_socks5_port(port: u16, allow_auth: bool) -> bool {
    use std::io::{Read, Write};
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = StdTcpStream::connect_timeout(&addr, Duration::from_millis(75)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(120)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(120)));
    if s.write_all(&[0x05, 0x01, 0x00]).is_err() {
        return false;
    }
    let mut resp = [0u8; 2];
    if s.read_exact(&mut resp).is_err() {
        return false;
    }
    resp[0] == 0x05 && (resp[1] == 0x00 || (allow_auth && resp[1] == 0x02))
}

/// Probe a localhost port to see if it answers as an HTTP proxy (returns HTTP/1.x proxy status,
/// rejecting 405 Method Not Allowed from ordinary local web/dev servers).
fn probe_http_proxy_port(port: u16) -> bool {
    use std::io::{Read, Write};
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = StdTcpStream::connect_timeout(&addr, Duration::from_millis(75)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(140)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(120)));
    if s.write_all(b"CONNECT 0.0.0.0:0 HTTP/1.1\r\nHost: 0.0.0.0:0\r\n\r\n").is_err() {
        return false;
    }
    let mut buf = [0u8; 256];
    let Ok(n) = s.read(&mut buf) else {
        return false;
    };
    if n < 12 || !buf[..7].eq_ignore_ascii_case(b"HTTP/1.") {
        return false;
    }
    let head = String::from_utf8_lossy(&buf[..n]);
    let status_code = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("");
    // Ordinary web/dev servers reply 405 (Method Not Allowed) or 501 (Not Implemented)
    // to CONNECT. Real HTTP proxies reply 407 (Proxy Auth Required), 400/403/502/503,
    // or include Proxy-Authenticate / Proxy-Agent / Via headers.
    if status_code == "405" || status_code == "501" || status_code == "404" {
        return false;
    }
    let lower = head.to_ascii_lowercase();
    status_code == "407"
        || lower.contains("proxy-authenticate:")
        || lower.contains("proxy-agent:")
        || lower.contains("via:")
        || matches!(status_code, "400" | "403" | "502" | "503")
}

/// Well-known local SOCKS5 / Mixed / HTTP proxy ports used by popular VPN & tunnel clients.
const KNOWN_SOCKS5_PORTS: &[(&str, u16)] = &[
    ("v2rayN / Sing-box", 10808),
    ("Clash / Mihomo", 7890),
    ("Clash Verge", 7897),
    ("Clash SOCKS5", 7891),
    ("Shadowsocks / SSH Tunnel", 1080),
    ("NekoBox / NekoRay", 2080),
    ("Hiddify", 12334),
    ("Tor Browser", 9150),
    ("Tor Service", 9050),
    ("Local SOCKS5", 1081),
];

const KNOWN_HTTP_PORTS: &[(&str, u16)] = &[
    ("v2rayN HTTP", 10809),
    ("NekoBox HTTP", 2081),
    ("Privoxy", 8118),
    ("Fiddler / HTTP Proxy", 8888),
    ("Local HTTP Proxy", 8080),
    ("Squid / HTTP Proxy", 3128),
];

/// Scan localhost for active SOCKS5 and HTTP VPN/tunnel proxies (for Settings "Scan Local Tunnels").
pub fn detect_local_tunnels() -> Vec<LocalTunnel> {
    let mut handles = Vec::new();
    for &(name, port) in KNOWN_SOCKS5_PORTS {
        handles.push(std::thread::spawn(move || {
            if probe_socks5_port(port, true) {
                Some(LocalTunnel {
                    name,
                    protocol: "SOCKS5",
                    addr: format!("127.0.0.1:{port}"),
                    url: format!("socks5h://127.0.0.1:{port}"),
                })
            } else {
                None
            }
        }));
    }
    for &(name, port) in KNOWN_HTTP_PORTS {
        handles.push(std::thread::spawn(move || {
            if probe_http_proxy_port(port) {
                Some(LocalTunnel {
                    name,
                    protocol: "HTTP",
                    addr: format!("127.0.0.1:{port}"),
                    url: format!("http://127.0.0.1:{port}"),
                })
            } else {
                None
            }
        }));
    }
    let mut found = Vec::new();
    for h in handles {
        if let Ok(Some(t)) = h.join() {
            found.push(t);
        }
    }
    found
}

/// Cached auto-detected local no-auth SOCKS5 tunnel (strict RFC 1928 handshake `[0x05, 0x00]`).
/// Refreshes asynchronously on a background thread so Tokio worker threads are never blocked.
pub fn auto_local_socks5_tunnel() -> Option<LocalTunnel> {
    use std::sync::atomic::AtomicBool;
    static CACHE: OnceLock<Mutex<(Option<Instant>, Option<LocalTunnel>)>> = OnceLock::new();
    static REFRESHING: AtomicBool = AtomicBool::new(false);
    let cache = CACHE.get_or_init(|| Mutex::new((None, None)));

    let (need_refresh, cached) = match cache.lock() {
        Ok(g) => {
            let expired = g
                .0
                .map(|t| t.elapsed().as_secs() >= LOCAL_TUNNEL_TTL_SECS)
                .unwrap_or(true);
            (expired, g.1.clone())
        }
        Err(_) => return None,
    };

    if need_refresh && !REFRESHING.swap(true, Ordering::SeqCst) {
        let in_tokio = tokio::runtime::Handle::try_current().is_ok();
        let probe_fn = move || {
            let mut best = None;
            for &(name, port) in KNOWN_SOCKS5_PORTS {
                if probe_socks5_port(port, false) {
                    best = Some(LocalTunnel {
                        name,
                        protocol: "SOCKS5",
                        addr: format!("127.0.0.1:{port}"),
                        url: format!("socks5h://127.0.0.1:{port}"),
                    });
                    break;
                }
            }
            if let Ok(mut g) = cache.lock() {
                *g = (Some(Instant::now()), best);
            }
            REFRESHING.store(false, Ordering::SeqCst);
        };
        if in_tokio {
            std::thread::spawn(probe_fn);
        } else {
            probe_fn();
            return cache.lock().ok().and_then(|g| g.1.clone());
        }
    }
    cached
}

/// Classify whether a network adapter looks like a VPN / TUN / TAP / PPP tunnel interface.
pub fn is_vpn_adapter(friendly: &str, desc: &str, if_type: u32) -> bool {
    // 23 = IF_TYPE_PPP, 131 = IF_TYPE_TUNNEL
    if if_type == 23 || if_type == 131 {
        let f_low = friendly.to_ascii_lowercase();
        let d_low = desc.to_ascii_lowercase();
        // Exclude Windows built-in Teredo / 6to4 / IP-HTTPS pseudo-tunnels
        if d_low.contains("teredo") || d_low.contains("6to4") || d_low.contains("ip-https") || f_low.contains("isatap") {
            return false;
        }
        return true;
    }
    let combined = format!("{} {}", friendly.to_ascii_lowercase(), desc.to_ascii_lowercase());
    // Exclude Hyper-V / VMware / VirtualBox / Docker / WSL virtual switches
    for non_vpn in ["vmware", "virtualbox", "hyper-v", "vethernet", "wsl", "docker", "loopback", "bluetooth"] {
        if combined.contains(non_vpn) {
            return false;
        }
    }
    const VPN_KEYWORDS: &[&str] = &[
        "wireguard",
        "wintun",
        "openvpn",
        "tap-windows",
        "tap-nordvpn",
        "nordlynx",
        "proton",
        "cloudflare",
        "warp",
        "tailscale",
        "zerotier",
        "clash",
        "mihomo",
        "sing-box",
        "singbox",
        "nekobox",
        "nekoray",
        "hiddify",
        "outline",
        "psiphon",
        "surfshark",
        "expressvpn",
        "mullvad",
        "windscribe",
        "cyberghost",
        "anyconnect",
        "fortinet",
        "fortigate",
        "globalprotect",
        "v2ray",
        "xray",
        "shadowsocks",
        "vpn",
        "tunnel",
    ];
    VPN_KEYWORDS.iter().any(|kw| combined.contains(kw))
}

/// List all UP IPv4 network adapters on this PC (cached 3s).
pub fn detect_network_adapters() -> Vec<NetworkAdapter> {
    static CACHE: OnceLock<Mutex<(Instant, Vec<NetworkAdapter>)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now()
                .checked_sub(Duration::from_secs(60))
                .unwrap_or_else(Instant::now),
            Vec::new(),
        ))
    });
    if let Ok(mut g) = cache.lock() {
        if g.0.elapsed().as_secs() < ADAPTER_TTL_SECS {
            return g.1.clone();
        }
        let fresh = imp::read_adapters();
        *g = (Instant::now(), fresh.clone());
        return fresh;
    }
    imp::read_adapters()
}

/// Return the currently active VPN / TUN adapter, if any.
pub fn active_vpn_adapter() -> Option<NetworkAdapter> {
    detect_network_adapters().into_iter().find(|a| a.is_vpn)
}

/// True when any concrete proxy (Windows fixed proxy, explicit PAC URL, env proxy,
/// or active local SOCKS5 tunnel) is configured. Note: Windows' stock default
/// `fAutoDetect == true` (WPAD) does NOT count as an active proxy unless WPAD actually
/// resolved a proxy, so adapter binding and `pinned_client` work properly on stock Windows.
pub fn auto_configured() -> bool {
    let prefs = current_prefs();
    if prefs.mode == ProxyMode::Direct {
        return false;
    }
    if prefs.mode == ProxyMode::Manual {
        return normalize_proxy_url(&prefs.proxy_url).is_some();
    }
    let cfg = current_sys_config();
    if cfg.fixed_proxy.is_some()
        || cfg.pac_url.is_some()
        || env_proxy_any().is_some()
    {
        return true;
    }
    prefs.mode == ProxyMode::Auto
        && prefs.auto_detect_local_tunnel
        && auto_local_socks5_tunnel().is_some()
}

/// True when either an explicit `proxy_url`, a live system proxy, a local SOCKS5 tunnel,
/// or an active VPN/TUN adapter is active.
pub fn has_active_proxy_or_vpn(explicit_proxy: &str) -> bool {
    let prefs = current_prefs();
    if prefs.mode != ProxyMode::Direct {
        if normalize_proxy_url(explicit_proxy).is_some() || auto_configured() {
            return true;
        }
    }
    active_vpn_adapter().is_some()
}

/// Backward-compatible alias for `has_active_proxy_or_vpn`.
pub fn has_active_proxy(explicit_proxy: &str) -> bool {
    has_active_proxy_or_vpn(explicit_proxy)
}

/// Short human-readable label of the currently active Windows system proxy (or local SOCKS5 tunnel).
pub fn active_system_proxy_label() -> Option<String> {
    let prefs = current_prefs();
    if prefs.mode == ProxyMode::Direct {
        return None;
    }
    let cfg = current_sys_config();
    if let Some(ref list) = cfg.fixed_proxy {
        if let Some(p) = pick(list, "https://example.com/") {
            return Some(p);
        }
    }
    if let Some(ref pac) = cfg.pac_url {
        return Some(format!("PAC ({pac})"));
    }
    if let Some(p) = env_proxy_any() {
        return Some(p);
    }
    if prefs.mode == ProxyMode::Auto && prefs.auto_detect_local_tunnel {
        if let Some(t) = auto_local_socks5_tunnel() {
            return Some(format!("{} ({})", t.url, t.name));
        }
    }
    None
}

/// Status badge label for the main window & Settings:
/// - Manual proxy -> `Proxy: socks5h://...`
/// - System proxy / local SOCKS5 tunnel -> `Proxy: ...`
/// - Active VPN TUN adapter -> `VPN: WireGuard ...`
/// - Direct -> `None`
pub fn active_route_badge(explicit_proxy: &str) -> Option<(String, String)> {
    let prefs = current_prefs();
    if prefs.mode != ProxyMode::Direct {
        let manual = normalize_proxy_url(explicit_proxy)
            .or_else(|| normalize_proxy_url(&prefs.proxy_url));
        if let Some(p) = manual {
            if prefs.mode == ProxyMode::Manual || !explicit_proxy.trim().is_empty() || !prefs.proxy_url.trim().is_empty() {
                return Some((format!("Proxy: {p}"), format!("Active Manual Proxy / Tunnel: {p}")));
            }
        }
        if let Some(sys) = active_system_proxy_label() {
            return Some((format!("Proxy: {sys}"), format!("Auto-connected Proxy / Tunnel: {sys}")));
        }
    }
    if let Some(vpn) = active_vpn_adapter() {
        let name = if !vpn.friendly_name.is_empty() {
            vpn.friendly_name.clone()
        } else {
            vpn.description.clone()
        };
        return Some((
            format!("VPN: {name}"),
            format!("Active VPN Tunnel Adapter: {} ({} · {})", name, vpn.description, vpn.ipv4),
        ));
    }
    if !prefs.bind_interface_ip.is_empty() {
        return Some((
            format!("NIC: {}", prefs.bind_interface_ip),
            format!("Bound to network interface IP: {}", prefs.bind_interface_ip),
        ));
    }
    None
}

/// Monotonic generation counter that increments whenever the active proxy,
/// local tunnel, bind interface, or VPN adapter changes. Engines compare this
/// on retries so stale pre-VPN pooled connections are discarded immediately.
pub fn network_generation() -> u64 {
    static GEN: AtomicU64 = AtomicU64::new(1);
    static LAST_SIG: OnceLock<Mutex<String>> = OnceLock::new();
    let prefs = current_prefs();
    let sys = active_system_proxy_label().unwrap_or_default();
    let vpn = active_vpn_adapter()
        .map(|a| format!("{}:{}", a.friendly_name, a.ipv4))
        .unwrap_or_default();
    let sig = format!(
        "{}|{}|{}|{}|{}",
        prefs.mode.as_str(),
        prefs.proxy_url,
        prefs.bind_interface_ip,
        sys,
        vpn
    );
    let m = LAST_SIG.get_or_init(|| Mutex::new(sig.clone()));
    if let Ok(mut g) = m.lock() {
        if *g != sig {
            *g = sig;
            return GEN.fetch_add(1, Ordering::SeqCst) + 1;
        }
    }
    GEN.load(Ordering::SeqCst)
}

/// Resolve the active proxy for `url` ("http://host:port", "socks5h://host:port", ...),
/// respecting `ProxyMode`, explicit proxy, custom bypass rules, OS System Proxy / PAC,
/// env vars, and auto-detected local SOCKS5 tunnels. `None` = go direct / VPN TUN.
pub fn resolve_proxy_for(url: &str, explicit_proxy: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str().unwrap_or("");
    if host.is_empty() {
        return None;
    }

    let prefs = current_prefs();
    if prefs.mode == ProxyMode::Direct {
        return None;
    }
    if !prefs.bypass.trim().is_empty() && host_bypassed(host, &prefs.bypass) {
        return None;
    }

    // 1. Explicit proxy (passed in EngineOpts or saved in ui.json)
    let explicit = normalize_proxy_url(explicit_proxy)
        .or_else(|| normalize_proxy_url(&prefs.proxy_url));
    if let Some(p) = explicit {
        if is_loopback_host(host) {
            return None;
        }
        return Some(p);
    }
    if prefs.mode == ProxyMode::Manual {
        return None;
    }

    // 2. Windows fixed System Proxy / PAC / env vars
    if let Some(p) = system_proxy_for_host(url, host) {
        return Some(p);
    }

    // 3. Verified local SOCKS5 tunnel (v2rayN, Clash, Shadowsocks, NekoBox, Hiddify, Tor, SSH -D)
    if prefs.mode == ProxyMode::Auto && prefs.auto_detect_local_tunnel && !is_loopback_host(host) {
        if let Some(t) = auto_local_socks5_tunnel() {
            return Some(t.url);
        }
    }

    None
}

/// Resolve the active system/auto proxy for `url` (without an explicit override).
pub fn proxy_for(url: &str) -> Option<String> {
    resolve_proxy_for(url, "")
}

fn system_proxy_for_host(url: &str, host: &str) -> Option<String> {
    let cfg = current_sys_config();

    // 1. Windows fixed system proxy (Clash, v2rayN, Sing-box, Shadowsocks, Psiphon, Windows Settings)
    if let Some(ref list) = cfg.fixed_proxy {
        if let Some(ref bypass) = cfg.bypass {
            if host_bypassed(host, bypass) {
                return None;
            }
        } else if is_loopback_host(host) {
            return None;
        }
        if let Some(p) = pick(list, url) {
            return Some(p);
        }
    }

    // 2. PAC script / WPAD auto-detect
    if cfg.auto_detect || cfg.pac_url.is_some() {
        if is_loopback_host(host) {
            return None;
        }
        let scheme = url.split(':').next().unwrap_or("https");
        let key = format!("{scheme}://{host}");
        static PAC_CACHE: OnceLock<Mutex<HashMap<String, (Instant, Option<String>)>>> = OnceLock::new();
        let cache = PAC_CACHE.get_or_init(Default::default);
        if let Some((at, v)) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            if at.elapsed().as_secs() < PAC_CACHE_SECS {
                if v.is_some() {
                    return v;
                }
                return env_proxy_for(url, host);
            }
        }
        // When only stock Windows `fAutoDetect` (WPAD) is set without an explicit PAC URL
        // and we are inside a Tokio async worker thread, probe WPAD on a background thread
        // so we never stall async workers for 2.5s on networks without WPAD.
        let in_tokio = tokio::runtime::Handle::try_current().is_ok();
        if cfg.pac_url.is_none() && in_tokio {
            let url_owned = url.to_string();
            let key_owned = key.clone();
            if let Ok(mut c) = cache.lock() {
                if c.len() > 256 {
                    c.clear();
                }
                c.insert(key_owned.clone(), (Instant::now(), None));
            }
            std::thread::spawn(move || {
                let resolved = imp::resolve_pac(&url_owned, true, None)
                    .and_then(|list| pick(&list, &url_owned));
                if let Ok(mut c) = cache.lock() {
                    c.insert(key_owned, (Instant::now(), resolved));
                }
            });
            return env_proxy_for(url, host);
        }
        let v = imp::resolve_pac(url, cfg.auto_detect, cfg.pac_url.as_deref())
            .and_then(|list| pick(&list, url));
        if let Ok(mut c) = cache.lock() {
            if c.len() > 256 {
                c.clear();
            }
            c.insert(key, (Instant::now(), v.clone()));
        }
        if v.is_some() {
            return v;
        }
    }

    // 3. Environment variables (HTTPS_PROXY / HTTP_PROXY / ALL_PROXY)
    env_proxy_for(url, host)
}

/// Optional local IPv4/IPv6 address configured by the user to bind outgoing sockets
/// (e.g., pinning traffic to a specific VPN adapter IP).
pub fn bind_local_ip() -> Option<IpAddr> {
    let ip_s = current_prefs().bind_interface_ip;
    if ip_s.is_empty() {
        return None;
    }
    ip_s.parse::<IpAddr>().ok()
}

/// Apply universal live Proxy / SOCKS5 / Local Tunnel / VPN Interface Binding
/// to any `reqwest::ClientBuilder`.
pub fn apply_proxy(mut b: reqwest::ClientBuilder, explicit_proxy: &str) -> reqwest::ClientBuilder {
    let explicit_owned = explicit_proxy.trim().to_string();
    let prefs = current_prefs();
    if let Some(ip) = bind_local_ip() {
        // Only bind local adapter IP when going direct (not talking to 127.0.0.1 proxy).
        let is_proxied = prefs.mode != ProxyMode::Direct
            && (normalize_proxy_url(&explicit_owned).is_some()
                || normalize_proxy_url(&prefs.proxy_url).is_some()
                || auto_configured());
        if !is_proxied {
            b = b.local_address(ip);
        }
    }
    b.proxy(reqwest::Proxy::custom(move |u| {
        resolve_proxy_for(u.as_str(), &explicit_owned)
            .and_then(|p| reqwest::Url::parse(&p).ok())
    }))
}

/// Build a general-purpose `reqwest::Client` that automatically respects all
/// CX Downloader Proxy / SOCKS5 / Local Tunnel / VPN settings.
pub fn build_http_client(timeout_secs: u64, explicit_proxy: &str) -> Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent(format!("CXDownloader/{}", crate::model::APP_VERSION))
        .connect_timeout(Duration::from_secs(timeout_secs.clamp(5, 60)));
    if timeout_secs > 0 {
        b = b.timeout(Duration::from_secs(timeout_secs));
    }
    Ok(apply_proxy(b, explicit_proxy).build()?)
}

/// Open an async TCP connection to `(target_host, target_port)`, transparently
/// tunneling over an active **SOCKS5 / SOCKS5h** or **HTTP CONNECT** proxy if
/// configured or auto-detected. Used by FTP and BitTorrent peer connections.
pub async fn connect_tcp_through_proxy(
    target_host: &str,
    target_port: u16,
    timeout_secs: u64,
    explicit_proxy: &str,
) -> Result<tokio::net::TcpStream> {
    let clean_host = target_host.trim().trim_matches(|c| c == '[' || c == ']');
    let host_for_url = if clean_host.contains(':') {
        format!("[{clean_host}]")
    } else {
        clean_host.to_string()
    };
    let probe_url = format!("https://{host_for_url}:{target_port}/");
    let timeout = Duration::from_secs(timeout_secs.max(5));

    if let Some(proxy_str) = resolve_proxy_for(&probe_url, explicit_proxy) {
        let pu = reqwest::Url::parse(&proxy_str)
            .map_err(|e| anyhow!("Invalid resolved proxy URL: {e}"))?;
        let phost = pu
            .host_str()
            .unwrap_or("127.0.0.1")
            .trim_matches(|c| c == '[' || c == ']');
        let pport = pu.port_or_known_default().unwrap_or(1080);
        let scheme = pu.scheme().to_ascii_lowercase();
        let user = pct_decode(pu.username());
        let pass = pct_decode(pu.password().unwrap_or(""));

        let mut stream = tokio::time::timeout(
            timeout,
            tokio::net::TcpStream::connect((phost, pport)),
        )
        .await
        .map_err(|_| anyhow!("Proxy connect timed out ({phost}:{pport})"))?
        .map_err(|e| anyhow!("Proxy connect failed ({phost}:{pport}): {e}"))?;
        let _ = stream.set_nodelay(true);

        if scheme.starts_with("socks5") {
            tokio::time::timeout(
                timeout,
                socks5_handshake(&mut stream, clean_host, target_port, &user, &pass),
            )
            .await
            .map_err(|_| anyhow!("SOCKS5 handshake timed out ({phost}:{pport})"))??;
            return Ok(stream);
        } else if scheme == "http" {
            tokio::time::timeout(
                timeout,
                http_connect_handshake(&mut stream, clean_host, target_port, &user, &pass),
            )
            .await
            .map_err(|_| anyhow!("HTTP CONNECT handshake timed out ({phost}:{pport})"))??;
            return Ok(stream);
        } else {
            return Err(anyhow!(
                "Raw TCP tunneling over {scheme}:// proxy is not supported (switch to SOCKS5 or HTTP proxy to prevent IP leaks)"
            ));
        }
    }

    let stream = if let Some(local_ip) = bind_local_ip() {
        let addrs: Vec<SocketAddr> = tokio::time::timeout(
            timeout,
            tokio::net::lookup_host((clean_host, target_port)),
        )
        .await
        .map_err(|_| anyhow!("DNS lookup timed out ({clean_host}:{target_port})"))?
        .map_err(|e| anyhow!("DNS lookup failed ({clean_host}:{target_port}): {e}"))?
        .collect();
        let matching = addrs
            .into_iter()
            .find(|a| a.is_ipv4() == local_ip.is_ipv4())
            .ok_or_else(|| anyhow!("No matching address family for bound interface {local_ip}"))?;
        let sock = match local_ip {
            IpAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
            IpAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
        };
        sock.bind(SocketAddr::new(local_ip, 0))?;
        tokio::time::timeout(timeout, sock.connect(matching))
            .await
            .map_err(|_| anyhow!("Connect timed out ({clean_host}:{target_port})"))?
            .map_err(|e| anyhow!("Connect failed ({clean_host}:{target_port}): {e}"))?
    } else {
        tokio::time::timeout(
            timeout,
            tokio::net::TcpStream::connect((clean_host, target_port)),
        )
        .await
        .map_err(|_| anyhow!("Connect timed out ({clean_host}:{target_port})"))?
        .map_err(|e| anyhow!("Connect failed ({clean_host}:{target_port}): {e}"))?
    };
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

async fn socks5_handshake(
    stream: &mut tokio::net::TcpStream,
    host: &str,
    port: u16,
    user: &str,
    pass: &str,
) -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let has_auth = !user.is_empty();
    if has_auth {
        stream.write_all(&[0x05, 0x02, 0x00, 0x02]).await?;
    } else {
        stream.write_all(&[0x05, 0x01, 0x00]).await?;
    }
    let mut method = [0u8; 2];
    stream.read_exact(&mut method).await?;
    if method[0] != 0x05 {
        return Err(anyhow!("SOCKS5 proxy returned invalid version {}", method[0]));
    }
    match method[1] {
        0x00 => {}
        0x02 => {
            let ub = user.as_bytes();
            let pb = pass.as_bytes();
            if ub.len() > 255 || pb.len() > 255 {
                return Err(anyhow!("SOCKS5 credentials exceed 255 bytes"));
            }
            let mut req = Vec::with_capacity(3 + ub.len() + pb.len());
            req.push(0x01);
            req.push(ub.len() as u8);
            req.extend_from_slice(ub);
            req.push(pb.len() as u8);
            req.extend_from_slice(pb);
            stream.write_all(&req).await?;
            let mut auth_resp = [0u8; 2];
            stream.read_exact(&mut auth_resp).await?;
            if auth_resp[1] != 0x00 {
                return Err(anyhow!("SOCKS5 authentication rejected"));
            }
        }
        _ => return Err(anyhow!("SOCKS5 proxy rejected authentication methods")),
    }

    // CONNECT command (0x01) with IPv4 / IPv6 / Domain name (remote DNS)
    let clean_host = host.trim().trim_matches(|c| c == '[' || c == ']');
    let mut req = Vec::with_capacity(64);
    req.extend_from_slice(&[0x05, 0x01, 0x00]);
    if let Ok(ip4) = clean_host.parse::<Ipv4Addr>() {
        req.push(0x01);
        req.extend_from_slice(&ip4.octets());
    } else if let Ok(ip6) = clean_host.parse::<std::net::Ipv6Addr>() {
        req.push(0x04);
        req.extend_from_slice(&ip6.octets());
    } else {
        let hb = clean_host.as_bytes();
        if hb.len() > 255 {
            return Err(anyhow!("Hostname too long for SOCKS5"));
        }
        req.push(0x03);
        req.push(hb.len() as u8);
        req.extend_from_slice(hb);
    }
    req.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&req).await?;

    let mut hdr = [0u8; 4];
    stream.read_exact(&mut hdr).await?;
    if hdr[0] != 0x05 || hdr[1] != 0x00 {
        return Err(anyhow!("SOCKS5 connect failed (code {})", hdr[1]));
    }
    match hdr[3] {
        0x01 => {
            let mut skip = [0u8; 6];
            stream.read_exact(&mut skip).await?;
        }
        0x04 => {
            let mut skip = [0u8; 18];
            stream.read_exact(&mut skip).await?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await?;
            let mut skip = vec![0u8; len[0] as usize + 2];
            stream.read_exact(&mut skip).await?;
        }
        _ => return Err(anyhow!("SOCKS5 proxy returned unknown address type {}", hdr[3])),
    }
    Ok(())
}

async fn http_connect_handshake(
    stream: &mut tokio::net::TcpStream,
    host: &str,
    port: u16,
    user: &str,
    pass: &str,
) -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let clean_host = host.trim().trim_matches(|c| c == '[' || c == ']');
    let authority = if clean_host.contains(':') {
        format!("[{clean_host}]:{port}")
    } else {
        format!("{clean_host}:{port}")
    };
    let mut req = format!("CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n");
    if !user.is_empty() {
        let raw = format!("{user}:{pass}");
        let b64 = b64_encode(raw.as_bytes());
        req.push_str(&format!("Proxy-Authorization: Basic {b64}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).await?;
    let mut buf = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    let mut complete = false;
    while buf.len() < 4096 {
        let n = stream.read(&mut byte).await?;
        if n == 0 {
            return Err(anyhow!("HTTP proxy closed connection during CONNECT"));
        }
        buf.push(byte[0]);
        if buf.ends_with(b"\r\n\r\n") {
            complete = true;
            break;
        }
    }
    if !complete {
        return Err(anyhow!("HTTP CONNECT response headers exceeded 4 KiB"));
    }
    let head = String::from_utf8_lossy(&buf);
    let status = head.lines().next().unwrap_or("");
    let code = status.split_whitespace().nth(1).unwrap_or("");
    if code != "200" {
        return Err(anyhow!("HTTP CONNECT rejected: {status}"));
    }
    Ok(())
}

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Live connectivity test through the configured/auto-detected proxy or VPN.
/// Returns the route label, external exit IP, and round-trip latency in ms.
pub fn test_proxy_connection(mode: ProxyMode, explicit_proxy: &str, bind_ip: &str) -> std::result::Result<ProxyTestResult, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let test_url = "https://1.1.1.1/cdn-cgi/trace";
        let resolved_proxy = match mode {
            ProxyMode::Direct => None,
            ProxyMode::Manual => {
                let p = normalize_proxy_url(explicit_proxy)
                    .ok_or_else(|| "No valid manual proxy URL configured".to_string())?;
                Some(p)
            }
            ProxyMode::System => system_proxy_for_host(test_url, "1.1.1.1"),
            ProxyMode::Auto => normalize_proxy_url(explicit_proxy)
                .or_else(|| system_proxy_for_host(test_url, "1.1.1.1"))
                .or_else(|| auto_local_socks5_tunnel().map(|t| t.url)),
        };

        let route_label = if let Some(ref p) = resolved_proxy {
            p.clone()
        } else if let Some(vpn) = active_vpn_adapter() {
            format!("VPN Tunnel ({})", vpn.friendly_name)
        } else {
            "Direct".to_string()
        };

        let mut b = reqwest::Client::builder()
            .user_agent(format!("CXDownloader/{}", crate::model::APP_VERSION))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(12));
        if let Some(ref p) = resolved_proxy {
            let proxy = reqwest::Proxy::all(p).map_err(|e| format!("Invalid proxy URL: {e}"))?;
            b = b.proxy(proxy);
        } else if let Ok(ip) = bind_ip.trim().parse::<IpAddr>() {
            b = b.local_address(ip);
        }
        let client = b.build().map_err(|e| format!("Client error: {e}"))?;

        let t0 = Instant::now();
        let resp = client
            .get(test_url)
            .send()
            .await
            .map_err(|e| format!("Connection failed via {route_label}: {e}"))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        let latency_ms = t0.elapsed().as_millis() as u64;
        if !status.is_success() {
            return Err(format!("Server returned HTTP {status} via {route_label}"));
        }
        let exit_ip = text
            .lines()
            .find_map(|l| l.strip_prefix("ip="))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Connected".to_string());
        Ok(ProxyTestResult {
            route_label,
            exit_ip,
            latency_ms,
        })
    })
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    h == "localhost"
        || h == "::1"
        || h.starts_with("127.")
        || h.ends_with(".localhost")
}

/// Match `host` against Windows `ProxyOverride` / `NO_PROXY` / custom bypass patterns
/// (e.g. `<local>;localhost;127.*;10.*;192.168.*;*.corp.local`).
pub fn host_bypassed(host: &str, bypass_list: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    if is_loopback_host(&h) {
        return true;
    }
    for raw in bypass_list.split([';', ',', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
        let pat = raw.to_ascii_lowercase();
        if pat == "<local>" {
            // Only single-label hostnames (no '.' and no ':' IPv6 colons) are local.
            if !h.contains('.') && !h.contains(':') {
                return true;
            }
            continue;
        }
        if pat == "*" {
            return true;
        }
        // Strip optional :port only for bracketed [ipv6]:port or IPv4/hostname:port
        // (preserve bare IPv6 patterns like `::1` or `fe80::*`).
        let pat: &str = if let Some(rest) = pat.strip_prefix('[') {
            rest.split(']').next().unwrap_or(rest)
        } else if pat.matches(':').count() == 1 {
            pat.split(':').next().unwrap_or(&pat)
        } else {
            &pat
        };
        if let Some(suffix) = pat.strip_prefix("*.") {
            if h == suffix || h.ends_with(&format!(".{suffix}")) {
                return true;
            }
        } else if let Some(prefix) = pat.strip_suffix(".*") {
            if h.starts_with(&format!("{prefix}.")) {
                return true;
            }
        } else if let Some(prefix) = pat.strip_suffix('*') {
            if h.starts_with(prefix) {
                return true;
            }
        } else if let Some(suffix) = pat.strip_prefix('.') {
            if h == suffix || h.ends_with(&format!(".{suffix}")) {
                return true;
            }
        } else if h == pat {
            return true;
        }
    }
    false
}

fn env_var(keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Ok(v) = std::env::var(k) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn env_proxy_any() -> Option<String> {
    env_var(&["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"])
        .and_then(|v| normalize_proxy_url(&v))
}

fn env_proxy_for(url: &str, host: &str) -> Option<String> {
    if let Some(no_proxy) = env_var(&["NO_PROXY", "no_proxy"]) {
        if host_bypassed(host, &no_proxy) {
            return None;
        }
    } else if is_loopback_host(host) {
        return None;
    }
    let https = url.starts_with("https:");
    let keys: &[&str] = if https {
        &["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"]
    } else {
        &["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
    };
    env_var(keys).and_then(|v| normalize_proxy_url(&v))
}

/// Parse WinHTTP / Windows `ProxyServer` list:
/// - `"127.0.0.1:7890"` -> `"http://127.0.0.1:7890"`
/// - `"http=a:80;https=b:443"` -> per-scheme match
/// - `"socks=127.0.0.1:10808"` -> `"socks5h://127.0.0.1:10808"`
/// - `"PROXY a:8080; DIRECT"` (PAC reply format) -> `"http://a:8080"`
fn pick(list: &str, url: &str) -> Option<String> {
    let https = url.starts_with("https:");
    let mut http_fallback: Option<String> = None;
    let mut socks_fallback: Option<String> = None;

    for raw in list.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let upper = raw.to_ascii_uppercase();
        if upper == "DIRECT" {
            // Leading DIRECT in a PAC reply ("DIRECT; PROXY backup:8080") means connect direct.
            if http_fallback.is_none() && socks_fallback.is_none() {
                return None;
            }
            continue;
        }
        let item = if let Some(rest) = raw.strip_prefix("PROXY ").or_else(|| raw.strip_prefix("proxy ")) {
            rest.trim()
        } else if let Some(rest) = raw.strip_prefix("HTTPS ").or_else(|| raw.strip_prefix("https ")) {
            let addr = rest.trim();
            if let Some(norm) = normalize_proxy_url(&format!("https://{addr}")) {
                return Some(norm);
            }
            continue;
        } else if let Some(rest) = raw
            .strip_prefix("SOCKS5 ")
            .or_else(|| raw.strip_prefix("SOCKS "))
            .or_else(|| raw.strip_prefix("socks5 "))
            .or_else(|| raw.strip_prefix("socks "))
        {
            let addr = rest.trim();
            if let Some(norm) = normalize_proxy_url(&format!("socks5h://{addr}")) {
                socks_fallback.get_or_insert(norm);
            }
            continue;
        } else if let Some(rest) = raw
            .strip_prefix("SOCKS4A ")
            .or_else(|| raw.strip_prefix("SOCKS4 "))
            .or_else(|| raw.strip_prefix("socks4a "))
            .or_else(|| raw.strip_prefix("socks4 "))
        {
            let addr = rest.trim();
            if let Some(norm) = normalize_proxy_url(&format!("socks4a://{addr}")) {
                socks_fallback.get_or_insert(norm);
            }
            continue;
        } else {
            raw
        };

        let (scheme, addr) = match item.split_once('=') {
            Some((s, a)) => (Some(s.trim().to_ascii_lowercase()), a.trim()),
            None => (None, item.trim()),
        };
        if addr.is_empty() {
            continue;
        }
        match scheme.as_deref() {
            None => {
                if let Some(norm) = normalize_proxy_url(addr) {
                    return Some(norm);
                }
            }
            Some("https") if https => {
                if let Some(norm) = normalize_proxy_url(addr) {
                    return Some(norm);
                }
            }
            Some("http") if !https => {
                if let Some(norm) = normalize_proxy_url(addr) {
                    return Some(norm);
                }
            }
            Some("http") => {
                if let Some(norm) = normalize_proxy_url(addr) {
                    http_fallback.get_or_insert(norm);
                }
            }
            Some("socks") | Some("socks5") | Some("socks5h") => {
                let candidate = if addr.contains("://") {
                    addr.to_string()
                } else {
                    format!("socks5h://{addr}")
                };
                if let Some(norm) = normalize_proxy_url(&candidate) {
                    socks_fallback.get_or_insert(norm);
                }
            }
            Some("socks4") | Some("socks4a") => {
                let candidate = if addr.contains("://") {
                    addr.to_string()
                } else {
                    format!("socks4a://{addr}")
                };
                if let Some(norm) = normalize_proxy_url(&candidate) {
                    socks_fallback.get_or_insert(norm);
                }
            }
            _ => {}
        }
    }
    http_fallback.or(socks_fallback)
}

#[cfg(windows)]
mod imp {
    use super::{is_vpn_adapter, NetworkAdapter, SystemProxyConfig};
    use std::net::Ipv4Addr;
    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, GlobalFree, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinHttp::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn take(p: *mut u16) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        GlobalFree(p as _);
        Some(s)
    }

    unsafe fn read_pwstr(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }

    pub fn read_adapters() -> Vec<NetworkAdapter> {
        let mut out = Vec::new();
        unsafe {
            let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
            let mut size: u32 = 16 * 1024;
            let mut buf: Vec<u8> = vec![0u8; size as usize];
            let mut ret = GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                std::ptr::null(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut size,
            );
            if ret == ERROR_BUFFER_OVERFLOW {
                buf.resize(size as usize, 0);
                ret = GetAdaptersAddresses(
                    AF_INET as u32,
                    flags,
                    std::ptr::null(),
                    buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                    &mut size,
                );
            }
            if ret != NO_ERROR {
                return out;
            }
            let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
            while !cur.is_null() {
                let a = &*cur;
                if a.OperStatus == IfOperStatusUp && a.IfType != 24 {
                    // Find first usable IPv4 unicast address
                    let mut ipv4 = String::new();
                    let mut u = a.FirstUnicastAddress;
                    while !u.is_null() {
                        let ua = &*u;
                        if !ua.Address.lpSockaddr.is_null() {
                            let sa = &*ua.Address.lpSockaddr;
                            if sa.sa_family == AF_INET {
                                let sin = &*(ua.Address.lpSockaddr as *const SOCKADDR_IN);
                                let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.S_un.S_addr));
                                if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() {
                                    ipv4 = ip.to_string();
                                    break;
                                }
                            }
                        }
                        u = ua.Next;
                    }
                    if !ipv4.is_empty() {
                        let friendly_name = read_pwstr(a.FriendlyName);
                        let description = read_pwstr(a.Description);
                        let is_vpn = is_vpn_adapter(&friendly_name, &description, a.IfType);
                        out.push(NetworkAdapter {
                            friendly_name,
                            description,
                            ipv4,
                            is_vpn,
                        });
                    }
                }
                cur = a.Next;
            }
        }
        // Put VPN adapters first so UI lists them prominently
        out.sort_by_key(|a| !a.is_vpn);
        out
    }

    pub fn read_config() -> SystemProxyConfig {
        let mut out = SystemProxyConfig::default();
        unsafe {
            let mut c: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = std::mem::zeroed();
            if WinHttpGetIEProxyConfigForCurrentUser(&mut c) != 0 {
                out.auto_detect = c.fAutoDetect != 0;
                out.pac_url = take(c.lpszAutoConfigUrl).filter(|s| !s.trim().is_empty());
                out.fixed_proxy = take(c.lpszProxy).filter(|s| !s.trim().is_empty());
                out.bypass = take(c.lpszProxyBypass).filter(|s| !s.trim().is_empty());
            }
        }
        // Fallback: direct HKCU Internet Settings read (some VPN/proxy clients update
        // registry directly without sending InternetSetOption refresh broadcasts).
        const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        if out.fixed_proxy.is_none() {
            if crate::winreg::native::get_hkcu_dword(SUBKEY, "ProxyEnable") == Some(1) {
                if let Some(srv) = crate::winreg::native::get_hkcu_string(SUBKEY, "ProxyServer")
                    .filter(|s| !s.trim().is_empty())
                {
                    out.fixed_proxy = Some(srv);
                    if out.bypass.is_none() {
                        out.bypass = crate::winreg::native::get_hkcu_string(SUBKEY, "ProxyOverride")
                            .filter(|s| !s.trim().is_empty());
                    }
                }
            }
        }
        if out.pac_url.is_none() {
            out.pac_url = crate::winreg::native::get_hkcu_string(SUBKEY, "AutoConfigURL")
                .filter(|s| !s.trim().is_empty());
        }
        out
    }

    pub fn resolve_pac(url: &str, auto: bool, pac: Option<&str>) -> Option<String> {
        unsafe {
            let agent = wide("CX Downloader");
            let session = WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if session.is_null() {
                return None;
            }
            WinHttpSetTimeouts(session, 2500, 2500, 2500, 2500);
            let pac_w = pac.map(wide);
            let mut o: WINHTTP_AUTOPROXY_OPTIONS = std::mem::zeroed();
            if let Some(p) = &pac_w {
                o.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL;
                o.lpszAutoConfigUrl = p.as_ptr();
            } else if auto {
                o.dwFlags = WINHTTP_AUTOPROXY_AUTO_DETECT;
                o.dwAutoDetectFlags = WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A;
            } else {
                WinHttpCloseHandle(session);
                return None;
            }
            let url_w = wide(url);
            let mut info: WINHTTP_PROXY_INFO = std::mem::zeroed();
            let ok = WinHttpGetProxyForUrl(session, url_w.as_ptr(), &mut o, &mut info) != 0;
            WinHttpCloseHandle(session);
            if !ok {
                return None;
            }
            let list = take(info.lpszProxy);
            let _ = take(info.lpszProxyBypass);
            if info.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY {
                list.filter(|s| !s.trim().is_empty())
            } else {
                None
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{NetworkAdapter, SystemProxyConfig};
    pub fn read_adapters() -> Vec<NetworkAdapter> {
        Vec::new()
    }
    pub fn read_config() -> SystemProxyConfig {
        SystemProxyConfig::default()
    }
    pub fn resolve_pac(_url: &str, _auto: bool, _pac: Option<&str>) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        b64_encode, compose_proxy_url, host_bypassed, is_vpn_adapter, normalize_proxy_url,
        parse_proxy_parts, pick, ProxyMode,
    };

    #[test]
    fn pac_and_windows_proxy_entries_parse_http_https_and_socks() {
        assert_eq!(pick("127.0.0.1:7890", "https://x/").as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(pick("proxy:8080; backup:3128", "https://x/").as_deref(), Some("http://proxy:8080"));
        assert_eq!(pick("http=a:80;https=b:443", "https://x/").as_deref(), Some("http://b:443"));
        assert_eq!(pick("http=a:80;https=b:443", "http://x/").as_deref(), Some("http://a:80"));
        assert_eq!(pick("http=a:80", "https://x/").as_deref(), Some("http://a:80"));
        assert_eq!(pick("socks=127.0.0.1:10808", "https://x/").as_deref(), Some("socks5h://127.0.0.1:10808"));
        assert_eq!(pick("SOCKS5 127.0.0.1:1080; DIRECT", "https://x/").as_deref(), Some("socks5h://127.0.0.1:1080"));
        assert_eq!(pick("", "https://x/"), None);
    }

    #[test]
    fn proxy_url_normalizes_bare_and_socks5_and_socks4() {
        assert_eq!(normalize_proxy_url("127.0.0.1:7890").as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(normalize_proxy_url("socks5://127.0.0.1:1080").as_deref(), Some("socks5h://127.0.0.1:1080"));
        assert_eq!(normalize_proxy_url("socks4://127.0.0.1:1080").as_deref(), Some("socks4a://127.0.0.1:1080"));
        assert_eq!(normalize_proxy_url("https://proxy.example:8443/").as_deref(), Some("https://proxy.example:8443"));
        assert_eq!(normalize_proxy_url("   "), None);
    }

    #[test]
    fn proxy_parts_roundtrip_with_credentials() {
        let u = compose_proxy_url("socks5h", "127.0.0.1", "10808", "alice", "s@cr:et/1 #2").unwrap();
        assert_eq!(u, "socks5h://alice:s%40cr%3Aet%2F1%20%232@127.0.0.1:10808");
        let (proto, host, port, user, pass) = parse_proxy_parts(&u);
        assert_eq!(proto, "socks5h");
        assert_eq!(host, "127.0.0.1");
        assert_eq!(port, "10808");
        assert_eq!(user, "alice");
        assert_eq!(pass, "s@cr:et/1 #2");
    }

    #[test]
    fn pac_direct_first_and_ipv6_bypass_do_not_leak() {
        assert_eq!(pick("DIRECT; PROXY backup:8080", "https://x/"), None);
        assert_eq!(pick("HTTPS secure.proxy:8443", "https://x/").as_deref(), Some("https://secure.proxy:8443"));
        assert!(!host_bypassed("2606:4700:4700::1111", "<local>"));
        assert!(host_bypassed("fe80::1", "fe80::*"));
    }

    #[test]
    fn vpn_adapter_classifier_matches_tunnels_and_skips_vms() {
        assert!(is_vpn_adapter("WireGuard", "WireGuard Tunnel", 53));
        assert!(is_vpn_adapter("CloudflareWARP", "Wintun Userspace Tunnel", 53));
        assert!(is_vpn_adapter("ProtonVPN", "TAP-Windows Adapter V9", 6));
        assert!(is_vpn_adapter("sing-box", "Wintun Adapter", 53));
        assert!(!is_vpn_adapter("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter", 6));
        assert!(!is_vpn_adapter("Ethernet", "Realtek PCIe GbE Family Controller", 6));
        assert!(!is_vpn_adapter("Teredo", "Teredo Tunneling Pseudo-Interface", 131));
    }

    #[test]
    fn bypass_rules_skip_local_and_wildcards() {
        assert!(host_bypassed("localhost", ""));
        assert!(host_bypassed("127.0.0.1", ""));
        assert!(host_bypassed("intranet", "<local>"));
        assert!(host_bypassed("192.168.1.50", "192.168.*;10.*"));
        assert!(host_bypassed("api.corp.local", "*.corp.local"));
        assert!(!host_bypassed("download.blender.org", "<local>;127.*;192.168.*"));
    }

    #[test]
    fn proxy_mode_and_base64_work() {
        assert_eq!(ProxyMode::from_str("manual"), ProxyMode::Manual);
        assert_eq!(ProxyMode::from_str("direct"), ProxyMode::Direct);
        assert_eq!(ProxyMode::from_str("system"), ProxyMode::System);
        assert_eq!(ProxyMode::from_str("anything"), ProxyMode::Auto);
        assert_eq!(b64_encode(b"user:pass"), "dXNlcjpwYXNz");
    }
}
