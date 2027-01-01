//! BitTorrent engine and plugin abstraction for CX Downloader.
//! Clean-room, native Rust implementation supporting magnet links and `.torrent` files,
//! bencode parsing, SHA-1 piece verification, HTTP/UDP tracker announce,
//! multi-peer chunk downloads, pause/resume, integrity verification, and seeding.

use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};

/// Standard BitTorrent block request size (16 KiB).
pub const BLOCK_SIZE: u32 = 16 * 1024;
/// BitTorrent protocol header for peer handshakes.
const BT_PROTOCOL: &[u8; 19] = b"BitTorrent protocol";

// ============================================================================
// 1. SHA-1 Cryptographic Hash (FIPS PUB 180-1 / RFC 3174)
// ============================================================================

/// Computes the 20-byte SHA-1 digest of `data`.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let len = data.len();
    let mut msg = Vec::with_capacity(len + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    let bit_len = (len as u64) * 8;
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, w_val) in w.iter_mut().take(16).enumerate() {
            let offset = i * 4;
            *w_val = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;

        for (i, &w_item) in w.iter().enumerate().take(80) {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };

            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w_item);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

// ============================================================================
// 2. Bencode Data Model and Parser / Serializer
// ============================================================================

/// Represents a Bencode value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BVal {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BVal>),
    Dict(BTreeMap<Vec<u8>, BVal>),
}

impl BVal {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            BVal::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            BVal::Bytes(b) => Some(b.as_slice()),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        self.as_bytes().and_then(|b| std::str::from_utf8(b).ok())
    }

    pub fn as_list(&self) -> Option<&[BVal]> {
        match self {
            BVal::List(l) => Some(l.as_slice()),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&BTreeMap<Vec<u8>, BVal>> {
        match self {
            BVal::Dict(d) => Some(d),
            _ => None,
        }
    }

    pub fn dict_get(&self, key: &str) -> Option<&BVal> {
        self.as_dict().and_then(|d| d.get(key.as_bytes()))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        self.encode_into(&mut buf);
        buf
    }

    fn encode_into(&self, buf: &mut Vec<u8>) {
        match self {
            BVal::Int(i) => {
                buf.push(b'i');
                buf.extend_from_slice(i.to_string().as_bytes());
                buf.push(b'e');
            }
            BVal::Bytes(b) => {
                buf.extend_from_slice(b.len().to_string().as_bytes());
                buf.push(b':');
                buf.extend_from_slice(b);
            }
            BVal::List(items) => {
                buf.push(b'l');
                for it in items {
                    it.encode_into(buf);
                }
                buf.push(b'e');
            }
            BVal::Dict(map) => {
                buf.push(b'd');
                for (k, v) in map {
                    buf.extend_from_slice(k.len().to_string().as_bytes());
                    buf.push(b':');
                    buf.extend_from_slice(k);
                    v.encode_into(buf);
                }
                buf.push(b'e');
            }
        }
    }
}

/// Parses bencode bytes into a `BVal` and returns the bytes consumed.
pub fn parse_bencode(bytes: &[u8]) -> Result<(BVal, usize)> {
    parse_bencode_depth(bytes, 0)
}

const MAX_BENCODE_DEPTH: usize = 64;

fn parse_bencode_depth(bytes: &[u8], depth: usize) -> Result<(BVal, usize)> {
    if depth > MAX_BENCODE_DEPTH {
        return Err(anyhow!("bencode nesting depth exceeds limit"));
    }
    if bytes.is_empty() {
        return Err(anyhow!("unexpected end of bencode data"));
    }
    match bytes[0] {
        b'i' => {
            let end = bytes[1..]
                .iter()
                .position(|&b| b == b'e')
                .ok_or_else(|| anyhow!("unterminated bencode integer"))?;
            let s = std::str::from_utf8(&bytes[1..=end])
                .map_err(|_| anyhow!("invalid utf8 in bencode integer"))?;
            let n: i64 = s
                .parse()
                .map_err(|_| anyhow!("malformed bencode integer: {s}"))?;
            Ok((BVal::Int(n), end + 2))
        }
        b'l' => {
            let mut list = Vec::new();
            let mut cursor = 1;
            while cursor < bytes.len() && bytes[cursor] != b'e' {
                let (val, consumed) = parse_bencode_depth(&bytes[cursor..], depth + 1)?;
                list.push(val);
                cursor += consumed;
            }
            if cursor >= bytes.len() || bytes[cursor] != b'e' {
                return Err(anyhow!("unterminated bencode list"));
            }
            Ok((BVal::List(list), cursor + 1))
        }
        b'd' => {
            let mut dict = BTreeMap::new();
            let mut cursor = 1;
            while cursor < bytes.len() && bytes[cursor] != b'e' {
                let (key_val, k_consumed) = parse_bencode_depth(&bytes[cursor..], depth + 1)?;
                let key = match key_val {
                    BVal::Bytes(k) => k,
                    _ => return Err(anyhow!("bencode dict key must be string")),
                };
                cursor += k_consumed;
                let (val, v_consumed) = parse_bencode_depth(&bytes[cursor..], depth + 1)?;
                dict.insert(key, val);
                cursor += v_consumed;
            }
            if cursor >= bytes.len() || bytes[cursor] != b'e' {
                return Err(anyhow!("unterminated bencode dictionary"));
            }
            Ok((BVal::Dict(dict), cursor + 1))
        }
        b'0'..=b'9' => {
            let colon = bytes
                .iter()
                .position(|&b| b == b':')
                .ok_or_else(|| anyhow!("missing colon in bencode string"))?;
            let s = std::str::from_utf8(&bytes[..colon])
                .map_err(|_| anyhow!("invalid length prefix in bencode string"))?;
            let len: usize = s
                .parse()
                .map_err(|_| anyhow!("invalid string length: {s}"))?;
            let start = colon + 1;
            let end = start
                .checked_add(len)
                .ok_or_else(|| anyhow!("bencode string length overflow"))?;
            if end > bytes.len() {
                return Err(anyhow!("bencode string out of bounds"));
            }
            Ok((BVal::Bytes(bytes[start..end].to_vec()), end))
        }
        other => Err(anyhow!("unexpected bencode token byte: {other:#x}")),
    }
}

/// Locates the raw slice of bytes corresponding to the top-level `info` dictionary
/// in a `.torrent` file by walking the root bencode dictionary keys accurately.
pub fn find_raw_info_dict(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.first().copied() != Some(b'd') {
        return None;
    }
    let mut cursor = 1usize;
    while cursor < bytes.len() && bytes[cursor] != b'e' {
        let (key_val, k_consumed) = parse_bencode_depth(&bytes[cursor..], 1).ok()?;
        cursor += k_consumed;
        if cursor >= bytes.len() {
            return None;
        }
        let val_start = cursor;
        let (_, v_consumed) = parse_bencode_depth(&bytes[cursor..], 1).ok()?;
        cursor += v_consumed;
        if let BVal::Bytes(k) = key_val {
            if k == b"info" && bytes[val_start] == b'd' {
                return Some(&bytes[val_start..val_start + v_consumed]);
            }
        }
    }
    None
}

// ============================================================================
// 3. Metainfo & Parsers (Torrent File & Magnet Link)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TorrentFileInfo {
    pub path: PathBuf,
    pub length: u64,
    pub offset: u64,
}

#[derive(Clone, Debug)]
pub struct TorrentMetainfo {
    pub info_hash: [u8; 20],
    pub info_hash_hex: String,
    pub name: String,
    pub piece_length: u32,
    pub piece_hashes: Vec<[u8; 20]>,
    pub total_length: u64,
    pub files: Vec<TorrentFileInfo>,
    pub trackers: Vec<String>,
    pub is_magnet: bool,
}

