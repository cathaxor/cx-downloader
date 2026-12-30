//! YouTube & Instagram video downloader extractor and metadata provider for CX Downloader.
//! Uses managed yt-dlp and FFmpeg to inspect video metadata, extract available
//! resolutions (1080p, 720p, 480p, 360p, audio-only MP3), thumbnails, and durations.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Represents an available video format option (resolution or audio-only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoFormatOption {
    pub label: String,
    pub quality_tag: String,
    pub height: Option<u32>,
    pub ext: String,
    pub is_audio_only: bool,
    pub approx_bytes: Option<u64>,
}

/// One entry inside a detected playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistEntry {
    pub url: String,
    pub title: String,
    pub duration_secs: u64,
}

/// Optional flags for video analysis (browser cookies + playlist extraction).
#[derive(Debug, Clone, Default)]
pub struct VideoAnalyzeOpts {
    /// Browser name for `--cookies-from-browser` (e.g. "chrome", "edge", "firefox", "brave").
    pub cookies_browser: String,
    /// When true and the URL is a playlist, inspect all playlist entries.
    pub allow_playlist: bool,
}

/// Extracted video metadata from YouTube, Instagram, or other supported platforms.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMetadata {
    pub url: String,
    pub title: String,
    pub uploader: String,
    pub duration_secs: u64,
    pub thumbnail_url: String,
    pub formats: Vec<VideoFormatOption>,
    #[serde(default)]
    pub playlist_entries: Vec<PlaylistEntry>,
}

/// Returns true if the URL points to an Instagram profile, reels tab, or audio
/// collection (multiple reels) rather than a single reel/post.
pub fn is_instagram_collection_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url.trim()) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if !host_is(&host, "instagram.com") {
        return false;
    }
    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if segs.is_empty() {
        return false;
    }
    let first = segs[0].to_ascii_lowercase();
    // Single items: /reel/<id>, /p/<id>, /tv/<id>, /reels/<id> (single reel permalink)
    if matches!(first.as_str(), "reel" | "p" | "tv") {
        return false;
    }
    if first == "reels" {
        // /reels/audio/<id> is a multi-reel collection; /reels/<shortcode> is a single reel.
        return segs.get(1).is_some_and(|s| s.eq_ignore_ascii_case("audio"));
    }
    // Profile or profile tabs: /<username>/, /<username>/reels/, /<username>/tagged/, /<username>/saved/
    if matches!(first.as_str(), "explore" | "accounts" | "direct" | "stories") {
        return first == "stories" && segs.len() >= 2;
    }
    segs.len() == 1
        || segs
            .get(1)
            .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "reels" | "tagged" | "saved" | "feed"))
}

/// Extract and deduplicate all `http://` / `https://` URLs from multi-line or
/// space/comma-separated user input (ideal for pasting multiple Instagram Reels).
pub fn extract_multi_urls(input: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for token in input.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let cleaned = token.trim().trim_matches(|c| matches!(c, '"' | '\'' | '<' | '>' | '(' | ')'));
        if !(cleaned.starts_with("http://") || cleaned.starts_with("https://")) {
            continue;
        }
        if let Ok(u) = url::Url::parse(cleaned) {
            let s = u.to_string();
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
    }
    out
}

/// Friendly fallback title for an Instagram Reel / Post URL in batch mode.
pub fn batch_entry_title(url: &str, idx: usize) -> String {
    if let Ok(u) = url::Url::parse(url) {
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let segs: Vec<&str> = u
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).collect())
            .unwrap_or_default();
        if host_is(&host, "instagram.com") {
            if let Some(code) = segs
                .windows(2)
                .find_map(|w| matches!(w[0], "reel" | "reels" | "p" | "tv").then_some(w[1]))
            {
                return format!("Instagram Reel ({code})");
            }
            if let Some(user) = segs.first() {
                return format!("Instagram @{user} #{:02}", idx + 1);
            }
        }
        if let Some(last) = segs.last() {
            if !last.is_empty() {
                return format!("{host} — {last}");
            }
        }
    }
    format!("Video #{:02}", idx + 1)
}

