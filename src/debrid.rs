//! Debrid service integration for CX Downloader (Real-Debrid, AllDebrid, Premiumize).
//! Unrestricts premium file hosts (Rapidgator, 1fichier, Mega, Turbobit, DDownload, etc.)
//! and converts magnet/torrent links into high-speed direct downloads over HTTP/HTTPS.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

/// Supported Debrid service providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DebridService {
    #[default]
    RealDebrid,
    AllDebrid,
    Premiumize,
}

impl DebridService {
    pub fn label(self) -> &'static str {
        match self {
            Self::RealDebrid => "Real-Debrid",
            Self::AllDebrid => "AllDebrid",
            Self::Premiumize => "Premiumize",
        }
    }

    pub fn default_api_url(self) -> &'static str {
        match self {
            Self::RealDebrid => "https://api.real-debrid.com/rest/1.0",
            Self::AllDebrid => "https://api.alldebrid.com/v4",
            Self::Premiumize => "https://www.premiumize.me/api",
        }
    }
}

/// Debrid configuration and authentication credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebridConfig {
    pub enabled: bool,
    pub service: DebridService,
    pub api_key: String,
    pub auto_unrestrict: bool,
    pub send_torrents_to_cloud: bool,
}

impl Default for DebridConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            service: DebridService::RealDebrid,
            api_key: String::new(),
            auto_unrestrict: true,
            send_torrents_to_cloud: false,
        }
    }
}

/// Result returned from unrestricting a link through a Debrid service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnrestrictedResult {
    pub original_url: String,
    pub download_url: String,
    pub file_name: String,
    pub file_size: Option<u64>,
    pub service: DebridService,
}

/// Checks if a URL belongs to a known file hosting provider supported by Debrid services.
pub fn is_debrid_host(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    const HOSTS: &[&str] = &[
        "rapidgator.net",
        "rg.to",
        "1fichier.com",
        "turbobit.net",
        "nitroflare.com",
        "ddownload.com",
        "katfile.com",
        "filefactory.com",
        "uptobox.com",
        "mediafire.com",
        "mega.nz",
        "mega.co.nz",
        "alfafile.net",
        "uploady.io",
        "drop.download",
        "wdupload.com",
        "hexload.com",
        "fikper.com",
        "fastclick.to",
        "clicknupload.click",
        "userscloud.com",
        "send.cm",
        "streamtape.com",
        "voe.sx",
    ];

    HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

const DEBRID_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);
const MAX_DEBRID_JSON: usize = 2 * 1024 * 1024;

/// Scrub any secret API key before surfacing an HTTP/network error to the UI or logs.
fn redact_secret(err: impl std::fmt::Display, secret: &str) -> String {
    let mut s = err.to_string();
    if !secret.is_empty() {
        s = s.replace(secret, "[REDACTED]");
        let enc = urlencoding_minimal(secret);
        if !enc.is_empty() {
            s = s.replace(&enc, "[REDACTED]");
        }
    }
    if s.len() > 240 {
        let cut = s
            .char_indices()
            .take_while(|(i, _)| *i <= 240)
            .last()
            .map(|(i, _)| i)
            .unwrap_or(0);
        s.truncate(cut);
    }
    s
}

async fn read_json_bounded(mut res: reqwest::Response, secret: &str) -> Result<serde_json::Value> {
    let mut buf = Vec::new();
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|e| anyhow!("Debrid response error: {}", redact_secret(e, secret)))?
    {
        if buf.len().saturating_add(chunk.len()) > MAX_DEBRID_JSON {
            return Err(anyhow!("Debrid API response exceeded 2 MiB limit"));
        }
        buf.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&buf).map_err(|e| anyhow!("Invalid Debrid JSON response: {e}"))
}

fn validate_debrid_download_url(download: &str) -> Result<String> {
    let t = download.trim();
    if !(t.starts_with("http://") || t.starts_with("https://")) {
        return Err(anyhow!("Debrid returned an unsupported download URL scheme"));
    }
    Ok(t.to_string())
}

