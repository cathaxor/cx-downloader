//! Direct-download resolvers for popular file hosters:
//! - **MediaFire** (`mediafire.com/file/...`, `mediafire.com/view/...`)
//! - **Pixeldrain** (`pixeldrain.com/u/<id>`, `pixeldrain.com/l/<id>`)
//! - **Gofile** (`gofile.io/d/<id>`)
//! - **Buzzheavier** (`buzzheavier.com/<id>`, `bzzhr.co/<id>`, `fuckingfast.co/<id>`)
//! - **1Fichier** (`1fichier.com/?<id>`)
//!
//! Each resolver turns a landing/share page URL into a direct binary file URL
//! (plus optional session cookie when the host requires one, such as Gofile).

use anyhow::{anyhow, Context, Result};
use std::time::Duration;

const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
const REQ_TIMEOUT: Duration = Duration::from_secs(20);

/// Resolved direct download target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// Direct binary download URL.
    pub url: String,
    /// Optional suggested filename when the hoster API exposes it.
    pub filename: Option<String>,
    /// Optional `Cookie` header needed for the direct download request.
    pub cookie: Option<String>,
    /// Optional `Referer` header needed for the direct download request.
    pub referer: Option<String>,
}

/// Which supported file hoster a URL belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hoster {
    MediaFire,
    PixeldrainFile(String),
    Gofile(String),
    Buzzheavier,
    OneFichier,
}

fn host_of(u: &url::Url) -> String {
    u.host_str().unwrap_or("").to_ascii_lowercase()
}