/// Build an instant selectable `VideoMetadata` batch when the user pastes
/// multiple Instagram Reel or video URLs at once (zero wait before queueing).
pub fn build_multi_reel_metadata(urls: &[String]) -> VideoMetadata {
    let all_ig = !urls.is_empty() && urls.iter().all(|u| is_instagram_url(u));
    let entries: Vec<PlaylistEntry> = urls
        .iter()
        .enumerate()
        .map(|(i, u)| PlaylistEntry {
            url: u.clone(),
            title: batch_entry_title(u, i),
            duration_secs: 0,
        })
        .collect();
    let title = if all_ig {
        format!("Instagram Reels Batch ({} reels)", entries.len())
    } else {
        format!("Multi-Video Batch ({} links)", entries.len())
    };
    let uploader = if all_ig {
        "Instagram Reels".to_string()
    } else {
        "Batch Queue".to_string()
    };
    let formats = vec![
        VideoFormatOption {
            label: "Best Available Quality (MP4)".to_string(),
            quality_tag: "best".to_string(),
            height: None,
            ext: "mp4".to_string(),
            is_audio_only: false,
            approx_bytes: None,
        },
        VideoFormatOption {
            label: "1080p · Full HD (MP4)".to_string(),
            quality_tag: "1080p".to_string(),
            height: Some(1080),
            ext: "mp4".to_string(),
            is_audio_only: false,
            approx_bytes: None,
        },
        VideoFormatOption {
            label: "720p · HD (MP4)".to_string(),
            quality_tag: "720p".to_string(),
            height: Some(720),
            ext: "mp4".to_string(),
            is_audio_only: false,
            approx_bytes: None,
        },
        VideoFormatOption {
            label: "Audio Only · MP3 (320k)".to_string(),
            quality_tag: "audio:mp3".to_string(),
            height: None,
            ext: "mp3".to_string(),
            is_audio_only: true,
            approx_bytes: None,
        },
    ];
    VideoMetadata {
        url: urls.first().cloned().unwrap_or_default(),
        title,
        uploader,
        duration_secs: 0,
        thumbnail_url: String::new(),
        formats,
        playlist_entries: entries,
    }
}

/// Returns true if the URL appears to reference a video/audio playlist or
/// Instagram Reels profile/collection.
pub fn is_playlist_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.contains("list=")
        || low.contains("/playlist")
        || low.contains("/sets/")
        || is_instagram_collection_url(url)
}

/// Formats seconds into human-readable duration like "3:25" or "1:15:30".
pub fn format_duration(secs: u64) -> String {
    if secs == 0 {
        return "Unknown".to_string();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Exact domain/subdomain match helper (prevents `"x.com"` from matching `"dropbox.com"`).
fn host_is(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Returns true if the URL points to a known video/audio platform or streaming media site.
/// Note: yt-dlp itself supports 1,800+ sites, and the Video Downloader modal accepts ANY
/// `http://` or `https://` URL without restriction.
pub fn is_video_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();
    if path.ends_with(".m3u8") || path.ends_with(".mpd") {
        return true;
    }
    if host_is(&host, "facebook.com") || host_is(&host, "fb.com") {
        return path.contains("/reel")
            || path.contains("/watch")
            || path.contains("/videos")
            || path.starts_with("/share/r/")
            || path.starts_with("/share/v/");
    }
    [
        "youtube.com",
        "youtu.be",
        "instagram.com",
        "cdninstagram.com",
        "tiktok.com",
        "twitter.com",
        "x.com",
        "vimeo.com",
        "fb.watch",
        "dailymotion.com",
        "dai.ly",
        "bilibili.com",
        "bilibili.tv",
        "reddit.com",
        "v.redd.it",
        "twitch.tv",
        "soundcloud.com",
        "bandcamp.com",
        "pinterest.com",
        "pin.it",
        "threads.net",
        "rumble.com",
        "odysee.com",
        "streamable.com",
        "kick.com",
        "vk.com",
        "vkvideo.ru",
        "ok.ru",
        "rutube.ru",
        "mixcloud.com",
        "weibo.com",
        "patreon.com",
        "loom.com",
        "wistia.com",
        "wistia.net",
        "bitchute.com",
        "ted.com",
        "nicovideo.jp",
        "douyin.com",
        "medal.tv",
        "snapchat.com",
        "crunchyroll.com",
    ]
    .iter()
    .any(|d| host_is(&host, d))
}

/// Checks if a URL specifically targets Instagram.
pub fn is_instagram_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.contains("instagram.com") || low.contains("cdninstagram.com")
}

/// Checks if a URL specifically targets YouTube (including Shorts).
pub fn is_youtube_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.contains("youtube.com") || low.contains("youtu.be")
}

