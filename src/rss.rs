//! Torrent and Media RSS Feed Auto-Downloader for CX Downloader.
//! Periodically checks RSS 2.0 and Atom feeds, applies inclusion/exclusion filters,
//! and automatically dispatches matching magnet links or torrent enclosures to the queue.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

/// An RSS item containing a torrent or download link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RssItem {
    pub title: String,
    pub link: String,
    pub guid: String,
    pub pub_date: Option<String>,
}

/// A configured RSS feed subscription.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RssFeed {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub include_keywords: Vec<String>,
    pub exclude_keywords: Vec<String>,
    pub auto_download: bool,
    pub last_checked_guid: Option<String>,
}

impl RssFeed {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let u = url.into();
        let n = name.into();
        let uniq = format!(
            "{u}|{n}|{}|{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0),
            SEQ.fetch_add(1, Ordering::Relaxed)
        );
        Self {
            id: format!("{:x}", fnv1a_hash(&uniq)),
            name: n,
            url: u,
            enabled: true,
            include_keywords: Vec::new(),
            exclude_keywords: Vec::new(),
            auto_download: true,
            last_checked_guid: None,
        }
    }

    /// Evaluates whether an item matches this feed's include and exclude filter rules.
    pub fn matches_item(&self, item: &RssItem) -> bool {
        let text = format!("{} {}", item.title, item.link).to_ascii_lowercase();

        // Check exclusions first
        for ex in &self.exclude_keywords {
            let k = ex.trim().to_ascii_lowercase();
            if !k.is_empty() && text.contains(&k) {
                return false;
            }
        }

        // If include keywords are specified, at least one must match
        if !self.include_keywords.is_empty() {
            let mut matched = false;
            for inc in &self.include_keywords {
                let k = inc.trim().to_ascii_lowercase();
                if !k.is_empty() && text.contains(&k) {
                    matched = true;
                    break;
                }
            }
            if !matched {
                return false;
            }
        }

        true
    }
}

/// Parses raw RSS 2.0 (`<item>`) or Atom (`<entry>`) XML into a list of RssItems.
pub fn parse_rss_items(xml: &str) -> Vec<RssItem> {
    let mut items = Vec::new();

    // Parse RSS 2.0 <item ...>...</item> blocks
    for block in extract_xml_blocks(xml, "item") {
        let title = extract_xml_tag(block, "title").unwrap_or_default();
        let link = extract_enclosure_url(block)
            .or_else(|| extract_xml_tag(block, "link"))
            .unwrap_or_default();
        let guid = extract_xml_tag(block, "guid").unwrap_or_else(|| link.clone());
        let pub_date = extract_xml_tag(block, "pubDate");

        if !title.is_empty() && !link.is_empty() {
            items.push(RssItem {
                title,
                link,
                guid,
                pub_date,
            });
        }
    }

    // Parse Atom <entry ...>...</entry> blocks when no RSS <item>s were found
    if items.is_empty() {
        for block in extract_xml_blocks(xml, "entry") {
            let title = extract_xml_tag(block, "title").unwrap_or_default();
            let link = extract_atom_link_href(block)
                .or_else(|| extract_xml_tag(block, "link"))
                .unwrap_or_default();
            let guid = extract_xml_tag(block, "id").unwrap_or_else(|| link.clone());
            let pub_date = extract_xml_tag(block, "updated")
                .or_else(|| extract_xml_tag(block, "published"));

            if !title.is_empty() && !link.is_empty() {
                items.push(RssItem {
                    title,
                    link,
                    guid,
                    pub_date,
                });
            }
        }
    }

    items
}

fn extract_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut blocks = Vec::new();
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut rest = xml;
    while let Some(start_idx) = rest.find(&open_prefix) {
        let after_prefix = &rest[start_idx + open_prefix.len()..];
        // Ensure next char is '>' or whitespace (not a different tag prefix)
        let Some(first_ch) = after_prefix.chars().next() else { break };
        if first_ch != '>' && !first_ch.is_whitespace() {
            rest = after_prefix;
            continue;
        }
        let Some(gt_idx) = after_prefix.find('>') else { break };
        let body = &after_prefix[gt_idx + 1..];
        let Some(end_idx) = body.find(&close_tag) else { break };
        blocks.push(&body[..end_idx]);
        rest = &body[end_idx + close_tag.len()..];
    }
    blocks
}

/// Fetches and parses an RSS feed from a remote URL (capped at 10 MiB with timeout).
pub async fn fetch_feed(client: &reqwest::Client, url: &str) -> Result<Vec<RssItem>> {
    const MAX_FEED_BYTES: usize = 10 * 1024 * 1024;
    let mut res = client
        .get(url)
        .header("User-Agent", "CXDownloader/1.0 RSS-Feed-Reader")
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await?;

    if !res.status().is_success() {
        return Err(anyhow!("Failed to fetch RSS feed: HTTP {}", res.status()));
    }

    let mut raw = Vec::new();
    while let Some(chunk) = res.chunk().await? {
        if raw.len().saturating_add(chunk.len()) > MAX_FEED_BYTES {
            return Err(anyhow!("RSS feed exceeded 10 MiB size limit"));
        }
        raw.extend_from_slice(&chunk);
    }
    let xml = String::from_utf8_lossy(&raw);
    let items = parse_rss_items(&xml);
    Ok(items)
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open_prefix = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search = xml;
    let body_start = loop {
        let idx = search.find(&open_prefix)?;
        let after = &search[idx + open_prefix.len()..];
        let ch = after.chars().next()?;
        if ch == '>' || ch.is_whitespace() {
            let gt = after.find('>')?;
            // Skip self-closing tags like <link href="..."/>
            if after[..gt].trim_end().ends_with('/') {
                search = &after[gt + 1..];
                continue;
            }
            break &after[gt + 1..];
        }
        search = after;
    };
    let end = body_start.find(&close)?;
    let content = body_start[..end].trim();

    // CDATA payloads are literal text and must NOT be XML-entity-unescaped.
    if content.starts_with("<![CDATA[") && content.ends_with("]]>") {
        return Some(content[9..content.len() - 3].trim().to_string());
    }

    Some(unescape_xml_entities(content))
}

fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{attr_name}={quote}");
        let mut from = 0;
        while let Some(rel) = tag[from..].find(&pat) {
            let pos = from + rel;
            from = pos + pat.len();
            // Enforce attribute-name boundary (`data-url=` must not match `url=`).
            let prev = tag[..pos].chars().next_back();
            if prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':') {
                continue;
            }
            if let Some(end) = tag[from..].find(quote) {
                return Some(unescape_xml_entities(&tag[from..from + end]));
            }
        }
    }
    None
}

fn extract_enclosure_url(xml: &str) -> Option<String> {
    let mut rest = xml;
    let mut fallback: Option<String> = None;
    while let Some(enc) = rest.find("<enclosure") {
        let after = &rest[enc..];
        let Some(close) = after.find('>') else { break };
        let tag = &after[..close];
        if let Some(url) = extract_attr(tag, "url") {
            let mime = extract_attr(tag, "type").unwrap_or_default().to_ascii_lowercase();
            let low = url.to_ascii_lowercase();
            // Prefer torrent/magnet/downloadable enclosures over image thumbnails.
            if mime.contains("bittorrent") || low.starts_with("magnet:") || low.ends_with(".torrent") {
                return Some(url);
            }
            if !mime.starts_with("image/") && fallback.is_none() {
                fallback = Some(url);
            }
        }
        rest = &after[close + 1..];
    }
    fallback
}

fn extract_atom_link_href(xml: &str) -> Option<String> {
    let mut rest = xml;
    let mut fallback = None;
    while let Some(pos) = rest.find("<link") {
        let after = &rest[pos..];
        let Some(close) = after.find('>') else { break };
        let tag = &after[..close];
        if let Some(href) = extract_attr(tag, "href") {
            let rel = extract_attr(tag, "rel").unwrap_or_default();
            if rel == "enclosure" || href.starts_with("magnet:") || href.ends_with(".torrent") {
                return Some(href);
            }
            if fallback.is_none() {
                fallback = Some(href);
            }
        }
        rest = &after[close + 1..];
    }
    fallback
}

fn unescape_xml_entities(s: &str) -> String {
    // Decode named & numeric entities without double-unescaping `&amp;lt;` -> `<`.
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        if let Some(semi) = rest.find(';').filter(|&i| i <= 10) {
            let ent = &rest[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &rest[semi + 1..];
                continue;
            }
        }
        out.push('&');
    }
    out.push_str(rest);
    out
}

fn fnv1a_hash(text: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rss_items() {
        let sample = r#"<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0">
  <channel>
    <title>Torrent Feed</title>
    <item>
      <title>Linux Ubuntu 24.04 Desktop 64bit</title>
      <link>magnet:?xt=urn:btih:ubuntu2404desktop</link>
      <guid>ubuntu-24-04</guid>
      <pubDate>Mon, 10 Nov 2026 12:00:00 GMT</pubDate>
    </item>
    <item>
      <title><![CDATA[Arch Linux 2026.11]]></title>
      <enclosure url="https://mirror.archlinux.org/iso/arch.torrent" length="12345" type="application/x-bittorrent" />
      <guid>arch-2026-11</guid>
    </item>
  </channel>
</rss>"#;

        let items = parse_rss_items(sample);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Linux Ubuntu 24.04 Desktop 64bit");
        assert_eq!(items[0].link, "magnet:?xt=urn:btih:ubuntu2404desktop");
        assert_eq!(items[1].title, "Arch Linux 2026.11");
        assert_eq!(items[1].link, "https://mirror.archlinux.org/iso/arch.torrent");
    }

    #[test]
    fn test_parse_atom_and_attributes() {
        let atom = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <title type="text">Debian 13 &amp; Live ISO</title>
    <link rel="enclosure" href='https://cdimage.debian.org/debian.torrent'/>
    <id>urn:uuid:deb13</id>
    <updated>2026-12-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let items = parse_rss_items(atom);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Debian 13 & Live ISO");
        assert_eq!(items[0].link, "https://cdimage.debian.org/debian.torrent");
        assert_eq!(items[0].guid, "urn:uuid:deb13");
    }

    #[test]
    fn test_rss_feed_filtering() {
        let mut feed = RssFeed::new("Ubuntu", "https://example.com/rss");
        feed.include_keywords.push("ubuntu".to_string());
        feed.exclude_keywords.push("server".to_string());

        let good = RssItem {
            title: "Ubuntu 24.04 Desktop".to_string(),
            link: "magnet:...".to_string(),
            guid: "1".to_string(),
            pub_date: None,
        };
        assert!(feed.matches_item(&good));

        let excluded = RssItem {
            title: "Ubuntu 24.04 Server".to_string(),
            link: "magnet:...".to_string(),
            guid: "2".to_string(),
            pub_date: None,
        };
        assert!(!feed.matches_item(&excluded));

        let non_matching = RssItem {
            title: "Debian 12 Bookworm".to_string(),
            link: "magnet:...".to_string(),
            guid: "3".to_string(),
            pub_date: None,
        };
        assert!(!feed.matches_item(&non_matching));
    }
}