fn is_valid_token(s: &str, min: usize, max: usize) -> bool {
    s.len() >= min
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Classify `raw` as a supported file-hoster landing page. Returns `None` for
/// direct CDN links (already resolved) or unrelated URLs.
pub fn classify(raw: &str) -> Option<Hoster> {
    let u = url::Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = host_of(&u);
    let segs: Vec<&str> = u
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    // MediaFire landing pages: mediafire.com/file/<key>/..., /view/<key>, /download/<key>
    // Never re-resolve already-direct download*.mediafire.com URLs.
    if host == "mediafire.com" || host == "www.mediafire.com" {
        if matches!(segs.first().copied(), Some("file" | "file_premium" | "view" | "download"))
            && segs.len() >= 2
        {
            return Some(Hoster::MediaFire);
        }
        return None;
    }

    // Pixeldrain: pixeldrain.com/u/<id> -> pixeldrain.com/api/file/<id>?download
    if host == "pixeldrain.com" || host == "www.pixeldrain.com" || host == "pixeldrain.net" {
        if segs.len() >= 2 && segs[0] == "u" && is_valid_token(segs[1], 4, 32) {
            return Some(Hoster::PixeldrainFile(segs[1].to_string()));
        }
        return None;
    }

    // Gofile: gofile.io/d/<id>
    if host == "gofile.io" || host == "www.gofile.io" {
        if segs.len() >= 2 && segs[0] == "d" && is_valid_token(segs[1], 4, 32) {
            return Some(Hoster::Gofile(segs[1].to_string()));
        }
        return None;
    }

    // Buzzheavier: buzzheavier.com/<id> or bzzhr.co/<id>
    if host == "buzzheavier.com"
        || host == "www.buzzheavier.com"
        || host == "bzzhr.co"
        || host == "www.bzzhr.co"
    {
        // Landing page is /<id> (not /<id>/download or /f/...)
        if segs.len() == 1 && is_valid_token(segs[0], 6, 32) {
            return Some(Hoster::Buzzheavier);
        }
        return None;
    }

    // 1Fichier: 1fichier.com/?<id>
    if host == "1fichier.com" || host == "www.1fichier.com" {
        if segs.is_empty() {
            if let Some(q) = u.query() {
                let id = q.split('&').next().unwrap_or("");
                if is_valid_token(id, 8, 40) {
                    return Some(Hoster::OneFichier);
                }
            }
        }
        return None;
    }

    None
}

/// True when `url` is a supported file-hoster share page that should be
/// resolved before downloading.
pub fn is_hoster_url(url: &str) -> bool {
    classify(url).is_some()
}

/// Resolve a supported file-hoster page URL into a direct download target.
pub async fn resolve(client: &reqwest::Client, raw: &str, user_agent: &str) -> Result<Resolved> {
    let Some(hoster) = classify(raw) else {
        return Ok(Resolved {
            url: raw.to_string(),
            filename: None,
            cookie: None,
            referer: None,
        });
    };
    let ua = if user_agent.trim().is_empty() {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    } else {
        user_agent
    };
    match hoster {
        Hoster::PixeldrainFile(id) => {
            let direct = format!("https://pixeldrain.com/api/file/{id}?download");
            Ok(Resolved {
                url: direct,
                filename: None,
                cookie: None,
                referer: Some(raw.to_string()),
            })
        }
        Hoster::MediaFire => resolve_mediafire(client, raw, ua).await,
        Hoster::Gofile(id) => resolve_gofile(client, &id, raw, ua).await,
        Hoster::Buzzheavier => resolve_buzzheavier(client, raw, ua).await,
        Hoster::OneFichier => resolve_onefichier(client, raw, ua).await,
    }
}

async fn read_capped_text(resp: reqwest::Response) -> Result<String> {
    use futures_util::StreamExt;
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = tokio::time::timeout(REQ_TIMEOUT, stream.next())
        .await
        .map_err(|_| anyhow!("hoster page read timed out"))?
    {
        let chunk = chunk?;
        let remain = MAX_HTML_BYTES.saturating_sub(buf.len());
        if remain == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..chunk.len().min(remain)]);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Extract MediaFire's direct CDN link from the landing page HTML.
pub fn extract_mediafire_link(html: &str) -> Option<String> {
    // Primary: id="downloadButton" ... href="https://downloadXXXX.mediafire.com/..."
    for needle in ["id=\"downloadButton\"", "id='downloadButton'", "aria-label=\"Download file\""] {
        if let Some(pos) = html.find(needle) {
            let start = pos.saturating_sub(256);
            let end = (pos + 1024).min(html.len());
            let window = &html[start..end];
            if let Some(u) = find_http_attr(window, "href") {
                if u.contains("mediafire.com/") && !u.ends_with('#') {
                    return Some(u);
                }
            }
        }
    }
    // Fallback: any direct download*.mediafire.com link in the page
    for prefix in ["https://download", "http://download"] {
        let mut rest = html;
        while let Some(i) = rest.find(prefix) {
            let tail = &rest[i..];
            let end = tail
                .find(|c: char| matches!(c, '"' | '\'' | '<' | '>' | ' ' | '\r' | '\n'))
                .unwrap_or(tail.len());
            let cand = &tail[..end];
            if cand.contains(".mediafire.com/") {
                return Some(unescape_basic_url(cand));
            }
            rest = &tail[prefix.len()..];
        }
    }
    None
}

async fn resolve_mediafire(client: &reqwest::Client, raw: &str, ua: &str) -> Result<Resolved> {
    let resp = client
        .get(raw)
        .header("User-Agent", ua)
        .timeout(REQ_TIMEOUT)
        .send()
        .await
        .context("fetching MediaFire page")?;
    if !resp.status().is_success() {
        return Err(anyhow!("MediaFire returned HTTP {}", resp.status()));
    }
    // If MediaFire already redirected straight to the binary file, return it!
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ct.contains("text/html") && !ct.is_empty() {
        return Ok(Resolved {
            url: resp.url().to_string(),
            filename: None,
            cookie: None,
            referer: Some(raw.to_string()),
        });
    }
    let html = read_capped_text(resp).await?;
    let direct = extract_mediafire_link(&html)
        .ok_or_else(|| anyhow!("MediaFire direct download link not found (file may be removed or require browser verification)"))?;
    Ok(Resolved {
        url: direct,
        filename: None,
        cookie: None,
        referer: Some(raw.to_string()),
    })
}

/// Parse Gofile contents API JSON to extract the first direct file `(link, filename)`.
pub fn parse_gofile_contents(json: &serde_json::Value) -> Result<(String, Option<String>)> {
    if json.get("status").and_then(|s| s.as_str()) != Some("ok") {
        let st = json.get("status").and_then(|s| s.as_str()).unwrap_or("error");
        return Err(anyhow!("Gofile API error: {st}"));
    }
    let data = json.get("data").ok_or_else(|| anyhow!("Gofile response missing data"))?;
    if data.get("passwordStatus").and_then(|s| s.as_str()) == Some("passwordRequired") {
        return Err(anyhow!("Gofile folder is password-protected"));
    }
    // If the content itself is a file
    if let Some(link) = data.get("link").and_then(|v| v.as_str()).filter(|s| s.starts_with("http")) {
        let name = data.get("name").and_then(|v| v.as_str()).map(str::to_string);
        return Ok((link.to_string(), name));
    }
    // Otherwise pick the first file entry inside `children`
    if let Some(children) = data.get("children").and_then(|c| c.as_object()) {
        for (_k, entry) in children {
            if entry.get("type").and_then(|t| t.as_str()) == Some("file") {
                if let Some(link) = entry
                    .get("link")
                    .and_then(|v| v.as_str())
                    .filter(|s| s.starts_with("http"))
                {
                    let name = entry.get("name").and_then(|v| v.as_str()).map(str::to_string);
                    return Ok((link.to_string(), name));
                }
            }
        }
    }
    Err(anyhow!("No downloadable files found in Gofile link"))
}

async fn resolve_gofile(client: &reqwest::Client, id: &str, raw: &str, ua: &str) -> Result<Resolved> {
    // 1. Obtain a guest session token
    let acct_resp = client
        .post("https://api.gofile.io/accounts")
        .header("User-Agent", ua)
        .timeout(REQ_TIMEOUT)
        .send()
        .await
        .context("creating Gofile guest session")?;
    if !acct_resp.status().is_success() {
        return Err(anyhow!("Gofile account API returned HTTP {}", acct_resp.status()));
    }
    let acct_json: serde_json::Value = acct_resp.json().await.context("parsing Gofile account JSON")?;
    let token = acct_json
        .pointer("/data/token")
        .and_then(|v| v.as_str())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| anyhow!("Gofile did not return a guest token"))?
        .to_string();

    // 2. Fetch folder/file contents (Gofile web app token `4fd6sg89d7s6`)
    let contents_url = format!("https://api.gofile.io/contents/{id}?wt=4fd6sg89d7s6");
    let c_resp = client
        .get(&contents_url)
        .header("User-Agent", ua)
        .header("Authorization", format!("Bearer {token}"))
        .timeout(REQ_TIMEOUT)
        .send()
        .await
        .context("fetching Gofile contents")?;
    if !c_resp.status().is_success() {
        return Err(anyhow!("Gofile contents API returned HTTP {}", c_resp.status()));
    }
    let c_json: serde_json::Value = c_resp.json().await.context("parsing Gofile contents JSON")?;
    let (direct, filename) = parse_gofile_contents(&c_json)?;
    Ok(Resolved {
        url: direct,
        filename,
        cookie: Some(format!("accountToken={token}")),
        referer: Some(raw.to_string()),
    })
}

