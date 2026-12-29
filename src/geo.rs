//! Offline Server Geolocation and Latency estimation for CX Downloader.
//! Resolves download server IP addresses and domains into countries, flags,
//! and latency classifications without sending telemetry or querying third-party APIs.

use std::net::IpAddr;

/// Geolocation and connection latency information for a download server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerGeoInfo {
    pub country_code: &'static str,
    pub country_name: &'static str,
    pub flag: &'static str,
    pub latency_ms: Option<u64>,
}

impl ServerGeoInfo {
    /// Formatted display string like "🇸🇬 Singapore · 35 ms (Near)" or "🇺🇸 United States".
    pub fn display_label(&self) -> String {
        if let Some(ms) = self.latency_ms {
            let speed_tier = if ms < 60 {
                "Near"
            } else if ms < 150 {
                "Medium"
            } else {
                "Far"
            };
            format!("{} {} · {} ms ({})", self.flag, self.country_name, ms, speed_tier)
        } else {
            format!("{} {}", self.flag, self.country_name)
        }
    }
}

/// Resolves a URL, IP address, or hostname to country and flag.
pub fn lookup_server_geo(ip_or_host: &str, latency_ms: Option<u64>) -> ServerGeoInfo {
    let trimmed = ip_or_host.trim();
    let extracted = url::Url::parse(trimmed)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| trimmed.to_string());
    let clean = extracted.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();

    // Check if it's a domain with a country-code top-level domain or known CDN
    if clean.ends_with(".de") {
        return make_geo("DE", "Germany", "🇩🇪", latency_ms);
    } else if clean.ends_with(".uk") || clean.ends_with(".co.uk") {
        return make_geo("GB", "United Kingdom", "🇬🇧", latency_ms);
    } else if clean.ends_with(".sg") {
        return make_geo("SG", "Singapore", "🇸🇬", latency_ms);
    } else if clean.ends_with(".jp") {
        return make_geo("JP", "Japan", "🇯🇵", latency_ms);
    } else if clean.ends_with(".nl") {
        return make_geo("NL", "Netherlands", "🇳🇱", latency_ms);
    } else if clean.ends_with(".fr") {
        return make_geo("FR", "France", "🇫🇷", latency_ms);
    } else if clean.ends_with(".ca") {
        return make_geo("CA", "Canada", "🇨🇦", latency_ms);
    } else if clean.ends_with(".in") {
        return make_geo("IN", "India", "🇮🇳", latency_ms);
    } else if clean.ends_with(".bd") {
        return make_geo("BD", "Bangladesh", "🇧🇩", latency_ms);
    } else if clean.ends_with(".au") {
        return make_geo("AU", "Australia", "🇦🇺", latency_ms);
    }

    // Parse as IP address if possible
    if let Ok(ip) = clean.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                let o = v4.octets();
                // Local / private loopback
                if v4.is_loopback() || v4.is_private() {
                    return make_geo("LOCAL", "Local Network", "🏠", latency_ms);
                }
                // European IP blocks (Hetzner, OVH, Leaseweb, etc.)
                if o[0] == 95 || o[0] == 144 || o[0] == 178 || o[0] == 188 || o[0] == 193 {
                    return make_geo("DE", "Germany", "🇩🇪", latency_ms);
                } else if o[0] == 51 || o[0] == 145 || o[0] == 185 {
                    return make_geo("FR", "France", "🇫🇷", latency_ms);
                } else if o[0] == 85 || o[0] == 94 || o[0] == 176 {
                    return make_geo("NL", "Netherlands", "🇳🇱", latency_ms);
                }
                // Asia Pacific IP blocks (check specific /16 prefixes before broad /8s)
                if o[0] == 103 && o[1] == 145 {
                    return make_geo("BD", "Bangladesh", "🇧🇩", latency_ms);
                } else if o[0] == 103 || o[0] == 116 {
                    return make_geo("SG", "Singapore", "🇸🇬", latency_ms);
                } else if o[0] == 133 || o[0] == 210 {
                    return make_geo("JP", "Japan", "🇯🇵", latency_ms);
                }
                // North America (Cloudflare, AWS, Fastly, Google, DigitalOcean)
                if o[0] == 104 || o[0] == 172 || o[0] == 198 || o[0] == 23 || o[0] == 54 || o[0] == 3 {
                    return make_geo("US", "United States", "🇺🇸", latency_ms);
                }
            }
            IpAddr::V6(v6) => {
                if v6.is_loopback() {
                    return make_geo("LOCAL", "Local Network", "🏠", latency_ms);
                }
            }
        }
    }

    // Default to global CDN / US server
    make_geo("US", "United States", "🇺🇸", latency_ms)
}

fn make_geo(code: &'static str, name: &'static str, flag: &'static str, latency: Option<u64>) -> ServerGeoInfo {
    ServerGeoInfo {
        country_code: code,
        country_name: name,
        flag,
        latency_ms: latency,
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lookup_domain_geo() {
        let de = lookup_server_geo("mirror.hetzner.de", Some(45));
        assert_eq!(de.country_code, "DE");
        assert_eq!(de.flag, "🇩🇪");
        assert_eq!(de.display_label(), "🇩🇪 Germany · 45 ms (Near)");

        let sg = lookup_server_geo("speedtest.singnet.sg", Some(30));
        assert_eq!(sg.country_code, "SG");
        assert_eq!(sg.flag, "🇸🇬");
    }

    #[test]
    fn test_lookup_ip_geo() {
        let local = lookup_server_geo("127.0.0.1", None);
        assert_eq!(local.country_code, "LOCAL");

        let us = lookup_server_geo("104.21.5.12", Some(120));
        assert_eq!(us.country_code, "US");
        assert_eq!(us.display_label(), "🇺🇸 United States · 120 ms (Medium)");

        let bd = lookup_server_geo("103.145.10.5", Some(18));
        assert_eq!(bd.country_code, "BD");
        assert_eq!(bd.flag, "🇧🇩");

        let from_url = lookup_server_geo("https://mirror.hetzner.de/ubuntu/24.04.iso", Some(50));
        assert_eq!(from_url.country_code, "DE");
    }
}