/// Analyzes a video URL using yt-dlp with default options.
pub async fn analyze_video(url: &str, opts: &crate::engine::EngineOpts) -> Result<VideoMetadata> {
    analyze_video_with_opts(url, opts, &VideoAnalyzeOpts::default()).await
}

/// Analyzes a video or playlist URL using yt-dlp with optional browser cookies & playlist support.
pub async fn analyze_video_with_opts(
    url: &str,
    opts: &crate::engine::EngineOpts,
    vopts: &VideoAnalyzeOpts,
) -> Result<VideoMetadata> {
    analyze_video_with_progress(url, opts, vopts, |_| {}).await
}

/// Same as `analyze_video_with_opts`, reporting live setup/analysis status messages
/// (e.g., `"Installing yt-dlp… 45%"`, `"Installing JS Runtime…"`, `"Analyzing stream…"`).
pub async fn analyze_video_with_progress<F>(
    url: &str,
    opts: &crate::engine::EngineOpts,
    vopts: &VideoAnalyzeOpts,
    on_status: F,
) -> Result<VideoMetadata>
where
    F: Fn(String) + Send + Sync + 'static,
{
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(anyhow!("Video URL must start with http:// or https://"));
    }
    let on_status = std::sync::Arc::new(on_status);
    let client = opts.build_client()?;
    let cb1 = std::sync::Arc::clone(&on_status);
    let exe = crate::engine::ensure_ytdlp_with_progress(&client, move |msg| cb1(msg)).await?;

    // Ensure a JS runtime (Node 22+ or portable Deno) is ready for YouTube challenges.
    let js_rt = if let Some(rt) = crate::engine::js_runtime_path() {
        Some(rt)
    } else if is_youtube_url(url) {
        let cb2 = std::sync::Arc::clone(&on_status);
        crate::engine::ensure_js_runtime_with_progress(&client, move |msg| cb2(msg)).await
    } else {
        None
    };

    on_status("Analyzing stream with yt-dlp… please wait".to_string());

    let mut cmd = tokio::process::Command::new(exe);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let playlist_mode = (vopts.allow_playlist && is_playlist_url(url)) || is_instagram_collection_url(url);
    if playlist_mode {
        cmd.arg("--flat-playlist").arg("--dump-single-json");
    } else {
        cmd.arg("--dump-json").arg("--no-playlist");
    }
    cmd.arg("--no-warnings")
        .arg("--socket-timeout")
        .arg(opts.timeout_secs.max(30).to_string());

    if let Some(browser) = sanitize_cookie_browser(&vopts.cookies_browser) {
        cmd.arg("--cookies-from-browser").arg(browser);
    }

    if let Some((name, path)) = js_rt {
        cmd.arg("--js-runtimes").arg(format!("{name}:{}", path.display()));
    }
    if let Some(p) = opts.effective_proxy(url) {
        cmd.arg("--proxy").arg(p);
    }

    cmd.arg("--").arg(url).stdin(std::process::Stdio::null());

    let out = tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output())
        .await
        .map_err(|_| anyhow!("Video analysis timed out after 180 seconds"))??;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last_err = err
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with("WARNING:"))
            .last()
            .unwrap_or("Failed to extract video information");

        if last_err.contains("Sign in to confirm you're not a bot")
            || last_err.contains("Login required")
            || last_err.contains("private")
        {
            return Err(anyhow!(
                "This video is private or requires authentication (try selecting Browser Cookies): {last_err}"
            ));
        }
        return Err(anyhow!("{last_err}"));
    }

    let json: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| anyhow!("Failed to parse video metadata: {e}"))?;

    parse_ytdlp_json(url, &json)
}