/// Verifies user API key and returns account status / expiration message.
pub async fn verify_account(config: &DebridConfig, client: &reqwest::Client) -> Result<String> {
    let key = config.api_key.trim();
    if key.is_empty() {
        return Err(anyhow!("API key is empty"));
    }

    match config.service {
        DebridService::RealDebrid => {
            let res = client
                .get(format!("{}/user", DebridService::RealDebrid.default_api_url()))
                .bearer_auth(key)
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("Real-Debrid request failed: {}", redact_secret(e, key)))?;
            if !res.status().is_success() {
                return Err(anyhow!("Real-Debrid auth failed with HTTP {}", res.status()));
            }
            let v = read_json_bounded(res, key).await?;
            let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("User");
            let ptype = v.get("type").and_then(|x| x.as_str()).unwrap_or("free");
            let exp = v.get("expiration").and_then(|x| x.as_str()).unwrap_or("unknown");
            Ok(format!("Connected: {username} ({ptype}, expires: {exp})"))
        }
        DebridService::AllDebrid => {
            // Send AllDebrid API key via Authorization Bearer header (never in URL query).
            let res = client
                .get(format!(
                    "{}/user?agent=CXDownloader",
                    DebridService::AllDebrid.default_api_url()
                ))
                .bearer_auth(key)
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("AllDebrid request failed: {}", redact_secret(e, key)))?;
            if !res.status().is_success() {
                return Err(anyhow!("AllDebrid auth failed with HTTP {}", res.status()));
            }
            let v = read_json_bounded(res, key).await?;
            if v.get("status").and_then(|x| x.as_str()) != Some("success") {
                let err = v.get("error").and_then(|x| x.get("message")).and_then(|m| m.as_str()).unwrap_or("Auth error");
                return Err(anyhow!("AllDebrid error: {err}"));
            }
            let user = v.get("data").and_then(|d| d.get("user"));
            let username = user.and_then(|u| u.get("username")).and_then(|x| x.as_str()).unwrap_or("User");
            let is_premium = user.and_then(|u| u.get("isPremium")).and_then(|x| x.as_bool()).unwrap_or(false);
            Ok(format!("Connected: {username} (Premium: {is_premium})"))
        }
        DebridService::Premiumize => {
            let res = client
                .post(format!(
                    "{}/account/info",
                    DebridService::Premiumize.default_api_url()
                ))
                .form(&[("apikey", key)])
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("Premiumize request failed: {}", redact_secret(e, key)))?;
            if !res.status().is_success() {
                return Err(anyhow!("Premiumize auth failed with HTTP {}", res.status()));
            }
            let v = read_json_bounded(res, key).await?;
            let status = v.get("status").and_then(|x| x.as_str()).unwrap_or("unknown");
            let premium_until = v.get("premium_until").and_then(|x| x.as_f64()).unwrap_or(0.0);
            if status != "success" {
                let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("Auth error");
                return Err(anyhow!("Premiumize error: {msg}"));
            }
            Ok(format!("Connected: Premium active (until timestamp {premium_until:.0})"))
        }
    }
}