/// Parses a magnet link (e.g. `magnet:?xt=urn:btih:...&dn=...&tr=...`).
pub fn parse_magnet(uri: &str) -> Result<TorrentMetainfo> {
    let raw = uri.trim();
    if raw.len() < 8 || !raw[..8].eq_ignore_ascii_case("magnet:?") {
        return Err(anyhow!("not a magnet uri"));
    }
    let query = &raw[8..];
    let mut xt = None;
    let mut dn = None;
    let mut trackers = Vec::new();

    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let val = parts.next().unwrap_or("").trim();

        match key.as_str() {
            "xt" => {
                let decoded = percent_decode_url_component(val, false);
                if decoded.len() > 9 && decoded[..9].eq_ignore_ascii_case("urn:btih:") {
                    xt = Some(decoded[9..].to_string());
                }
            }
            "dn" => {
                dn = Some(percent_decode_url_component(val, true));
            }
            "tr" => {
                let decoded = percent_decode_url_component(val, false);
                if !decoded.is_empty() && !trackers.contains(&decoded) {
                    trackers.push(decoded);
                }
            }
            _ => {}
        }
    }

    let xt_hash = xt.ok_or_else(|| anyhow!("magnet link missing xt=urn:btih:"))?;
    let info_hash = parse_btih_hash(&xt_hash)?;
    let hex = hex_encode(&info_hash);
    let name = dn.unwrap_or_else(|| format!("torrent_{hex}"));

    // Add well-known default public BitTorrent trackers if none are provided
    if trackers.is_empty() {
        trackers.push("udp://tracker.opentrackr.org:1337/announce".into());
        trackers.push("udp://open.stealth.si:80/announce".into());
        trackers.push("http://tracker.openbittorrent.com:80/announce".into());
    }

    Ok(TorrentMetainfo {
        info_hash,
        info_hash_hex: hex,
        name,
        piece_length: 256 * 1024, // default 256KB placeholder until metadata fetched
        piece_hashes: Vec::new(),
        total_length: 0,
        files: Vec::new(),
        trackers,
        is_magnet: true,
    })
}

