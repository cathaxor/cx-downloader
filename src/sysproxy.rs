//! Live system proxy detection for HTTP, HTTPS, SOCKS4/SOCKS5, and PAC/WPAD.
//!
//! Because `reqwest` is compiled with `default-features = false` (rustls),
//! Windows registry/WinHTTP system proxy settings are NOT read automatically
//! unless we query them explicitly. Furthermore, users frequently connect or
//! disconnect VPN/proxy clients (Clash, v2rayN, Sing-box, Shadowsocks, Psiphon,
//! Windscribe, Windows Proxy Settings) *while* CX Downloader is already open.
//!
//! This module therefore:
//! 1. Reads Windows fixed System Proxy (`ProxyEnable` / `lpszProxy`), bypass
//!    rules (`lpszProxyBypass`), and PAC/WPAD scripts via WinHTTP.
//! 2. Supports `http=`, `https=`, `socks=`, `socks5=`, `socks4=`, and bare
//!    `host:port` entries (converting `socks=` to `socks5h://` so DNS also
//!    resolves cleanly through the VPN/proxy tunnel).
//! 3. Falls back to `HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY` env vars
//!    (honoring `NO_PROXY`).
//! 4. Re-checks live OS settings every 3 seconds (never frozen at startup) so
//!    connecting or disconnecting a VPN/proxy client takes effect immediately.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// How long OS proxy settings are cached before re-reading (3s = instant VPN toggle response).
const SYS_CFG_TTL_SECS: u64 = 3;
/// How long per-host PAC script results are cached.
const PAC_CACHE_SECS: u64 = 60;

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
/// - Preserves `http://`, `https://`, `socks4://`, `socks4a://`, `socks5h://`
pub fn normalize_proxy_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.contains(['\r', '\n', ' ']) {
        return None;
    }
    let with_scheme = if s.contains("://") {
        let low = s.to_ascii_lowercase();
        if let Some(rest) = s.strip_prefix("socks5://").or_else(|| {
            low.starts_with("socks5://").then(|| &s[9..])
        }) {
            format!("socks5h://{rest}")
        } else if let Some(rest) = s.strip_prefix("socks://").or_else(|| {
            low.starts_with("socks://").then(|| &s[8..])
        }) {
            format!("socks5h://{rest}")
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

fn current_sys_config() -> SystemProxyConfig {
    static CACHE: OnceLock<Mutex<(Instant, SystemProxyConfig)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now()
                .checked_sub(std::time::Duration::from_secs(60))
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

/// True when any system proxy (Windows fixed proxy, PAC/WPAD, or env proxy) is active right now.
pub fn auto_configured() -> bool {
    let cfg = current_sys_config();
    cfg.fixed_proxy.is_some()
        || cfg.auto_detect
        || cfg.pac_url.is_some()
        || env_proxy_any().is_some()
}

/// True when either an explicit `proxy_url` OR a live system proxy is active.
pub fn has_active_proxy(explicit_proxy: &str) -> bool {
    !explicit_proxy.trim().is_empty() || auto_configured()
}

/// Short human-readable label of the currently active system proxy (for UI status bar & Settings).
pub fn active_system_proxy_label() -> Option<String> {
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
    None
}

/// Resolve the active system proxy for `url` ("http://host:port", "socks5h://host:port", ...),
/// honoring bypass lists (`<local>`, `localhost`, `127.*`, `NO_PROXY`). `None` = go direct.
pub fn proxy_for(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str().unwrap_or("");
    if host.is_empty() {
        return None;
    }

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
        let key = format!("{}://{}", parsed.scheme(), host);
        static PAC_CACHE: OnceLock<Mutex<HashMap<String, (Instant, Option<String>)>>> = OnceLock::new();
        let cache = PAC_CACHE.get_or_init(Default::default);
        if let Some((at, v)) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            if at.elapsed().as_secs() < PAC_CACHE_SECS {
                return v;
            }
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

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    h == "localhost"
        || h == "::1"
        || h.starts_with("127.")
        || h.ends_with(".localhost")
}

/// Match `host` against Windows `ProxyOverride` / `NO_PROXY` patterns
/// (e.g. `<local>;localhost;127.*;10.*;192.168.*;*.corp.local`).
pub fn host_bypassed(host: &str, bypass_list: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    if is_loopback_host(&h) {
        return true;
    }
    for raw in bypass_list.split([';', ',', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
        let pat = raw.to_ascii_lowercase();
        if pat == "<local>" {
            if !h.contains('.') {
                return true;
            }
            continue;
        }
        if pat == "*" {
            return true;
        }
        // Strip optional port suffix in pattern (e.g. `127.0.0.1:8080`)
        let pat = pat.split(':').next().unwrap_or(&pat);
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
        // Handle PAC directives like `PROXY host:port`, `SOCKS5 host:port`, `DIRECT`
        let upper = raw.to_ascii_uppercase();
        if upper == "DIRECT" {
            continue;
        }
        let item = if let Some(rest) = raw.strip_prefix("PROXY ").or_else(|| raw.strip_prefix("proxy ")) {
            rest.trim()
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
        } else {
            raw
        };

        // Split `scheme=addr` (Windows Internet Settings format)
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
    use super::SystemProxyConfig;
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Networking::WinHttp::*;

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
        if out.fixed_proxy.is_none() {
            const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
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
    use super::SystemProxyConfig;
    pub fn read_config() -> SystemProxyConfig {
        SystemProxyConfig::default()
    }
    pub fn resolve_pac(_url: &str, _auto: bool, _pac: Option<&str>) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{host_bypassed, normalize_proxy_url, pick};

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
    fn proxy_url_normalizes_bare_and_socks5() {
        assert_eq!(normalize_proxy_url("127.0.0.1:7890").as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(normalize_proxy_url("socks5://127.0.0.1:1080").as_deref(), Some("socks5h://127.0.0.1:1080"));
        assert_eq!(normalize_proxy_url("https://proxy.example:8443/").as_deref(), Some("https://proxy.example:8443"));
        assert_eq!(normalize_proxy_url("   "), None);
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
}