/// Unrestricts a file hoster link into a direct download URL.
pub async fn unrestrict_link(url: &str, config: &DebridConfig, client: &reqwest::Client) -> Result<UnrestrictedResult> {
    let key = config.api_key.trim();
    if key.is_empty() {
        return Err(anyhow!("Debrid API key is not configured"));
    }

    match config.service {
        DebridService::RealDebrid => {
            let endpoint = format!("{}/unrestrict/link", DebridService::RealDebrid.default_api_url());
            let res = client
                .post(endpoint)
                .bearer_auth(key)
                .form(&[("link", url)])
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("Real-Debrid request failed: {}", redact_secret(e, key)))?;

            if !res.status().is_success() {
                let status = res.status();
                let txt = res.text().await.unwrap_or_default();
                let clean: String = txt.chars().take(180).collect();
                return Err(anyhow!("Real-Debrid unrestrict failed (HTTP {status}): {clean}"));
            }

            let v = read_json_bounded(res, key).await?;
            let download = validate_debrid_download_url(
                v.get("download").and_then(|d| d.as_str()).ok_or_else(|| anyhow!("No download link in response"))?,
            )?;
            let filename = v.get("filename").and_then(|f| f.as_str()).unwrap_or("download").to_string();
            let filesize = v.get("filesize").and_then(|s| s.as_u64()).filter(|&n| n > 0);

            Ok(UnrestrictedResult {
                original_url: url.to_string(),
                download_url: download,
                file_name: filename,
                file_size: filesize,
                service: DebridService::RealDebrid,
            })
        }
        DebridService::AllDebrid => {
            let endpoint = format!(
                "{}/link/unlock?agent=CXDownloader&link={}",
                DebridService::AllDebrid.default_api_url(),
                urlencoding_minimal(url)
            );
            let res = client
                .get(endpoint)
                .bearer_auth(key)
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("AllDebrid request failed: {}", redact_secret(e, key)))?;
            if !res.status().is_success() {
                return Err(anyhow!("AllDebrid unrestrict request failed: HTTP {}", res.status()));
            }
            let v = read_json_bounded(res, key).await?;
            if v.get("status").and_then(|x| x.as_str()) != Some("success") {
                let err = v.get("error").and_then(|x| x.get("message")).and_then(|m| m.as_str()).unwrap_or("Unrestrict failed");
                return Err(anyhow!("AllDebrid error: {err}"));
            }
            let data = v.get("data").ok_or_else(|| anyhow!("Missing data field in AllDebrid response"))?;
            let download = validate_debrid_download_url(
                data.get("link").and_then(|d| d.as_str()).ok_or_else(|| anyhow!("No link in response"))?,
            )?;
            let filename = data.get("filename").and_then(|f| f.as_str()).unwrap_or("download").to_string();
            let filesize = data.get("filesize").and_then(|s| s.as_u64()).filter(|&n| n > 0);

            Ok(UnrestrictedResult {
                original_url: url.to_string(),
                download_url: download,
                file_name: filename,
                file_size: filesize,
                service: DebridService::AllDebrid,
            })
        }
        DebridService::Premiumize => {
            let endpoint = format!(
                "{}/transfer/directdl",
                DebridService::Premiumize.default_api_url()
            );
            let res = client
                .post(endpoint)
                .form(&[("apikey", key), ("src", url)])
                .timeout(DEBRID_TIMEOUT)
                .send()
                .await
                .map_err(|e| anyhow!("Premiumize request failed: {}", redact_secret(e, key)))?;
            if !res.status().is_success() {
                return Err(anyhow!("Premiumize unrestrict request failed: HTTP {}", res.status()));
            }
            let v = read_json_bounded(res, key).await?;
            if v.get("status").and_then(|x| x.as_str()) != Some("success") {
                let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("Premiumize unrestrict error");
                return Err(anyhow!("Premiumize error: {msg}"));
            }
            let download = validate_debrid_download_url(
                v.get("location").and_then(|l| l.as_str()).ok_or_else(|| anyhow!("No location in response"))?,
            )?;
            let filename = v.get("filename").and_then(|f| f.as_str()).unwrap_or("download").to_string();
            let filesize = v.get("filesize").and_then(|s| s.as_u64()).filter(|&n| n > 0);

            Ok(UnrestrictedResult {
                original_url: url.to_string(),
                download_url: download,
                file_name: filename,
                file_size: filesize,
                service: DebridService::Premiumize,
            })
        }
    }
}

fn urlencoding_minimal(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => {
                encoded.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    encoded
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_debrid_host() {
        assert!(is_debrid_host("https://rapidgator.net/file/123456/sample.zip.html"));
        assert!(is_debrid_host("https://rg.to/file/abcdef123/sample.zip.html"));
        assert!(is_debrid_host("https://1fichier.com/?abcdef123"));
        assert!(is_debrid_host("https://turbobit.net/abcdef123.html"));
        assert!(is_debrid_host("https://mega.nz/file/abc#xyz"));
        assert!(is_debrid_host("https://ddownload.com/12345/test.iso"));
        assert!(!is_debrid_host("https://example.com/regular_file.zip"));
        assert!(!is_debrid_host("https://github.com/rust-lang/rust"));
        assert!(!is_debrid_host("https://example.com/arg.torrent"));
        assert!(!is_debrid_host("https://example.org.to/download"));
        assert!(!is_debrid_host("https://example.com/?ref=mega.nz"));
        assert!(is_debrid_host("https://www.rapidgator.net/file/123456/sample.zip"));
    }

    #[test]
    fn test_debrid_service_labels() {
        assert_eq!(DebridService::RealDebrid.label(), "Real-Debrid");
        assert_eq!(DebridService::AllDebrid.label(), "AllDebrid");
        assert_eq!(DebridService::Premiumize.label(), "Premiumize");
    }

    #[test]
    fn test_urlencoding_minimal() {
        assert_eq!(urlencoding_minimal("https://rapidgator.net/file/123"), "https%3A%2F%2Frapidgator.net%2Ffile%2F123");
    }
}