/// Parses a `.torrent` file buffer.
pub fn parse_torrent_bytes(bytes: &[u8]) -> Result<TorrentMetainfo> {
    let (root, _) = parse_bencode(bytes).map_err(|e| anyhow!("invalid .torrent file: {e}"))?;
    let raw_info = find_raw_info_dict(bytes)
        .ok_or_else(|| anyhow!("could not extract raw info dict from torrent"))?;
    let info_hash = sha1(raw_info);
    let hex = hex_encode(&info_hash);

    let info = root
        .dict_get("info")
        .ok_or_else(|| anyhow!("missing 'info' dictionary in torrent"))?;

    let raw_name = info
        .dict_get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("unnamed_torrent");
    let name = sanitize_torrent_segment(raw_name);
    let name = if name.is_empty() { "unnamed_torrent".to_string() } else { name };

    let plen_raw = info
        .dict_get("piece length")
        .and_then(|v| v.as_int())
        .ok_or_else(|| anyhow!("missing or invalid 'piece length'"))?;
    if plen_raw <= 0 || plen_raw > 64 * 1024 * 1024 {
        return Err(anyhow!("invalid torrent piece length: {plen_raw}"));
    }
    let piece_length = plen_raw as u32;

    let pieces_raw = info
        .dict_get("pieces")
        .and_then(|v| v.as_bytes())
        .ok_or_else(|| anyhow!("missing or invalid 'pieces' string"))?;

    if pieces_raw.len() % 20 != 0 {
        return Err(anyhow!("pieces field length must be a multiple of 20"));
    }

    let mut piece_hashes = Vec::with_capacity(pieces_raw.len() / 20);
    for chunk in pieces_raw.chunks_exact(20) {
        let mut h = [0u8; 20];
        h.copy_from_slice(chunk);
        piece_hashes.push(h);
    }

    // Single-file or multi-file parsing
    let mut files = Vec::new();
    let total_length: u64;

    if let Some(len) = info.dict_get("length").and_then(|v| v.as_int()) {
        if len < 0 {
            return Err(anyhow!("negative torrent file length"));
        }
        total_length = len as u64;
        files.push(TorrentFileInfo {
            path: PathBuf::from(&name),
            length: total_length,
            offset: 0,
        });
    } else if let Some(files_list) = info.dict_get("files").and_then(|v| v.as_list()) {
        let mut cur_offset = 0u64;
        for f in files_list {
            let flen_raw = f
                .dict_get("length")
                .and_then(|v| v.as_int())
                .ok_or_else(|| anyhow!("file missing length"))?;
            if flen_raw < 0 {
                return Err(anyhow!("negative file length in torrent"));
            }
            let flen = flen_raw as u64;
            let path_parts = f
                .dict_get("path")
                .and_then(|v| v.as_list())
                .ok_or_else(|| anyhow!("file missing path list"))?;
            let mut file_path = PathBuf::from(&name);
            for p in path_parts {
                if let Some(seg) = p.as_str() {
                    let clean = sanitize_torrent_segment(seg);
                    if !clean.is_empty() {
                        file_path.push(clean);
                    }
                }
            }
            files.push(TorrentFileInfo {
                path: file_path,
                length: flen,
                offset: cur_offset,
            });
            cur_offset = cur_offset
                .checked_add(flen)
                .ok_or_else(|| anyhow!("torrent total length overflow"))?;
        }
        total_length = cur_offset;
    } else {
        return Err(anyhow!("torrent info missing both length and files"));
    }

    let expected_pieces = if total_length == 0 {
        0
    } else {
        total_length.div_ceil(piece_length as u64)
    };
    if piece_hashes.len() as u64 != expected_pieces {
        return Err(anyhow!(
            "torrent piece count mismatch (got {}, expected {expected_pieces})",
            piece_hashes.len()
        ));
    }

    // Extract announce and announce-list
    let mut trackers = Vec::new();
    if let Some(ann) = root.dict_get("announce").and_then(|v| v.as_str()) {
        trackers.push(ann.to_string());
    }
    if let Some(ann_list) = root.dict_get("announce-list").and_then(|v| v.as_list()) {
        for tier in ann_list {
            if let Some(tier_items) = tier.as_list() {
                for item in tier_items {
                    if let Some(tr) = item.as_str() {
                        if !trackers.contains(&tr.to_string()) {
                            trackers.push(tr.to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(TorrentMetainfo {
        info_hash,
        info_hash_hex: hex,
        name,
        piece_length,
        piece_hashes,
        total_length,
        files,
        trackers,
        is_magnet: false,
    })
}

/// Parses a `.torrent` `info` dictionary directly (used by BEP 9 magnet metadata exchange).
pub fn parse_info_dict_bytes(raw_info: &[u8], expected_hash: &[u8; 20], trackers: Vec<String>) -> Result<TorrentMetainfo> {
    if sha1(raw_info) != *expected_hash {
        return Err(anyhow!("BEP 9 metadata SHA-1 mismatch"));
    }
    let (info, _) = parse_bencode(raw_info).map_err(|e| anyhow!("invalid info dict: {e}"))?;
    let raw_name = info
        .dict_get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("unnamed_torrent");
    let name = sanitize_torrent_segment(raw_name);
    let name = if name.is_empty() { "unnamed_torrent".to_string() } else { name };
    let plen_raw = info
        .dict_get("piece length")
        .and_then(|v| v.as_int())
        .ok_or_else(|| anyhow!("missing 'piece length' in info dict"))?;
    if plen_raw <= 0 || plen_raw > 64 * 1024 * 1024 {
        return Err(anyhow!("invalid piece length in info dict: {plen_raw}"));
    }
    let piece_length = plen_raw as u32;
    let pieces_raw = info
        .dict_get("pieces")
        .and_then(|v| v.as_bytes())
        .ok_or_else(|| anyhow!("missing 'pieces' in info dict"))?;
    if pieces_raw.len() % 20 != 0 {
        return Err(anyhow!("pieces length must be a multiple of 20"));
    }
    let mut piece_hashes = Vec::with_capacity(pieces_raw.len() / 20);
    for chunk in pieces_raw.chunks_exact(20) {
        let mut h = [0u8; 20];
        h.copy_from_slice(chunk);
        piece_hashes.push(h);
    }

    let mut files = Vec::new();
    let total_length: u64;
    if let Some(len) = info.dict_get("length").and_then(|v| v.as_int()) {
        if len < 0 {
            return Err(anyhow!("negative length in info dict"));
        }
        total_length = len as u64;
        files.push(TorrentFileInfo {
            path: PathBuf::from(&name),
            length: total_length,
            offset: 0,
        });
    } else if let Some(files_list) = info.dict_get("files").and_then(|v| v.as_list()) {
        let mut cur_offset = 0u64;
        for f in files_list {
            let flen_raw = f
                .dict_get("length")
                .and_then(|v| v.as_int())
                .ok_or_else(|| anyhow!("file missing length"))?;
            if flen_raw < 0 {
                return Err(anyhow!("negative file length in info dict"));
            }
            let flen = flen_raw as u64;
            let path_parts = f
                .dict_get("path")
                .and_then(|v| v.as_list())
                .ok_or_else(|| anyhow!("file missing path list"))?;
            let mut file_path = PathBuf::from(&name);
            for p in path_parts {
                if let Some(seg) = p.as_str() {
                    let clean = sanitize_torrent_segment(seg);
                    if !clean.is_empty() {
                        file_path.push(clean);
                    }
                }
            }
            files.push(TorrentFileInfo {
                path: file_path,
                length: flen,
                offset: cur_offset,
            });
            cur_offset = cur_offset
                .checked_add(flen)
                .ok_or_else(|| anyhow!("info dict total length overflow"))?;
        }
        total_length = cur_offset;
    } else {
        return Err(anyhow!("info dict missing both length and files"));
    }

    let expected_pieces = if total_length == 0 {
        0
    } else {
        total_length.div_ceil(piece_length as u64)
    };
    if piece_hashes.len() as u64 != expected_pieces {
        return Err(anyhow!(
            "info dict piece count mismatch (got {}, expected {expected_pieces})",
            piece_hashes.len()
        ));
    }

    Ok(TorrentMetainfo {
        info_hash: *expected_hash,
        info_hash_hex: hex_encode(expected_hash),
        name,
        piece_length,
        piece_hashes,
        total_length,
        files,
        trackers,
        is_magnet: false,
    })
}

fn sanitize_torrent_segment(seg: &str) -> String {
    let cleaned: String = seg
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let t = cleaned.trim().trim_matches('.');
    if t.is_empty() || t == "." || t == ".." {
        "file".to_string()
    } else {
        t.to_string()
    }
}

/// Loads and parses a `.torrent` file from disk.
pub fn parse_torrent_file(path: &Path) -> Result<TorrentMetainfo> {
    let bytes = std::fs::read(path).map_err(|e| anyhow!("failed to read torrent file: {e}"))?;
    parse_torrent_bytes(&bytes)
}

fn parse_btih_hash(raw: &str) -> Result<[u8; 20]> {
    let clean = raw.trim();
    if clean.len() == 40 {
        // Hexadecimal representation
        hex_decode(clean)
    } else if clean.len() == 32 {
        // Base32 representation
        base32_decode(clean)
    } else {
        Err(anyhow!(
            "invalid BTIH length: expected 40 hex chars or 32 base32 chars"
        ))
    }
}

pub fn hex_encode(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

pub fn hex_decode(s: &str) -> Result<[u8; 20]> {
    if s.len() != 40 {
        return Err(anyhow!("hex hash must be 40 chars"));
    }
    let mut out = [0u8; 20];
    for (i, byte) in out.iter_mut().enumerate() {
        let hi = s.as_bytes()[i * 2];
        let lo = s.as_bytes()[i * 2 + 1];
        let h = hex_val(hi).ok_or_else(|| anyhow!("invalid hex digit"))?;
        let l = hex_val(lo).ok_or_else(|| anyhow!("invalid hex digit"))?;
        *byte = (h << 4) | l;
    }
    Ok(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn base32_decode(s: &str) -> Result<[u8; 20]> {
    let mut bits = 0u64;
    let mut bit_count = 0;
    let mut out = Vec::with_capacity(20);

    for b in s.bytes() {
        let val = match b.to_ascii_uppercase() {
            b'A'..=b'Z' => b.to_ascii_uppercase() - b'A',
            b'2'..=b'7' => b - b'2' + 26,
            _ => return Err(anyhow!("invalid base32 character")),
        } as u64;

        bits = (bits << 5) | val;
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            out.push((bits >> bit_count) as u8);
            bits &= (1 << bit_count) - 1;
        }
    }

    if out.len() != 20 {
        return Err(anyhow!("base32 decode did not produce 20 bytes"));
    }
    let mut arr = [0u8; 20];
    arr.copy_from_slice(&out);
    Ok(arr)
}

fn percent_decode_url_component(s: &str, plus_as_space: bool) -> String {
    let mut res = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                res.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        if plus_as_space && bytes[i] == b'+' {
            res.push(b' ');
        } else {
            res.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&res).into_owned()
}

fn is_valid_peer(addr: SocketAddr) -> bool {
    if addr.port() == 0 {
        return false;
    }
    #[cfg(test)]
    {
        return !addr.ip().is_unspecified();
    }
    #[cfg(not(test))]
    {
        match addr.ip() {
            IpAddr::V4(ip) => {
                !ip.is_loopback()
                    && !ip.is_unspecified()
                    && !ip.is_multicast()
                    && !ip.is_broadcast()
                    && !ip.is_link_local()
            }
            IpAddr::V6(ip) => {
                !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast()
            }
        }
    }
}

// ============================================================================
// 4. Tracker Client (HTTP and UDP BEP 15)
// ============================================================================

/// Generates a unique 20-byte client peer ID with client identification prefix `-CX0100-`.
pub fn generate_peer_id() -> [u8; 20] {
    let prefix = b"-CX0100-";
    let mut id = [0u8; 20];
    id[0..prefix.len()].copy_from_slice(prefix);
    let rand_bytes = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let rand_hash = sha1(&rand_bytes.to_le_bytes());
    id[prefix.len()..].copy_from_slice(&rand_hash[0..20 - prefix.len()]);
    id
}

/// Announces to a tracker and collects discovered peer socket addresses.
pub async fn announce_tracker(
    tracker_url: &str,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: u64,
) -> Result<Vec<SocketAddr>> {
    let t = tracker_url.trim();
    if t.starts_with("udp://") {
        announce_udp(t, info_hash, peer_id, port, uploaded, downloaded, left).await
    } else if t.starts_with("http://") || t.starts_with("https://") {
        announce_http(t, info_hash, peer_id, port, uploaded, downloaded, left).await
    } else {
        Err(anyhow!("unsupported tracker scheme: {tracker_url}"))
    }
}

/// HTTP Tracker announce (BEP 3).
async fn announce_http(
    tracker_url: &str,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: u64,
) -> Result<Vec<SocketAddr>> {
    let mut url_hash = String::new();
    for b in info_hash {
        url_hash.push_str(&format!("%{b:02X}"));
    }
    let mut url_peer_id = String::new();
    for b in peer_id {
        url_peer_id.push_str(&format!("%{b:02X}"));
    }

    let delim = if tracker_url.contains('?') { "&" } else { "?" };
    let full_url = format!(
        "{tracker_url}{delim}info_hash={url_hash}&peer_id={url_peer_id}&port={port}&uploaded={uploaded}&downloaded={downloaded}&left={left}&compact=1&event=started"
    );

    let client = crate::sysproxy::build_http_client(8, "")?;
    let resp = client.get(&full_url).send().await?;
    let body = resp.bytes().await?;

    let (val, _) = parse_bencode(&body).map_err(|e| anyhow!("failed to parse tracker response: {e}"))?;
    if let Some(err) = val.dict_get("failure reason").and_then(|v| v.as_str()) {
        return Err(anyhow!("tracker returned failure: {err}"));
    }

    let mut peers = Vec::new();
    if let Some(raw_peers) = val.dict_get("peers").and_then(|v| v.as_bytes()) {
        // Compact 6-byte peer format
        for chunk in raw_peers.chunks_exact(6) {
            let ip = Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
            let port = u16::from_be_bytes([chunk[4], chunk[5]]);
            let addr = SocketAddr::new(IpAddr::V4(ip), port);
            if is_valid_peer(addr) {
                peers.push(addr);
            }
        }
    } else if let Some(peer_list) = val.dict_get("peers").and_then(|v| v.as_list()) {
        // Dictionary peer format
        for p in peer_list {
            if let (Some(ip_str), Some(port_int)) = (
                p.dict_get("ip").and_then(|v| v.as_str()),
                p.dict_get("port").and_then(|v| v.as_int()),
            ) {
                if (1..=65535).contains(&port_int) {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        let addr = SocketAddr::new(ip, port_int as u16);
                        if is_valid_peer(addr) {
                            peers.push(addr);
                        }
                    }
                }
            }
        }
    }
    Ok(peers)
}

/// UDP Tracker announce (BEP 15).
async fn announce_udp(
    tracker_url: &str,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: u64,
) -> Result<Vec<SocketAddr>> {
    // Never leak direct UDP packets when an HTTP/SOCKS proxy is active!
    if crate::sysproxy::auto_configured() {
        return Err(anyhow!("UDP tracker skipped while HTTP/SOCKS proxy is active (preventing IP leak)"));
    }
    let clean = tracker_url
        .trim_start_matches("udp://")
        .trim_end_matches("/announce");
    let host_port = clean.split('/').next().unwrap_or(clean);

    let bind_addr = match crate::sysproxy::bind_local_ip() {
        Some(ip) => SocketAddr::new(ip, 0),
        None => SocketAddr::from(([0, 0, 0, 0], 0)),
    };
    let sock = UdpSocket::bind(bind_addr).await?;
    tokio::time::timeout(Duration::from_secs(5), sock.connect(host_port))
        .await
        .map_err(|_| anyhow!("udp tracker DNS/connect timeout"))??;

    // 1. Connection request
    let connection_magic: u64 = 0x41727101980;
    let action_connect: u32 = 0;
    let now_mix = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0) as u32;
    let transaction_id = (now_mix ^ std::process::id().wrapping_mul(0x9E37_79B9)).max(1);

    let mut req = [0u8; 16];
    req[0..8].copy_from_slice(&connection_magic.to_be_bytes());
    req[8..12].copy_from_slice(&action_connect.to_be_bytes());
    req[12..16].copy_from_slice(&transaction_id.to_be_bytes());

    sock.send(&req).await?;

    let mut resp = [0u8; 16];
    let conn_n = tokio::time::timeout(Duration::from_secs(5), sock.recv(&mut resp))
        .await
        .map_err(|_| anyhow!("udp tracker connection timeout"))??;
    if conn_n < 16 {
        return Err(anyhow!("udp tracker connect response too short"));
    }

    let resp_action = u32::from_be_bytes([resp[0], resp[1], resp[2], resp[3]]);
    let resp_tx = u32::from_be_bytes([resp[4], resp[5], resp[6], resp[7]]);
    if resp_action != 0 || resp_tx != transaction_id {
        return Err(anyhow!("udp tracker connection failed"));
    }
    let connection_id = &resp[8..16];

    // 2. Announce request
    let action_announce: u32 = 1;
    let announce_tx = transaction_id.wrapping_add(1).max(1);
    let mut ann_pkt = Vec::with_capacity(98);
    ann_pkt.extend_from_slice(connection_id);
    ann_pkt.extend_from_slice(&action_announce.to_be_bytes());
    ann_pkt.extend_from_slice(&announce_tx.to_be_bytes());
    ann_pkt.extend_from_slice(info_hash);
    ann_pkt.extend_from_slice(peer_id);
    ann_pkt.extend_from_slice(&downloaded.to_be_bytes());
    ann_pkt.extend_from_slice(&left.to_be_bytes());
    ann_pkt.extend_from_slice(&uploaded.to_be_bytes());
    ann_pkt.extend_from_slice(&2u32.to_be_bytes()); // event: started = 2
    ann_pkt.extend_from_slice(&0u32.to_be_bytes()); // IP = 0
    ann_pkt.extend_from_slice(&0u32.to_be_bytes()); // key = 0
    ann_pkt.extend_from_slice(&(-1i32).to_be_bytes()); // num_want = -1 (default)
    ann_pkt.extend_from_slice(&port.to_be_bytes());

    sock.send(&ann_pkt).await?;

    let mut ann_resp = vec![0u8; 2048];
    let n = tokio::time::timeout(Duration::from_secs(5), sock.recv(&mut ann_resp))
        .await
        .map_err(|_| anyhow!("udp tracker announce timeout"))??;

    if n < 20 {
        return Err(anyhow!("udp tracker announce response too short"));
    }
    let ann_action = u32::from_be_bytes([ann_resp[0], ann_resp[1], ann_resp[2], ann_resp[3]]);
    let ann_tx = u32::from_be_bytes([ann_resp[4], ann_resp[5], ann_resp[6], ann_resp[7]]);
    if ann_action != 1 || ann_tx != announce_tx {
        return Err(anyhow!("udp tracker announce rejected (action={ann_action})"));
    }

    let mut peers = Vec::new();
    for chunk in ann_resp[20..n].chunks_exact(6) {
        let ip = Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
        let p = u16::from_be_bytes([chunk[4], chunk[5]]);
        let addr = SocketAddr::new(IpAddr::V4(ip), p);
        if is_valid_peer(addr) {
            peers.push(addr);
        }
    }
    Ok(peers)
}

// ============================================================================
// 5. Peer Wire Protocol (BEP 3) & Magnet Metadata Exchange (BEP 10 / BEP 9)
// ============================================================================

const MSG_CHOKE: u8 = 0;
const MSG_UNCHOKE: u8 = 1;
const MSG_INTERESTED: u8 = 2;
const MSG_HAVE: u8 = 4;
const MSG_BITFIELD: u8 = 5;
const MSG_REQUEST: u8 = 6;
const MSG_PIECE: u8 = 7;
const MSG_EXTENDED: u8 = 20;

const MAX_WIRE_MSG: usize = 2 * 1024 * 1024;
const MAX_PEER_WORKERS: usize = 16;
const MAX_INFLIGHT_BLOCKS: usize = 8;

/// Establishes a BEP 3 + BEP 10 (extension bit) handshake with a peer.
/// Returns `(stream, peer_supports_bep10)`.
pub async fn peer_handshake_ext(
    addr: SocketAddr,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
) -> Result<(TcpStream, bool)> {
    let mut stream = crate::sysproxy::connect_tcp_through_proxy(&addr.ip().to_string(), addr.port(), 5, "")
        .await
        .map_err(|e| anyhow!("connect timeout/error to peer {addr}: {e}"))?;

    let mut handshake = [0u8; 68];
    handshake[0] = 19;
    handshake[1..20].copy_from_slice(BT_PROTOCOL);
    handshake[25] = 0x10; // BEP 10 Extension Protocol support
    handshake[28..48].copy_from_slice(info_hash);
    handshake[48..68].copy_from_slice(peer_id);

    stream.write_all(&handshake).await?;

    let mut reply = [0u8; 68];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut reply))
        .await
        .map_err(|_| anyhow!("handshake reply timeout from {addr}"))??;

    if reply[0] != 19 || &reply[1..20] != BT_PROTOCOL {
        return Err(anyhow!("invalid protocol handshake from peer"));
    }
    if &reply[28..48] != info_hash {
        return Err(anyhow!("info_hash mismatch from peer"));
    }

    let supports_ext = (reply[25] & 0x10) != 0;
    Ok((stream, supports_ext))
}

/// Establishes handshake with a peer (backwards-compatible wrapper).
pub async fn peer_handshake(
    addr: SocketAddr,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
) -> Result<TcpStream> {
    let (stream, _) = peer_handshake_ext(addr, info_hash, peer_id).await?;
    Ok(stream)
}

async fn write_peer_msg(stream: &mut TcpStream, msg_id: u8, payload: &[u8]) -> Result<()> {
    let len = (1 + payload.len()) as u32;
    let mut buf = Vec::with_capacity(4 + len as usize);
    buf.extend_from_slice(&len.to_be_bytes());
    buf.push(msg_id);
    buf.extend_from_slice(payload);
    stream.write_all(&buf).await?;
    Ok(())
}

/// Reads one length-prefixed BitTorrent peer message. Returns `Ok(None)` for keep-alive (`len == 0`).
async fn read_peer_msg(stream: &mut TcpStream, timeout: Duration) -> Result<Option<(u8, Vec<u8>)>> {
    let mut len_buf = [0u8; 4];
    tokio::time::timeout(timeout, stream.read_exact(&mut len_buf))
        .await
        .map_err(|_| anyhow!("peer read timeout"))??;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 {
        return Ok(None);
    }
    if len > MAX_WIRE_MSG {
        return Err(anyhow!("peer message too large: {len} bytes"));
    }
    let mut body = vec![0u8; len];
    tokio::time::timeout(timeout, stream.read_exact(&mut body))
        .await
        .map_err(|_| anyhow!("peer payload read timeout"))??;
    let msg_id = body[0];
    let payload = body[1..].to_vec();
    Ok(Some((msg_id, payload)))
}

/// Fetches the raw `info` dictionary from a peer via BEP 10 / BEP 9 (`ut_metadata`).
pub async fn fetch_metadata_from_peer(
    addr: SocketAddr,
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
) -> Result<Vec<u8>> {
    let (mut stream, supports_ext) = peer_handshake_ext(addr, info_hash, peer_id).await?;
    if !supports_ext {
        return Err(anyhow!("peer does not support BEP 10 extended messages"));
    }

    // Send BEP 10 extended handshake advertising our ut_metadata id = 1
    let mut m_dict = BTreeMap::new();
    m_dict.insert(b"ut_metadata".to_vec(), BVal::Int(1));
    let mut hs_dict = BTreeMap::new();
    hs_dict.insert(b"m".to_vec(), BVal::Dict(m_dict));
    let mut ext_payload = vec![0u8]; // ext_id = 0 (handshake)
    ext_payload.extend_from_slice(&BVal::Dict(hs_dict).encode());
    write_peer_msg(&mut stream, MSG_EXTENDED, &ext_payload).await?;

    let mut peer_ut_metadata: Option<u8> = None;
    let mut metadata_size: Option<usize> = None;

    // Wait for peer's extended handshake
    for _ in 0..16 {
        let Some((id, payload)) = read_peer_msg(&mut stream, Duration::from_secs(5)).await? else {
            continue;
        };
        if id == MSG_EXTENDED && !payload.is_empty() && payload[0] == 0 {
            let (val, _) = parse_bencode(&payload[1..])?;
            peer_ut_metadata = val
                .dict_get("m")
                .and_then(|m| m.dict_get("ut_metadata"))
                .and_then(|v| v.as_int())
                .filter(|&n| (1..=255).contains(&n))
                .map(|n| n as u8);
            metadata_size = val
                .dict_get("metadata_size")
                .and_then(|v| v.as_int())
                .filter(|&n| n > 0 && n <= 16 * 1024 * 1024)
                .map(|n| n as usize);
            break;
        }
    }

    let ut_id = peer_ut_metadata.ok_or_else(|| anyhow!("peer did not advertise ut_metadata"))?;
    let total_size = metadata_size.ok_or_else(|| anyhow!("peer missing metadata_size"))?;
    let piece_count = total_size.div_ceil(16 * 1024);

    // Request all metadata pieces
    for piece_idx in 0..piece_count {
        let mut req = BTreeMap::new();
        req.insert(b"msg_type".to_vec(), BVal::Int(0)); // request
        req.insert(b"piece".to_vec(), BVal::Int(piece_idx as i64));
        let mut payload = vec![ut_id];
        payload.extend_from_slice(&BVal::Dict(req).encode());
        write_peer_msg(&mut stream, MSG_EXTENDED, &payload).await?;
    }

    let mut pieces: Vec<Option<Vec<u8>>> = vec![None; piece_count];
    let mut received = 0usize;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(25);

    for _ in 0..(piece_count * 4 + 16) {
        if received >= piece_count || tokio::time::Instant::now() >= deadline {
            break;
        }
        let Some((id, payload)) = read_peer_msg(&mut stream, Duration::from_secs(6)).await? else {
            continue;
        };
        if id != MSG_EXTENDED || payload.len() < 2 || payload[0] != 1 {
            continue;
        }
        let (hdr, consumed) = parse_bencode(&payload[1..])?;
        let msg_type = hdr.dict_get("msg_type").and_then(|v| v.as_int()).unwrap_or(-1);
        let piece_idx_i64 = hdr.dict_get("piece").and_then(|v| v.as_int()).unwrap_or(-1);
        if piece_idx_i64 < 0 {
            continue;
        }
        let piece_idx = piece_idx_i64 as usize;
        if msg_type == 1 && piece_idx < piece_count && pieces[piece_idx].is_none() {
            let expected_len = if piece_idx + 1 == piece_count {
                let rem = total_size % (16 * 1024);
                if rem == 0 { 16 * 1024 } else { rem }
            } else {
                16 * 1024
            };
            let data = &payload[1 + consumed..];
            if data.len() > 16 * 1024 || data.len() != expected_len {
                return Err(anyhow!("invalid BEP 9 metadata piece length"));
            }
            pieces[piece_idx] = Some(data.to_vec());
            received += 1;
        } else if msg_type == 2 {
            return Err(anyhow!("peer rejected metadata request"));
        }
    }

    if received < piece_count {
        return Err(anyhow!("incomplete BEP 9 metadata ({received}/{piece_count})"));
    }
    let mut raw = Vec::with_capacity(total_size);
    for p in pieces {
        raw.extend_from_slice(&p.unwrap_or_default());
    }
    raw.truncate(total_size);
    if sha1(&raw) != *info_hash {
        return Err(anyhow!("BEP 9 metadata SHA-1 verification failed"));
    }
    Ok(raw)
}

fn bitfield_has(bits: &[u8], piece_idx: usize) -> bool {
    let byte = piece_idx / 8;
    let mask = 0x80u8 >> (piece_idx % 8);
    bits.get(byte).map(|&b| (b & mask) != 0).unwrap_or(false)
}

fn bitfield_set(bits: &mut Vec<u8>, piece_idx: usize, max_pieces: usize) {
    if piece_idx >= max_pieces {
        return;
    }
    let byte = piece_idx / 8;
    if byte >= bits.len() {
        bits.resize(byte + 1, 0);
    }
    bits[byte] |= 0x80u8 >> (piece_idx % 8);
}

fn piece_size_for(metainfo: &TorrentMetainfo, piece_idx: usize) -> usize {
    let plen = metainfo.piece_length as u64;
    let num_pieces = metainfo.piece_hashes.len();
    if piece_idx + 1 == num_pieces {
        let rem = (metainfo.total_length % plen) as usize;
        if rem == 0 { plen as usize } else { rem }
    } else {
        plen as usize
    }
}

/// Writes a verified piece across one or more files in `metainfo.files`.
async fn write_piece_to_files(
    dest_dir: &Path,
    metainfo: &TorrentMetainfo,
    piece_idx: usize,
    data: &[u8],
) -> Result<()> {
    let piece_start = (piece_idx as u64) * (metainfo.piece_length as u64);
    let piece_end = piece_start + data.len() as u64;

    for f in &metainfo.files {
        let file_start = f.offset;
        let file_end = f.offset + f.length;
        if file_end <= piece_start || file_start >= piece_end {
            continue;
        }
        let overlap_start = piece_start.max(file_start);
        let overlap_end = piece_end.min(file_end);
        let data_off = (overlap_start - piece_start) as usize;
        let data_len = (overlap_end - overlap_start) as usize;
        let file_off = overlap_start - file_start;

        let path = dest_dir.join(&f.path);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .await?;
        file.seek(std::io::SeekFrom::Start(file_off)).await?;
        file.write_all(&data[data_off..data_off + data_len]).await?;
    }
    Ok(())
}

/// Reads an existing piece from disk across `metainfo.files` for resume SHA-1 verification.
async fn read_piece_from_files(
    dest_dir: &Path,
    metainfo: &TorrentMetainfo,
    piece_idx: usize,
) -> Option<Vec<u8>> {
    let plen = piece_size_for(metainfo, piece_idx);
    let piece_start = (piece_idx as u64) * (metainfo.piece_length as u64);
    let piece_end = piece_start + plen as u64;
    let mut out = vec![0u8; plen];

    for f in &metainfo.files {
        let file_start = f.offset;
        let file_end = f.offset + f.length;
        if file_end <= piece_start || file_start >= piece_end {
            continue;
        }
        let overlap_start = piece_start.max(file_start);
        let overlap_end = piece_end.min(file_end);
        let data_off = (overlap_start - piece_start) as usize;
        let data_len = (overlap_end - overlap_start) as usize;
        let file_off = overlap_start - file_start;

        let path = dest_dir.join(&f.path);
        let mut file = tokio::fs::File::open(&path).await.ok()?;
        file.seek(std::io::SeekFrom::Start(file_off)).await.ok()?;
        file.read_exact(&mut out[data_off..data_off + data_len]).await.ok()?;
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PieceState {
    Missing,
    InFlight,
    Done,
}

struct SwarmState {
    pieces: Vec<PieceState>,
    verified_bytes: u64,
    active_peers: usize,
}

impl SwarmState {
    /// Claims the next missing piece that the peer owns, prioritizing first & last pieces
    /// for sequential media streaming playback, then ascending order.
    fn claim_for_peer(&mut self, peer_bits: &[u8]) -> Option<usize> {
        let n = self.pieces.len();
        if n == 0 {
            return None;
        }
        // Prioritize head (0) and tail (n-1) for sequential MP4/MKV streaming
        for cand in [0, n - 1] {
            if self.pieces[cand] == PieceState::Missing && bitfield_has(peer_bits, cand) {
                self.pieces[cand] = PieceState::InFlight;
                return Some(cand);
            }
        }
        for i in 0..n {
            if self.pieces[i] == PieceState::Missing && bitfield_has(peer_bits, i) {
                self.pieces[i] = PieceState::InFlight;
                return Some(i);
            }
        }
        None
    }

    fn all_done(&self) -> bool {
        self.pieces.iter().all(|&s| s == PieceState::Done)
    }
}

/// Downloads pieces from a single connected peer using BEP 3 pipelined block requests.
async fn run_peer_worker(
    addr: SocketAddr,
    peer_id: [u8; 20],
    metainfo: Arc<TorrentMetainfo>,
    dest_dir: PathBuf,
    swarm: Arc<tokio::sync::Mutex<SwarmState>>,
    shared: Arc<crate::engine::SharedState>,
) -> Result<()> {
    let (mut stream, _) = peer_handshake_ext(addr, &metainfo.info_hash, &peer_id).await?;
    {
        let mut s = swarm.lock().await;
        s.active_peers += 1;
        shared.set_phase(&format!("Downloading [{} active peer(s)]", s.active_peers));
    }

    let result = peer_worker_loop(&mut stream, &metainfo, &dest_dir, &swarm, &shared).await;

    {
        let mut s = swarm.lock().await;
        s.active_peers = s.active_peers.saturating_sub(1);
    }
    result
}

async fn peer_worker_loop(
    stream: &mut TcpStream,
    metainfo: &TorrentMetainfo,
    dest_dir: &Path,
    swarm: &Arc<tokio::sync::Mutex<SwarmState>>,
    shared: &Arc<crate::engine::SharedState>,
) -> Result<()> {
    let mut peer_bits: Vec<u8> = Vec::new();
    let mut peer_choking = true;

    // Announce our interest immediately
    write_peer_msg(stream, MSG_INTERESTED, &[]).await?;

    let max_pieces = metainfo.piece_hashes.len();
    // Drain initial Bitfield/Have/Unchoke burst before claiming work
    for _ in 0..8 {
        match read_peer_msg(stream, Duration::from_secs(3)).await {
            Ok(Some((MSG_BITFIELD, payload))) => {
                peer_bits = payload;
            }
            Ok(Some((MSG_HAVE, payload))) if payload.len() == 4 => {
                let idx = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                bitfield_set(&mut peer_bits, idx, max_pieces);
            }
            Ok(Some((MSG_UNCHOKE, _))) => {
                peer_choking = false;
                if !peer_bits.is_empty() {
                    break;
                }
            }
            Ok(Some((MSG_CHOKE, _))) => {
                peer_choking = true;
            }
            Ok(None) | Ok(Some(_)) => {}
            Err(_) => break,
        }
    }

    // Wait up to ~10s for unchoke if peer started choked
    let mut wait_rounds = 0;
    while peer_choking && wait_rounds < 5 {
        crate::engine::wait_if_paused(shared).await?;
        if shared.cancelled.load(Ordering::SeqCst) {
            return Ok(());
        }
        match read_peer_msg(stream, Duration::from_secs(2)).await? {
            Some((MSG_UNCHOKE, _)) => peer_choking = false,
            Some((MSG_BITFIELD, payload)) => peer_bits = payload,
            Some((MSG_HAVE, payload)) if payload.len() == 4 => {
                let idx = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                bitfield_set(&mut peer_bits, idx, max_pieces);
            }
            _ => {}
        }
        wait_rounds += 1;
    }
    if peer_choking {
        return Err(anyhow!("peer remained choked"));
    }

    let mut idle_waits = 0u32;
    loop {
        crate::engine::wait_if_paused(shared).await?;
        if shared.cancelled.load(Ordering::SeqCst) {
            return Ok(());
        }

        let (piece_idx, any_inflight) = {
            let mut s = swarm.lock().await;
            if s.all_done() {
                return Ok(());
            }
            let inflight = s.pieces.iter().any(|&p| p == PieceState::InFlight);
            (s.claim_for_peer(&peer_bits), inflight)
        };
        let Some(piece_idx) = piece_idx else {
            if any_inflight && idle_waits < 60 {
                idle_waits += 1;
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }
            return Ok(());
        };
        idle_waits = 0;

        let piece_len = piece_size_for(metainfo, piece_idx);
        let fetch_res = download_single_piece(
            stream,
            piece_idx as u32,
            piece_len,
            max_pieces,
            &mut peer_bits,
            &mut peer_choking,
            shared,
        )
        .await;

        match fetch_res {
            Ok(data) => {
                if sha1(&data) != metainfo.piece_hashes[piece_idx] {
                    // Hash mismatch: release piece and drop bad peer
                    let mut s = swarm.lock().await;
                    if s.pieces[piece_idx] == PieceState::InFlight {
                        s.pieces[piece_idx] = PieceState::Missing;
                    }
                    return Err(anyhow!("piece {piece_idx} failed SHA-1 verification"));
                }
                write_piece_to_files(dest_dir, metainfo, piece_idx, &data).await?;

                let (done_bytes, done_count, total_pieces, active) = {
                    let mut s = swarm.lock().await;
                    s.pieces[piece_idx] = PieceState::Done;
                    s.verified_bytes += piece_len as u64;
                    let cnt = s.pieces.iter().filter(|&&p| p == PieceState::Done).count();
                    (s.verified_bytes, cnt, s.pieces.len(), s.active_peers)
                };
                shared.downloaded.store(done_bytes, Ordering::SeqCst);
                if let Ok(mut pd) = shared.part_done.lock() {
                    if piece_idx < pd.len() {
                        pd[piece_idx] = piece_len as u64;
                    }
                }
                shared.set_phase(&format!(
                    "Piece {done_count}/{total_pieces} ({active} peer(s))"
                ));
            }
            Err(e) => {
                let mut s = swarm.lock().await;
                if s.pieces[piece_idx] == PieceState::InFlight {
                    s.pieces[piece_idx] = PieceState::Missing;
                }
                return Err(e);
            }
        }
    }
}

async fn download_single_piece(
    stream: &mut TcpStream,
    piece_idx: u32,
    piece_len: usize,
    max_pieces: usize,
    peer_bits: &mut Vec<u8>,
    peer_choking: &mut bool,
    shared: &Arc<crate::engine::SharedState>,
) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; piece_len];
    let mut blocks: Vec<(u32, u32)> = Vec::new();
    let mut off = 0u32;
    while (off as usize) < piece_len {
        let len = (BLOCK_SIZE as usize).min(piece_len - off as usize) as u32;
        blocks.push((off, len));
        off += len;
    }

    let total_blocks = blocks.len();
    let mut received_mask = vec![false; total_blocks];
    let mut received_count = 0usize;
    let mut next_req = 0usize;
    let mut inflight = 0usize;
    let mut last_progress = tokio::time::Instant::now();

    while received_count < total_blocks {
        crate::engine::wait_if_paused(shared).await?;
        if shared.cancelled.load(Ordering::SeqCst) {
            return Err(anyhow!("cancelled"));
        }
        if *peer_choking {
            return Err(anyhow!("choked mid-piece"));
        }
        if last_progress.elapsed() > Duration::from_secs(45) {
            return Err(anyhow!("peer stalled mid-piece"));
        }

        // Fill request pipeline
        while inflight < MAX_INFLIGHT_BLOCKS && next_req < total_blocks {
            let (b_off, b_len) = blocks[next_req];
            let mut req = [0u8; 12];
            req[0..4].copy_from_slice(&piece_idx.to_be_bytes());
            req[4..8].copy_from_slice(&b_off.to_be_bytes());
            req[8..12].copy_from_slice(&b_len.to_be_bytes());
            write_peer_msg(stream, MSG_REQUEST, &req).await?;
            next_req += 1;
            inflight += 1;
        }

        match read_peer_msg(stream, Duration::from_secs(12)).await? {
            Some((MSG_PIECE, payload)) if payload.len() >= 8 => {
                let idx = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                let begin = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
                let block_data = &payload[8..];
                if idx == piece_idx {
                    if let Some(pos) = blocks.iter().position(|&(o, l)| o == begin && l as usize == block_data.len()) {
                        if !received_mask[pos] {
                            let start = begin as usize;
                            buf[start..start + block_data.len()].copy_from_slice(block_data);
                            received_mask[pos] = true;
                            received_count += 1;
                            inflight = inflight.saturating_sub(1);
                            last_progress = tokio::time::Instant::now();
                        }
                    }
                }
            }
            Some((MSG_CHOKE, _)) => {
                *peer_choking = true;
            }
            Some((MSG_UNCHOKE, _)) => {
                *peer_choking = false;
            }
            Some((MSG_HAVE, payload)) if payload.len() == 4 => {
                let idx = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                bitfield_set(peer_bits, idx, max_pieces);
            }
            Some((MSG_BITFIELD, payload)) => {
                *peer_bits = payload;
            }
            _ => {}
        }
    }

    Ok(buf)
}

// ============================================================================
// 6. Main Torrent Engine Worker (Coordinates with CX Downloader App)
// ============================================================================

/// Downloads a torrent from a resolved `TorrentMetainfo` and explicit peer list
/// (also used directly by end-to-end tests).
pub async fn download_torrent_with_peers(
    metainfo: TorrentMetainfo,
    peers: Vec<SocketAddr>,
    dest_dir: PathBuf,
    shared: Arc<crate::engine::SharedState>,
) -> Result<()> {
    let metainfo = Arc::new(metainfo);
    let num_pieces = metainfo.piece_hashes.len();
    if num_pieces == 0 || metainfo.total_length == 0 {
        return Err(anyhow!("Torrent metadata has no downloadable pieces"));
    }

    tokio::fs::create_dir_all(&dest_dir).await?;
    shared.has_total.store(true, Ordering::SeqCst);
    shared.total.store(metainfo.total_length, Ordering::SeqCst);
    shared.resumable.store(true, Ordering::SeqCst);

    // Initialize piece segments in UI part info
    {
        let mut pt = Vec::with_capacity(num_pieces);
        let mut pd = Vec::with_capacity(num_pieces);
        let plen = metainfo.piece_length as u64;
        for i in 0..num_pieces {
            let start = (i as u64) * plen;
            let end = ((i as u64 + 1) * plen).min(metainfo.total_length);
            pt.push((start, end));
            pd.push(0);
        }
        if let Ok(mut g) = shared.part_total.lock() {
            *g = pt;
        }
        if let Ok(mut g) = shared.part_done.lock() {
            *g = pd;
        }
    }

    // Resume integrity check against existing files on disk
    shared.set_phase("Verifying existing pieces");
    let mut piece_states = vec![PieceState::Missing; num_pieces];
    let mut verified_bytes = 0u64;

    for (i, expected_hash) in metainfo.piece_hashes.iter().enumerate() {
        crate::engine::wait_if_paused(&shared).await?;
        if shared.cancelled.load(Ordering::SeqCst) {
            return Err(anyhow!("cancelled"));
        }
        if let Some(buf) = read_piece_from_files(&dest_dir, &metainfo, i).await {
            if sha1(&buf) == *expected_hash {
                let sz = buf.len() as u64;
                piece_states[i] = PieceState::Done;
                verified_bytes += sz;
                if let Ok(mut pd) = shared.part_done.lock() {
                    if i < pd.len() {
                        pd[i] = sz;
                    }
                }
            }
        }
    }

    shared.downloaded.store(verified_bytes, Ordering::SeqCst);
    if verified_bytes >= metainfo.total_length {
        shared.set_phase("Completed — Verified");
        shared.succeeded.store(true, Ordering::SeqCst);
        return Ok(());
    }

    if peers.is_empty() {
        return Err(anyhow!(
            "No peers returned by trackers for '{}'",
            metainfo.name
        ));
    }

    let peer_id = generate_peer_id();
    let swarm = Arc::new(tokio::sync::Mutex::new(SwarmState {
        pieces: piece_states,
        verified_bytes,
        active_peers: 0,
    }));

    shared.set_phase(&format!("Connecting to {} peer(s)", peers.len()));

    let mut handles = tokio::task::JoinSet::new();
    let mut peer_iter = peers.into_iter();
    for addr in peer_iter.by_ref().take(MAX_PEER_WORKERS) {
        let m = metainfo.clone();
        let d = dest_dir.clone();
        let sw = swarm.clone();
        let sh = shared.clone();
        handles.spawn(async move {
            let _ = run_peer_worker(addr, peer_id, m, d, sw, sh).await;
        });
    }

    while handles.join_next().await.is_some() {
        if shared.cancelled.load(Ordering::SeqCst) || swarm.lock().await.all_done() {
            handles.abort_all();
            break;
        }
        // Replenish disconnected peer slots from the remaining peer pool.
        if let Some(addr) = peer_iter.next() {
            let m = metainfo.clone();
            let d = dest_dir.clone();
            let sw = swarm.clone();
            let sh = shared.clone();
            handles.spawn(async move {
                let _ = run_peer_worker(addr, peer_id, m, d, sw, sh).await;
            });
        }
    }

    if shared.cancelled.load(Ordering::SeqCst) {
        return Err(anyhow!("cancelled"));
    }

    let done = swarm.lock().await.all_done();
    if done {
        shared.set_phase("Completed — Verified");
        shared.succeeded.store(true, Ordering::SeqCst);
        Ok(())
    } else {
        let got = shared.downloaded.load(Ordering::SeqCst);
        Err(anyhow!(
            "Peers disconnected before completion ({got}/{} bytes verified)",
            metainfo.total_length
        ))
    }
}

/// Downloads a torrent (magnet link or `.torrent` file) to `dest_dir`.
/// Progress, speed, phases, and state are reported directly to `shared`.
pub async fn start_torrent(
    url_or_path: String,
    dest_dir: PathBuf,
    shared: Arc<crate::engine::SharedState>,
) -> Result<()> {
    shared.set_phase("Parsing torrent metadata");

    let mut metainfo = if url_or_path.starts_with("magnet:?") {
        parse_magnet(&url_or_path)?
    } else if crate::model::is_local_torrent_file(&url_or_path) {
        parse_torrent_file(Path::new(&url_or_path))?
    } else if url_or_path.starts_with("http://") || url_or_path.starts_with("https://") {
        let client = crate::sysproxy::build_http_client(20, "")?;
        let resp = client.get(&url_or_path).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Failed to download .torrent file: HTTP {}", resp.status()));
        }
        let bytes = resp.bytes().await?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(anyhow!(".torrent file exceeds 32 MiB limit"));
        }
        parse_torrent_bytes(&bytes)?
    } else {
        return Err(anyhow!("Unsupported torrent source: {url_or_path}"));
    };

    if let Ok(mut g) = shared.resolved_name.lock() {
        *g = Some(metainfo.name.clone());
    }

    // Discover peers via trackers concurrently
    shared.set_phase("Announcing to trackers");
    let peer_id = generate_peer_id();
    let mut peer_set: HashSet<SocketAddr> = HashSet::new();
    let mut tracker_tasks = tokio::task::JoinSet::new();
    for tracker in metainfo.trackers.clone() {
        let ih = metainfo.info_hash;
        let left = metainfo.total_length;
        tracker_tasks.spawn(async move {
            announce_tracker(&tracker, &ih, &peer_id, 6881, 0, 0, left).await
        });
    }
    while let Some(res) = tracker_tasks.join_next().await {
        if shared.cancelled.load(Ordering::SeqCst) {
            tracker_tasks.abort_all();
            return Err(anyhow!("cancelled"));
        }
        if let Ok(Ok(found)) = res {
            for p in found {
                peer_set.insert(p);
            }
        }
    }

    let peers: Vec<SocketAddr> = peer_set.into_iter().collect();
    if peers.is_empty() {
        return Err(anyhow!(
            "No peers found from {} tracker(s) for '{}'",
            metainfo.trackers.len(),
            metainfo.name
        ));
    }

    // For magnet links, fetch real info dictionary via BEP 10 / BEP 9 ut_metadata
    if metainfo.piece_hashes.is_empty() {
        shared.set_phase(&format!(
            "Fetching magnet metadata from {} peer(s)",
            peers.len()
        ));
        let mut resolved_info: Option<Vec<u8>> = None;
        for addr in peers.iter().take(12) {
            crate::engine::wait_if_paused(&shared).await?;
            if shared.cancelled.load(Ordering::SeqCst) {
                return Err(anyhow!("cancelled"));
            }
            if let Ok(raw) = fetch_metadata_from_peer(*addr, &metainfo.info_hash, &peer_id).await {
                resolved_info = Some(raw);
                break;
            }
        }
        let raw_info = resolved_info.ok_or_else(|| {
            anyhow!(
                "Could not fetch magnet metadata via BEP 9 from any of {} peer(s)",
                peers.len()
            )
        })?;
        metainfo = parse_info_dict_bytes(&raw_info, &metainfo.info_hash, metainfo.trackers)?;
        if let Ok(mut g) = shared.resolved_name.lock() {
            *g = Some(metainfo.name.clone());
        }
    }

    download_torrent_with_peers(metainfo, peers, dest_dir, shared).await
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha1_standard_vectors() {
        // FIPS 180-1 test vector 1: "abc"
        let hash = sha1(b"abc");
        assert_eq!(hex_encode(&hash), "a9993e364706816aba3e25717850c26c9cd0d89d");

        // FIPS 180-1 test vector 2: empty string
        let empty_hash = sha1(b"");
        assert_eq!(
            hex_encode(&empty_hash),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
    }

    #[test]
    fn test_bencode_integer() {
        let (val, len) = parse_bencode(b"i42e").unwrap();
        assert_eq!(val, BVal::Int(42));
        assert_eq!(len, 4);

        let (val_neg, _) = parse_bencode(b"i-123e").unwrap();
        assert_eq!(val_neg, BVal::Int(-123));
        assert_eq!(val_neg.encode(), b"i-123e");
    }

    #[test]
    fn test_bencode_string() {
        let (val, len) = parse_bencode(b"4:spam").unwrap();
        assert_eq!(val, BVal::Bytes(b"spam".to_vec()));
        assert_eq!(len, 6);
        assert_eq!(val.encode(), b"4:spam");
    }

    #[test]
    fn test_bencode_list_and_dict() {
        let raw = b"d4:spaml1:a1:bee";
        let (val, len) = parse_bencode(raw).unwrap();
        assert_eq!(len, raw.len());
        assert_eq!(val.encode(), raw);
        let list = val.dict_get("spam").unwrap().as_list().unwrap();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_magnet_link_parsing() {
        let magnet = "magnet:?xt=urn:btih:c12fe1c06bba254a9dc9f519b335380dc1f74c26&dn=Ubuntu&tr=udp%3A%2F%2Ftracker.test.com%3A1337";
        let meta = parse_magnet(magnet).unwrap();
        assert_eq!(meta.info_hash_hex, "c12fe1c06bba254a9dc9f519b335380dc1f74c26");
        assert_eq!(meta.name, "Ubuntu");
        assert_eq!(meta.trackers[0], "udp://tracker.test.com:1337");
        assert!(meta.is_magnet);
    }

    #[test]
    fn test_torrent_metainfo_parsing() {
        // Build a mock .torrent dictionary
        let mut info_dict = BTreeMap::new();
        info_dict.insert(b"name".to_vec(), BVal::Bytes(b"test.iso".to_vec()));
        info_dict.insert(b"piece length".to_vec(), BVal::Int(65536));
        info_dict.insert(b"length".to_vec(), BVal::Int(131072));
        let pieces = [0u8; 40]; // 2 pieces of 20 bytes
        info_dict.insert(b"pieces".to_vec(), BVal::Bytes(pieces.to_vec()));

        let mut root_dict = BTreeMap::new();
        root_dict.insert(b"announce".to_vec(), BVal::Bytes(b"http://tracker.example.com/announce".to_vec()));
        root_dict.insert(b"info".to_vec(), BVal::Dict(info_dict));

        let encoded = BVal::Dict(root_dict).encode();
        let meta = parse_torrent_bytes(&encoded).unwrap();

        assert_eq!(meta.name, "test.iso");
        assert_eq!(meta.piece_length, 65536);
        assert_eq!(meta.total_length, 131072);
        assert_eq!(meta.piece_hashes.len(), 2);
        assert_eq!(meta.trackers[0], "http://tracker.example.com/announce");
        assert!(!meta.is_magnet);
    }

    #[tokio::test]
    async fn test_real_peer_wire_download_end_to_end() {
        let payload: Vec<u8> = (0..40_000usize).map(|i| (i.wrapping_mul(31) & 0xFF) as u8).collect();
        let piece_len = 32_768usize;
        let h0 = sha1(&payload[0..piece_len]);
        let h1 = sha1(&payload[piece_len..]);
        let mut pieces_cat = Vec::with_capacity(40);
        pieces_cat.extend_from_slice(&h0);
        pieces_cat.extend_from_slice(&h1);

        let mut info_dict = BTreeMap::new();
        info_dict.insert(b"name".to_vec(), BVal::Bytes(b"real_peer_test.bin".to_vec()));
        info_dict.insert(b"piece length".to_vec(), BVal::Int(piece_len as i64));
        info_dict.insert(b"length".to_vec(), BVal::Int(payload.len() as i64));
        info_dict.insert(b"pieces".to_vec(), BVal::Bytes(pieces_cat));

        let mut root_dict = BTreeMap::new();
        root_dict.insert(b"announce".to_vec(), BVal::Bytes(b"http://127.0.0.1/announce".to_vec()));
        root_dict.insert(b"info".to_vec(), BVal::Dict(info_dict));
        let meta = parse_torrent_bytes(&BVal::Dict(root_dict).encode()).unwrap();

        // Spawn a real loopback BitTorrent seeder peer
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let peer_addr = listener.local_addr().unwrap();
        let ih = meta.info_hash;
        let seed_data = payload.clone();
        let seeder = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut hs = [0u8; 68];
            sock.read_exact(&mut hs).await.unwrap();
            assert_eq!(&hs[28..48], &ih);
            let mut reply = [0u8; 68];
            reply[0] = 19;
            reply[1..20].copy_from_slice(BT_PROTOCOL);
            reply[28..48].copy_from_slice(&ih);
            reply[48..68].copy_from_slice(b"-SD0001-123456789012");
            sock.write_all(&reply).await.unwrap();

            // Send Bitfield (pieces 0 and 1 present = 0b1100_0000) + Unchoke
            write_peer_msg(&mut sock, MSG_BITFIELD, &[0b1100_0000]).await.unwrap();
            write_peer_msg(&mut sock, MSG_UNCHOKE, &[]).await.unwrap();

            while let Ok(Some((msg_id, body))) = read_peer_msg(&mut sock, Duration::from_secs(3)).await {
                if msg_id == MSG_REQUEST && body.len() == 12 {
                    let idx = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                    let begin = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                    let len = u32::from_be_bytes([body[8], body[9], body[10], body[11]]) as usize;
                    let start = idx * piece_len + begin;
                    let mut p = Vec::with_capacity(8 + len);
                    p.extend_from_slice(&(idx as u32).to_be_bytes());
                    p.extend_from_slice(&(begin as u32).to_be_bytes());
                    p.extend_from_slice(&seed_data[start..start + len]);
                    write_peer_msg(&mut sock, MSG_PIECE, &p).await.unwrap();
                }
            }
        });

        let temp_dir = std::env::temp_dir().join(format!("cx-bt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let shared = Arc::new(crate::engine::SharedState::new());

        download_torrent_with_peers(meta, vec![peer_addr], temp_dir.clone(), shared.clone())
            .await
            .expect("peer wire download must succeed");

        assert!(shared.succeeded.load(Ordering::SeqCst));
        assert_eq!(shared.downloaded.load(Ordering::SeqCst), payload.len() as u64);
        let written = std::fs::read(temp_dir.join("real_peer_test.bin")).unwrap();
        assert_eq!(written, payload);

        seeder.abort();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn test_bep9_magnet_metadata_exchange() {
        let mut info_dict = BTreeMap::new();
        info_dict.insert(b"name".to_vec(), BVal::Bytes(b"magnet_file.dat".to_vec()));
        info_dict.insert(b"piece length".to_vec(), BVal::Int(16384));
        info_dict.insert(b"length".to_vec(), BVal::Int(100));
        info_dict.insert(b"pieces".to_vec(), BVal::Bytes(vec![0u8; 20]));
        let raw_info = BVal::Dict(info_dict).encode();
        let ih = sha1(&raw_info);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let peer_addr = listener.local_addr().unwrap();
        let raw_clone = raw_info.clone();
        let seeder = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut hs = [0u8; 68];
            sock.read_exact(&mut hs).await.unwrap();
            let mut reply = [0u8; 68];
            reply[0] = 19;
            reply[1..20].copy_from_slice(BT_PROTOCOL);
            reply[25] = 0x10;
            reply[28..48].copy_from_slice(&ih);
            reply[48..68].copy_from_slice(b"-SD0001-123456789012");
            sock.write_all(&reply).await.unwrap();

            // Read client ext handshake, reply with peer ext handshake
            let _ = read_peer_msg(&mut sock, Duration::from_secs(3)).await.unwrap();
            let mut m = BTreeMap::new();
            m.insert(b"ut_metadata".to_vec(), BVal::Int(2));
            let mut hs_d = BTreeMap::new();
            hs_d.insert(b"m".to_vec(), BVal::Dict(m));
            hs_d.insert(b"metadata_size".to_vec(), BVal::Int(raw_clone.len() as i64));
            let mut p = vec![0u8];
            p.extend_from_slice(&BVal::Dict(hs_d).encode());
            write_peer_msg(&mut sock, MSG_EXTENDED, &p).await.unwrap();

            // Read metadata piece request and send data reply
            let _ = read_peer_msg(&mut sock, Duration::from_secs(3)).await.unwrap();
            let mut hdr = BTreeMap::new();
            hdr.insert(b"msg_type".to_vec(), BVal::Int(1));
            hdr.insert(b"piece".to_vec(), BVal::Int(0));
            hdr.insert(b"total_size".to_vec(), BVal::Int(raw_clone.len() as i64));
            let mut dp = vec![1u8];
            dp.extend_from_slice(&BVal::Dict(hdr).encode());
            dp.extend_from_slice(&raw_clone);
            write_peer_msg(&mut sock, MSG_EXTENDED, &dp).await.unwrap();
        });

        let fetched = fetch_metadata_from_peer(peer_addr, &ih, &generate_peer_id())
            .await
            .expect("BEP 9 metadata fetch must succeed");
        assert_eq!(fetched, raw_info);
        let parsed = parse_info_dict_bytes(&fetched, &ih, vec![]).unwrap();
        assert_eq!(parsed.name, "magnet_file.dat");
        seeder.abort();
    }
}