async fn resolve_buzzheavier(client: &reqwest::Client, raw: &str, ua: &str) -> Result<Resolved> {
    let base = raw.trim().trim_end_matches('/');
    let dl_endpoint = format!("{base}/download");
    let resp = client
        .get(&dl_endpoint)
        .header("User-Agent", ua)
        .header("hx-current-url", base)
        .header("hx-request", "true")
        .header("Referer", base)
        .timeout(REQ_TIMEOUT)
        .send()
        .await
        .context("resolving Buzzheavier link")?;

    if let Some(hx) = resp
        .headers()
        .get("hx-redirect")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let resolved_url = if hx.starts_with("http://") || hx.starts_with("https://") {
            hx.to_string()
        } else if let Ok(base_u) = url::Url::parse(base) {
            base_u.join(hx).map(|u| u.to_string()).unwrap_or_else(|_| hx.to_string())
        } else {
            hx.to_string()
        };
        return Ok(Resolved {
            url: resolved_url,
            filename: None,
            cookie: None,
            referer: Some(base.to_string()),
        });
    }
    Err(anyhow!(
        "Buzzheavier did not return a direct download redirect (HTTP {})",
        resp.status()
    ))
}

/// Extract 1Fichier's hidden `adz` token or direct `ok btn-general` link from HTML.
pub fn extract_onefichier_direct(html: &str) -> Option<String> {
    for needle in ["class=\"ok btn-general", "class='ok btn-general", "ok btn-orange"] {
        if let Some(pos) = html.find(needle) {
            let start = pos.saturating_sub(256);
            let end = (pos + 512).min(html.len());
            if let Some(u) = find_http_attr(&html[start..end], "href") {
                return Some(u);
            }
        }
    }
    None
}

pub fn extract_onefichier_adz(html: &str) -> Option<String> {
    let pos = html.find("name=\"adz\"").or_else(|| html.find("name='adz'"))?;
    let start = pos.saturating_sub(128);
    let end = (pos + 256).min(html.len());
    find_attr_value(&html[start..end], "value")
}