/// Allowlist check for `--cookies-from-browser`.
pub fn sanitize_cookie_browser(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "chrome" => Some("chrome"),
        "edge" => Some("edge"),
        "firefox" => Some("firefox"),
        "brave" => Some("brave"),
        "opera" => Some("opera"),
        "vivaldi" => Some("vivaldi"),
        "safari" => Some("safari"),
        _ => None,
    }
}

/// Parses the yt-dlp JSON dump into clean `VideoMetadata`.
pub fn parse_ytdlp_json(url: &str, v: &serde_json::Value) -> Result<VideoMetadata> {
    let title = v
        .get("title")
        .and_then(|t| t.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled Video")
        .to_string();

    let uploader = v
        .get("uploader")
        .or_else(|| v.get("channel"))
        .or_else(|| v.get("uploader_id"))
        .and_then(|u| u.as_str())
        .unwrap_or("Unknown Uploader")
        .to_string();

    let duration_secs = v
        .get("duration")
        .and_then(|d| d.as_f64().map(|f| f as u64).or_else(|| d.as_u64()))
        .unwrap_or(0);

    let thumbnail_url = v
        .get("thumbnail")
        .and_then(|t| t.as_str())
        .filter(|t| t.starts_with("http"))
        .unwrap_or("")
        .to_string();

    // Collect available formats
    let mut heights: BTreeSet<u32> = BTreeSet::new();
    let mut height_sizes: std::collections::HashMap<u32, u64> = std::collections::HashMap::new();

    if let Some(formats) = v.get("formats").and_then(|f| f.as_array()) {
        for fmt in formats {
            let vcodec = fmt.get("vcodec").and_then(|c| c.as_str()).unwrap_or("");
            if vcodec == "none" {
                continue; // audio-only leg
            }
            if let Some(h) = fmt.get("height").and_then(|h| h.as_u64()).map(|h| h as u32) {
                if h >= 144 {
                    heights.insert(h);
                    let sz = fmt
                        .get("filesize")
                        .or_else(|| fmt.get("filesize_approx"))
                        .and_then(|s| s.as_u64().or_else(|| s.as_f64().filter(|f| f.is_finite() && *f > 0.0).map(|f| f as u64)))
                        .unwrap_or(0);
                    if sz > 0 {
                        let cur = height_sizes.entry(h).or_insert(0);
                        if sz > *cur {
                            *cur = sz;
                        }
                    }
                }
            }
        }
    }

    let mut format_options = Vec::new();

    // Standard resolutions descending (e.g. 4K, 1440p, 1080p, 720p, 480p, 360p, 240p)
    let sorted_heights: Vec<u32> = heights.into_iter().rev().collect();

    for h in sorted_heights {
        let label = match h {
            4320 => "4320p · 8K Ultra HD (MP4)".to_string(),
            2160 => "2160p · 4K Ultra HD (MP4)".to_string(),
            1440 => "1440p · 2K Quad HD (MP4)".to_string(),
            1080 => "1080p · Full HD (MP4)".to_string(),
            720 => "720p · HD (MP4)".to_string(),
            480 => "480p · Standard (MP4)".to_string(),
            360 => "360p · Normal (MP4)".to_string(),
            240 => "240p · Low (MP4)".to_string(),
            other => format!("{other}p (MP4)"),
        };
        let approx = height_sizes.get(&h).copied();
        format_options.push(VideoFormatOption {
            label,
            quality_tag: format!("{h}p"),
            height: Some(h),
            ext: "mp4".to_string(),
            is_audio_only: false,
            approx_bytes: approx,
        });
    }

    // Parse all playlist entries when `--flat-playlist --dump-single-json` returned a playlist
    // (no arbitrary 200-entry truncation cap).
    let mut playlist_entries = Vec::new();
    if let Some(entries) = v.get("entries").and_then(|e| e.as_array()) {
        for entry in entries.iter() {
            let entry_url = entry
                .get("webpage_url")
                .or_else(|| entry.get("url"))
                .or_else(|| entry.get("id"))
                .and_then(|x| x.as_str())
                .map(|raw| {
                    if raw.starts_with("http://") || raw.starts_with("https://") {
                        raw.to_string()
                    } else if is_youtube_url(url) {
                        format!("https://www.youtube.com/watch?v={raw}")
                    } else if is_instagram_url(url) {
                        let code = raw.trim_matches('/');
                        format!("https://www.instagram.com/reel/{code}/")
                    } else {
                        raw.to_string()
                    }
                })
                .unwrap_or_default();
            if entry_url.starts_with("http://") || entry_url.starts_with("https://") {
                let entry_title = entry
                    .get("title")
                    .and_then(|t| t.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Playlist Video")
                    .to_string();
                let entry_dur = entry
                    .get("duration")
                    .and_then(|d| d.as_f64().map(|f| f as u64).or_else(|| d.as_u64()))
                    .unwrap_or(0);
                playlist_entries.push(PlaylistEntry {
                    url: entry_url,
                    title: entry_title,
                    duration_secs: entry_dur,
                });
            }
        }
    }

    // If no specific height formats were parsed (e.g. single progressive link or flat playlist),
    // provide standard quality choices.
    if format_options.is_empty() {
        format_options.push(VideoFormatOption {
            label: "Best Available Quality (MP4)".to_string(),
            quality_tag: "best".to_string(),
            height: None,
            ext: "mp4".to_string(),
            is_audio_only: false,
            approx_bytes: v.get("filesize").and_then(|s| s.as_u64()),
        });
        if !playlist_entries.is_empty() {
            for (h, lbl) in [(1080, "1080p · Full HD (MP4)"), (720, "720p · HD (MP4)"), (480, "480p · Standard (MP4)")] {
                format_options.push(VideoFormatOption {
                    label: lbl.to_string(),
                    quality_tag: format!("{h}p"),
                    height: Some(h),
                    ext: "mp4".to_string(),
                    is_audio_only: false,
                    approx_bytes: None,
                });
            }
        }
    }

    // Always append Audio-only options (MP3, M4A, FLAC)
    format_options.push(VideoFormatOption {
        label: "Audio Only · MP3 (320k)".to_string(),
        quality_tag: "audio:mp3".to_string(),
        height: None,
        ext: "mp3".to_string(),
        is_audio_only: true,
        approx_bytes: None,
    });
    format_options.push(VideoFormatOption {
        label: "Audio Only · M4A (AAC)".to_string(),
        quality_tag: "audio:m4a".to_string(),
        height: None,
        ext: "m4a".to_string(),
        is_audio_only: true,
        approx_bytes: None,
    });
    format_options.push(VideoFormatOption {
        label: "Audio Only · FLAC (Lossless)".to_string(),
        quality_tag: "audio:flac".to_string(),
        height: None,
        ext: "flac".to_string(),
        is_audio_only: true,
        approx_bytes: None,
    });

    Ok(VideoMetadata {
        url: url.to_string(),
        title,
        uploader,
        duration_secs,
        thumbnail_url,
        formats: format_options,
        playlist_entries,
    })
}

/// Fetches and decodes thumbnail image bytes into RGBA8 format for egui rendering.
/// Bounded to 5 MiB download and 4096×4096 dimensions to block decompression bombs.
pub async fn fetch_thumbnail_rgba(url: &str) -> Result<(Vec<u8>, u32, u32)> {
    const MAX_THUMB_BYTES: usize = 5 * 1024 * 1024;
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(anyhow!("Invalid thumbnail URL"));
    }
    let mut b = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10));
    let proxy = crate::model::ui_pref_str("proxy_url", "");
    if let Some(norm) = crate::sysproxy::normalize_proxy_url(&proxy) {
        if let Ok(p) = reqwest::Proxy::all(&norm) {
            b = b.proxy(p);
        }
    } else {
        b = b.proxy(reqwest::Proxy::custom(|u| {
            crate::sysproxy::proxy_for(u.as_str()).and_then(|p| reqwest::Url::parse(&p).ok())
        }));
    }
    let client = b.build()?;
    let mut resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("HTTP error {}", resp.status()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if bytes.len().saturating_add(chunk.len()) > MAX_THUMB_BYTES {
            return Err(anyhow!("Thumbnail exceeds 5 MiB limit"));
        }
        bytes.extend_from_slice(&chunk);
    }

    let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| anyhow!("Failed to read thumbnail format: {e}"))?;
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| anyhow!("Failed to read thumbnail dimensions: {e}"))?;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err(anyhow!("Thumbnail dimensions out of bounds ({w}x{h})"));
    }
    let img = image::load_from_memory(&bytes)
        .map_err(|e| anyhow!("Failed to decode thumbnail image: {e}"))?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok((rgba.into_raw(), width, height))
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_video_url() {
        assert!(is_video_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_video_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_video_url("https://www.youtube.com/shorts/abcdef12345"));
        assert!(is_video_url("https://www.instagram.com/reel/C9xYz_AbC12/"));
        assert!(is_video_url("https://www.instagram.com/p/C9xYz-AbC12/"));
        assert!(is_video_url("https://tiktok.com/@user/video/123456789"));
        assert!(is_video_url("https://x.com/user/status/123456789"));
        assert!(is_video_url("https://www.twitch.tv/videos/123456789"));
        assert!(is_video_url("https://soundcloud.com/artist/track"));
        assert!(is_video_url("https://v.redd.it/abcdef123456"));
        assert!(is_video_url("https://rumble.com/v12345-video-title.html"));
        assert!(!is_video_url("https://example.com/file.zip"));
        assert!(!is_video_url("magnet:?xt=urn:btih:c12fe1c06bba254a9dc9f519b335380dc1f74c26"));
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(0), "Unknown");
        assert_eq!(format_duration(45), "0:45");
        assert_eq!(format_duration(213), "3:33");
        assert_eq!(format_duration(3665), "1:01:05");
    }

    #[test]
    fn test_parse_ytdlp_json() {
        let raw = serde_json::json!({
            "title": "Never Gonna Give You Up",
            "uploader": "Rick Astley",
            "duration": 213,
            "thumbnail": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            "formats": [
                { "format_id": "18", "height": 360, "vcodec": "avc1", "acodec": "mp4a", "filesize": 15000000 },
                { "format_id": "22", "height": 720, "vcodec": "avc1", "acodec": "mp4a", "filesize": 45000000 },
                { "format_id": "137", "height": 1080, "vcodec": "avc1", "acodec": "none", "filesize": 95000000 },
                { "format_id": "140", "height": null, "vcodec": "none", "acodec": "mp4a", "filesize": 4000000 }
            ]
        });

        let meta = parse_ytdlp_json("https://www.youtube.com/watch?v=dQw4w9WgXcQ", &raw).unwrap();
        assert_eq!(meta.title, "Never Gonna Give You Up");
        assert_eq!(meta.uploader, "Rick Astley");
        assert_eq!(meta.duration_secs, 213);
        assert_eq!(meta.thumbnail_url, "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg");

        // Should have 1080p, 720p, 360p, and Audio Only (MP3, M4A, FLAC)
        assert_eq!(meta.formats.len(), 6);
        assert_eq!(meta.formats[0].quality_tag, "1080p");
        assert_eq!(meta.formats[1].quality_tag, "720p");
        assert_eq!(meta.formats[2].quality_tag, "360p");
        assert_eq!(meta.formats[3].quality_tag, "audio:mp3");
        assert!(meta.formats[3].is_audio_only);
        assert_eq!(meta.formats[4].quality_tag, "audio:m4a");
        assert_eq!(meta.formats[5].quality_tag, "audio:flac");
    }

    #[test]
    fn test_parse_ytdlp_json_instagram_single_format() {
        let raw = serde_json::json!({
            "title": "Instagram Reel Post",
            "channel": "instagram_creator",
            "duration": 30,
            "thumbnail": "https://instagram.com/thumb.jpg",
            "formats": []
        });

        let meta = parse_ytdlp_json("https://www.instagram.com/reel/abc123/", &raw).unwrap();
        assert_eq!(meta.title, "Instagram Reel Post");
        assert_eq!(meta.uploader, "instagram_creator");
        assert_eq!(meta.formats.len(), 4); // Best Quality + MP3/M4A/FLAC
        assert_eq!(meta.formats[0].quality_tag, "best");
        assert_eq!(meta.formats[1].quality_tag, "audio:mp3");
    }

    #[test]
    fn test_parse_playlist_and_cookie_browser() {
        assert!(is_playlist_url("https://www.youtube.com/playlist?list=PL12345"));
        assert!(is_playlist_url("https://www.youtube.com/watch?v=abc&list=PL12345"));
        assert!(!is_playlist_url("https://www.youtube.com/watch?v=abc"));
        assert_eq!(sanitize_cookie_browser("Chrome"), Some("chrome"));
        assert_eq!(sanitize_cookie_browser("firefox"), Some("firefox"));
        assert_eq!(sanitize_cookie_browser("chrome;rm -rf /"), None);

        let raw = serde_json::json!({
            "title": "Rust Course",
            "uploader": "Channel",
            "entries": [
                { "url": "vid1", "title": "Lesson 1", "duration": 600 },
                { "webpage_url": "https://www.youtube.com/watch?v=vid2", "title": "Lesson 2", "duration": 720 }
            ]
        });
        let meta = parse_ytdlp_json("https://www.youtube.com/playlist?list=PL123", &raw).unwrap();
        assert_eq!(meta.playlist_entries.len(), 2);
        assert_eq!(meta.playlist_entries[0].url, "https://www.youtube.com/watch?v=vid1");
        assert_eq!(meta.playlist_entries[1].title, "Lesson 2");
    }

    #[test]
    fn test_instagram_multi_reels_detection_and_batch() {
        assert!(is_instagram_collection_url("https://www.instagram.com/natgeo/reels/"));
        assert!(is_instagram_collection_url("https://instagram.com/natgeo/"));
        assert!(is_instagram_collection_url("https://www.instagram.com/reels/audio/123456789/"));
        assert!(!is_instagram_collection_url("https://www.instagram.com/reel/C8xYz123AbC/"));
        assert!(!is_instagram_collection_url("https://www.instagram.com/p/C8xYz123AbC/"));
        assert!(is_playlist_url("https://www.instagram.com/natgeo/reels/"));

        let pasted = "https://www.instagram.com/reel/AAA111/\nhttps://www.instagram.com/reel/BBB222/, https://www.instagram.com/reel/AAA111/";
        let urls = extract_multi_urls(pasted);
        assert_eq!(urls.len(), 2);
        let batch = build_multi_reel_metadata(&urls);
        assert_eq!(batch.playlist_entries.len(), 2);
        assert!(batch.title.contains("Instagram Reels Batch"));
        assert_eq!(batch.playlist_entries[0].title, "Instagram Reel (AAA111)");
        assert_eq!(batch.formats.last().unwrap().quality_tag, "audio:mp3");

        let ig_flat = serde_json::json!({
            "title": "natgeo Reels",
            "uploader": "natgeo",
            "entries": [
                { "id": "C9abc123", "title": "Ocean Wave" },
                { "webpage_url": "https://www.instagram.com/reel/C9def456/", "title": "Mountain" }
            ]
        });
        let parsed = parse_ytdlp_json("https://www.instagram.com/natgeo/reels/", &ig_flat).unwrap();
        assert_eq!(parsed.playlist_entries.len(), 2);
        assert_eq!(parsed.playlist_entries[0].url, "https://www.instagram.com/reel/C9abc123/");
    }
}