async fn resolve_onefichier(client: &reqwest::Client, raw: &str, ua: &str) -> Result<Resolved> {
    let resp = client
        .get(raw)
        .header("User-Agent", ua)
        .timeout(REQ_TIMEOUT)
        .send()
        .await
        .context("fetching 1Fichier page")?;
    if !resp.status().is_success() {
        return Err(anyhow!("1Fichier returned HTTP {}", resp.status()));
    }
    let html = read_capped_text(resp).await?;
    if let Some(direct) = extract_onefichier_direct(&html) {
        return Ok(Resolved {
            url: direct,
            filename: None,
            cookie: None,
            referer: Some(raw.to_string()),
        });
    }
    if let Some(adz) = extract_onefichier_adz(&html) {
        let post_resp = client
            .post(raw)
            .header("User-Agent", ua)
            .header("Referer", raw)
            .form(&[("adz", adz.as_str()), ("dl_no_ssl", "on"), ("dlinline", "on")])
            .timeout(REQ_TIMEOUT)
            .send()
            .await
            .context("submitting 1Fichier download form")?;
        let post_html = read_capped_text(post_resp).await?;
        if let Some(direct) = extract_onefichier_direct(&post_html) {
            return Ok(Resolved {
                url: direct,
                filename: None,
                cookie: None,
                referer: Some(raw.to_string()),
            });
        }
        if post_html.to_ascii_lowercase().contains("must wait") {
            return Err(anyhow!("1Fichier free download cooldown active — wait a few minutes or use Debrid"));
        }
    }
    Err(anyhow!("1Fichier direct link not found (cooldown or browser check may be active)"))
}

fn find_attr_value(slice: &str, attr: &str) -> Option<String> {
    let lower = slice.to_ascii_lowercase();
    for pat in [format!("{attr}=\""), format!("{attr}='")] {
        if let Some(i) = lower.find(&pat) {
            let q = pat.as_bytes()[pat.len() - 1] as char;
            let rest = &slice[i + pat.len()..];
            if let Some(end) = rest.find(q) {
                return Some(unescape_basic_url(&rest[..end]));
            }
        }
    }
    None
}

fn find_http_attr(slice: &str, attr: &str) -> Option<String> {
    find_attr_value(slice, attr)
        .filter(|v| v.starts_with("http://") || v.starts_with("https://"))
}

fn unescape_basic_url(s: &str) -> String {
    s.replace("&amp;", "&").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_supported_hosters_and_skips_direct_cdns() {
        assert_eq!(
            classify("https://www.mediafire.com/file/abc12345/archive.zip/file"),
            Some(Hoster::MediaFire)
        );
        assert_eq!(
            classify("https://download1234.mediafire.com/xyz/archive.zip"),
            None
        );
        assert_eq!(
            classify("https://pixeldrain.com/u/XyZ12345"),
            Some(Hoster::PixeldrainFile("XyZ12345".into()))
        );
        assert_eq!(
            classify("https://pixeldrain.com/api/file/XyZ12345?download"),
            None
        );
        assert_eq!(
            classify("https://gofile.io/d/AbCdEf"),
            Some(Hoster::Gofile("AbCdEf".into()))
        );
        assert_eq!(
            classify("https://buzzheavier.com/a1b2c3d4e5f6"),
            Some(Hoster::Buzzheavier)
        );
        assert_eq!(
            classify("https://buzzheavier.com/a1b2c3d4e5f6/download"),
            None
        );
        assert_eq!(
            classify("https://1fichier.com/?abcdefgh1234"),
            Some(Hoster::OneFichier)
        );
        assert_eq!(classify("https://example.com/file.zip"), None);
    }

    #[test]
    fn extracts_mediafire_direct_link() {
        let html = r#"<a class="input popsok" aria-label="Download file" href="https://download2260.mediafire.com/token123/abc/test.zip" id="downloadButton">Download</a>"#;
        assert_eq!(
            extract_mediafire_link(html).as_deref(),
            Some("https://download2260.mediafire.com/token123/abc/test.zip")
        );
    }

    #[test]
    fn parses_gofile_contents_json() {
        let j = serde_json::json!({
            "status": "ok",
            "data": {
                "children": {
                    "id1": {
                        "type": "file",
                        "name": "game_patch.zip",
                        "link": "https://store1.gofile.io/download/web/id1/game_patch.zip"
                    }
                }
            }
        });
        let (url, name) = parse_gofile_contents(&j).unwrap();
        assert_eq!(url, "https://store1.gofile.io/download/web/id1/game_patch.zip");
        assert_eq!(name.as_deref(), Some("game_patch.zip"));
    }

    #[test]
    fn extracts_onefichier_tokens_and_link() {
        let page = r#"<form method="post"><input type="hidden" name="adz" value="123.456"></form>"#;
        assert_eq!(extract_onefichier_adz(page).as_deref(), Some("123.456"));
        let dl = r#"<a href="https://a-10.1fichier.com/c123456?inline" class="ok btn-general btn-orange">Click here to download</a>"#;
        assert_eq!(
            extract_onefichier_direct(dl).as_deref(),
            Some("https://a-10.1fichier.com/c123456?inline")
        );
    }
}
