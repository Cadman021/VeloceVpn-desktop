//! نگاشت `candidates.json` بک‌اند به شکل UI (فاز ۱، کار 1.5)
//!
//! UI انتظار لیست گروه‌بندی‌شدهٔ کشور/شهر را دارد (همان شکلی که API
//! خصوصیِ قدیمی می‌داد)؛ بک‌اند لیست تخت با URI خام می‌دهد. این ماژول
//! نگاشت می‌کند، host/port را از URI بیرون می‌کشد (فقط برای نمایش و
//! پینگ؛ کانفیگ واقعی جداگانه و امضاشده گرفته می‌شود) و کش آفلاین
//! نگه می‌دارد: بدون شبکه، آخرین لیست تأییدشده با برچسب stale.

use crate::net;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const CANDIDATES_PATH: &str = "api/v1/candidates.json";
const CACHE_FILE: &str = "candidates-cache.json";

#[derive(Debug)]
pub struct LocationsPayload {
    pub value: serde_json::Value,
    pub stale: bool,
}

/// اگر خطا رخ داد، متنش باید برای UI قابل نمایش باشد (کد پایدار).
pub fn fetch_locations(data_dir: &Path) -> Result<LocationsPayload, String> {
    match net::fetch_bytes(CANDIDATES_PATH, net::MAX_CANDIDATES_BYTES) {
        Ok(fetched) => {
            let payload = map_candidates(&fetched.bytes)?;
            write_cache(data_dir, &fetched.bytes)?;
            Ok(LocationsPayload {
                value: payload,
                stale: false,
            })
        }
        Err(err) => {
            // آفلاین: آخرین کش تأییدشده، با برچسب stale تا UI هشدار بدهد
            if let Some(payload) = read_cache(data_dir) {
                eprintln!("[locations] using offline cache ({err})");
                return Ok(LocationsPayload {
                    value: payload,
                    stale: true,
                });
            }
            Err(format!("locations_fetch_failed: {err}"))
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn write_cache(data_dir: &Path, candidates_bytes: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("create data dir: {e}"))?;
    let cache = serde_json::json!({
        "fetched_at": now_unix(),
        "candidates": serde_json::from_slice::<serde_json::Value>(candidates_bytes)
            .map_err(|e| format!("cache decode: {e}"))?,
    });
    let tmp = data_dir.join(format!("{CACHE_FILE}.tmp"));
    let path = data_dir.join(CACHE_FILE);
    std::fs::write(&tmp, serde_json::to_vec(&cache).unwrap())
        .map_err(|e| format!("write cache: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("rename cache: {e}"))?;
    Ok(())
}

fn read_cache(data_dir: &Path) -> Option<serde_json::Value> {
    let raw = std::fs::read(data_dir.join(CACHE_FILE)).ok()?;
    let cache: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    map_candidates_value(cache.get("candidates")?).ok()
}

/// بایت‌های خام candidates را اعتبارسنجی و به شکل گروهی UI نگاشت می‌کند.
pub fn map_candidates(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let parsed: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("candidates_decode: {e}"))?;
    map_candidates_value(&parsed)
}

fn map_candidates_value(parsed: &serde_json::Value) -> Result<serde_json::Value, String> {
    let data = parsed
        .get("data")
        .and_then(|d| d.as_array())
        .ok_or("candidates_invalid_data")?;

    // گروه‌بندی به ترتیب الفبای کشور؛ شمارندهٔ شهر برای «City #2»
    let mut countries: Vec<serde_json::Value> = Vec::new();
    let mut city_counter: std::collections::HashMap<(String, String), usize> =
        std::collections::HashMap::new();

    for item in data {
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if !is_valid_config_id(id) {
            continue;
        }
        let config = item.get("config").and_then(|v| v.as_str()).unwrap_or("");
        let (address, port) = parse_uri_host_port(config);
        let protocol = uri_scheme(config);

        let country_code = item
            .get("country_code")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "xx".to_string());
        let country_name = item
            .get("country")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let city = item
            .get("city")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown City")
            .trim()
            .to_string();

        let key = (country_code.clone(), city.clone());
        let count = city_counter.entry(key).or_insert(0);
        *count += 1;
        let display_city = if *count == 1 {
            city.clone()
        } else {
            format!("{city} #{count}")
        };

        let location = serde_json::json!({
            "id": id,
            "city": display_city,
            // پروتکل فقط اسکیم URI است (vless/vmess/trojan/ss) — برای
            // نمایش در UI؛ هیچ بخش محرمانه‌ای از کانفیگ لو نمی‌رود.
            "protocol": protocol,
            "transport": item.get("transport").cloned().unwrap_or(serde_json::Value::Null),
            // address/port فقط برای پینگ و نمایش‌اند؛ اتصال همیشه از
            // کانفیگ امضاشده می‌آید.
            "address": address,
            "port": port,
            "ping": serde_json::Value::Null,
            "unreachable": false,
            "is_custom": item.get("is_custom").and_then(|v| v.as_bool()).unwrap_or(false),
        });

        if let Some(country) = countries
            .iter_mut()
            .find(|c| c["country_code"] == country_code.as_str())
        {
            country["locations"].as_array_mut().unwrap().push(location);
        } else {
            countries.push(serde_json::json!({
                "country_name": country_name,
                "country_code": country_code,
                "locations": [location],
            }));
        }
    }

    countries.sort_by(|a, b| {
        a["country_name"]
            .as_str()
            .unwrap_or("")
            .to_lowercase()
            .cmp(&b["country_name"].as_str().unwrap_or("").to_lowercase())
    });

    Ok(serde_json::json!({
        "countries": countries,
        "count": data.len(),
    }))
}

/// شناسهٔ کانفیگ فقط شکل امن دارد (آینهٔ الگوی اندروید) — جلوی
/// path traversal در آدرس فایل را هم می‌گیرد.
pub fn is_valid_config_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

/// اسکیم URI کانفیگ (نوع پروتکل برای نمایش در UI) — فقط خودِ اسکیم
/// برگردانده می‌شود، نه هیچ بخش دیگری از URI.
fn uri_scheme(uri: &str) -> Option<String> {
    let (scheme, _) = uri.split_once("://")?;
    let scheme = scheme.trim().to_lowercase();
    let valid = !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.');
    valid.then_some(scheme)
}

/// host:port از URI کانفیگ — فقط برای پینگ/نمایش. پارسرهای کامل در
/// سمت کانفیگ امضاشده‌اند؛ اینجا شکست = بدون پینگ (null)، نه خطا.
pub fn parse_uri_host_port(uri: &str) -> (Option<String>, Option<u16>) {
    let (scheme, rest) = match uri.split_once("://") {
        Some(x) => x,
        None => return (None, None),
    };
    match scheme {
        "vmess" => parse_vmess(rest),
        "vless" | "trojan" => parse_userinfo_form(rest),
        "ss" => parse_ss(rest),
        _ => (None, None),
    }
}

/// vless://uuid@host:port?…  |  trojan://pass@host:port/…
fn parse_userinfo_form(rest: &str) -> (Option<String>, Option<u16>) {
    let hostport = rest.split(['?', '/', '#']).next().unwrap_or("");
    let hostport = hostport.rsplit_once('@').map(|(_, h)| h).unwrap_or(hostport);
    split_host_port(hostport)
}

/// ss:// — رایج‌ترین شکل‌ها: base64(method:pass)@host:port یا
/// base64(method:pass@host:port). اگر نشد، بدون پینگ رد می‌شود.
fn parse_ss(rest: &str) -> (Option<String>, Option<u16>) {
    let main = rest.split(['?', '/', '#']).next().unwrap_or("");
    if let Some((_, hostport)) = main.rsplit_once('@') {
        return split_host_port(hostport);
    }
    // کل رشته base64 است: decode و از داخلش userinfo form را پیدا کن
    use base64::Engine as _;
    let cleaned = main.trim_end_matches('=');
    let padded = match cleaned.len() % 4 {
        2 => format!("{cleaned}=="),
        3 => format!("{cleaned}="),
        _ => cleaned.to_string(),
    };
    if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(&padded) {
        if let Ok(text) = String::from_utf8(decoded) {
            // داخلش: method:pass@host:port
            if let Some((_, hostport)) = text.rsplit_once('@') {
                return split_host_port(hostport.split(['?', '/']).next().unwrap_or(""));
            }
        }
    }
    (None, None)
}

/// vmess://base64({"add": host, "port": "443", ...})
fn parse_vmess(rest: &str) -> (Option<String>, Option<u16>) {
    use base64::Engine as _;
    let main = rest.split(['?', '#']).next().unwrap_or("");
    let cleaned = main.trim_end_matches('=');
    let padded = match cleaned.len() % 4 {
        2 => format!("{cleaned}=="),
        3 => format!("{cleaned}="),
        _ => cleaned.to_string(),
    };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(&padded) else {
        return (None, None);
    };
    let Ok(obj) = serde_json::from_slice::<serde_json::Value>(&decoded) else {
        return (None, None);
    };
    let add = obj.get("add").and_then(|v| v.as_str()).map(String::from);
    let port = match obj.get("port") {
        Some(serde_json::Value::String(p)) => p.parse().ok(),
        Some(serde_json::Value::Number(n)) => n.as_u64().and_then(|p| u16::try_from(p).ok()),
        _ => None,
    };
    (add, port)
}

/// «[::1]:443» یا «host:443» یا «host»
fn split_host_port(hostport: &str) -> (Option<String>, Option<u16>) {
    split_host_port_opt(hostport).unwrap_or((None, None))
}

fn split_host_port_opt(hostport: &str) -> Option<(Option<String>, Option<u16>)> {
    if let Some(rest) = hostport.strip_prefix('[') {
        // IPv6 literal
        let end = rest.find(']')?;
        let host = &rest[..end];
        let port = rest[end + 1..].strip_prefix(':').and_then(|p| p.parse().ok());
        return Some((Some(host.to_string()), port));
    }
    match hostport.rsplit_once(':') {
        Some((host, port)) => {
            let port: u16 = port.parse().ok()?;
            if host.is_empty() {
                Some((None, Some(port)))
            } else {
                Some((Some(host.to_string()), Some(port)))
            }
        }
        None => {
            if hostport.is_empty() {
                None
            } else {
                Some((Some(hostport.to_string()), None))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use serde_json::{json, Value};

    fn candidates_bytes(data: Value) -> Vec<u8> {
        serde_json::json!({ "status": "success", "count": 2, "data": data })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn maps_flat_candidates_to_grouped_countries() {
        let bytes = candidates_bytes(json!([
            { "id": "aaa", "config": "vless://u@edge1.example.net:443?security=tls",
              "country": "Germany", "country_code": "DE", "city": "Frankfurt", "transport": "ws" },
            { "id": "bbb", "config": "vless://u@edge2.example.net:443",
              "country": "germany", "country_code": "de", "city": "Berlin", "transport": "ws" }
        ]));
        let payload = map_candidates(&bytes).unwrap();
        assert_eq!(payload["count"], 2);
        let countries = payload["countries"].as_array().unwrap();
        assert_eq!(countries.len(), 1); // de/DE یکجا
        let locs = countries[0]["locations"].as_array().unwrap();
        assert_eq!(locs.len(), 2);
        assert_eq!(locs[0]["address"], "edge1.example.net");
        assert_eq!(locs[0]["port"], 443);
        assert_eq!(locs[0]["protocol"], "vless");
        assert_eq!(countries[0]["country_name"], "Germany");
    }

    #[test]
    fn protocol_comes_from_uri_scheme() {
        let bytes = candidates_bytes(json!([
            { "id": "a1", "config": "vmess://e30=", "country": "X", "country_code": "xx", "city": "A" },
            { "id": "a2", "config": "trojan://p@b.example:443", "country": "X", "country_code": "xx", "city": "B" },
            { "id": "a3", "config": "ss://c.example:8388", "country": "X", "country_code": "xx", "city": "C" },
            { "id": "a4", "config": "no-scheme", "country": "X", "country_code": "xx", "city": "D" }
        ]));
        let payload = map_candidates(&bytes).unwrap();
        let locs = payload["countries"][0]["locations"].as_array().unwrap();
        assert_eq!(locs[0]["protocol"], "vmess");
        assert_eq!(locs[1]["protocol"], "trojan");
        assert_eq!(locs[2]["protocol"], "ss");
        assert_eq!(locs[3]["protocol"], serde_json::Value::Null);
    }

    #[test]
    fn empty_country_code_normalizes_to_xx() {
        let bytes = candidates_bytes(json!([
            { "id": "aaa", "config": "vless://u@a.example:443", "country": "Nowhere",
              "country_code": "", "city": "Somewhere" },
            { "id": "bbb", "config": "vless://u@b.example:443", "country": "Nowhere",
              "country_code": "  ", "city": "Elsewhere" }
        ]));
        let payload = map_candidates(&bytes).unwrap();
        let countries = payload["countries"].as_array().unwrap();
        assert_eq!(countries.len(), 1, "both empty codes group together");
        assert_eq!(countries[0]["country_code"], "xx");
    }

    #[test]
    fn duplicate_city_gets_numbered_suffix() {
        let bytes = candidates_bytes(json!([
            { "id": "aaa", "config": "vless://u@a.example:443", "country": "Germany",
              "country_code": "de", "city": "Frankfurt" },
            { "id": "bbb", "config": "vless://u@b.example:443", "country": "Germany",
              "country_code": "de", "city": "Frankfurt" }
        ]));
        let payload = map_candidates(&bytes).unwrap();
        let locs = payload["countries"][0]["locations"].as_array().unwrap();
        assert_eq!(locs[0]["city"], "Frankfurt");
        assert_eq!(locs[1]["city"], "Frankfurt #2");
    }

    #[test]
    fn invalid_ids_are_dropped() {
        let bytes = candidates_bytes(json!([
            { "id": "../evil", "config": "vless://u@a.example:443", "country": "X", "country_code": "xx", "city": "Y" },
            { "id": "ok_id.1", "config": "vless://u@a.example:443", "country": "X", "country_code": "xx", "city": "Y" }
        ]));
        let payload = map_candidates(&bytes).unwrap();
        assert_eq!(payload["count"], 2); // raw count
        let locs = payload["countries"][0]["locations"].as_array().unwrap();
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0]["id"], "ok_id.1");
    }

    #[test]
    fn config_id_validation() {
        assert!(is_valid_config_id("abc123"));
        assert!(is_valid_config_id("Aa_09.-"));
        assert!(!is_valid_config_id(""));
        assert!(!is_valid_config_id("../evil"));
        assert!(!is_valid_config_id("with space"));
        assert!(!is_valid_config_id(&"x".repeat(65)));
    }

    #[test]
    fn parses_host_port_from_uris() {
        let (h, p) = parse_uri_host_port("vless://uuid@edge.example.net:443?security=tls");
        assert_eq!((h.as_deref(), p), (Some("edge.example.net"), Some(443)));

        let (h, p) = parse_uri_host_port("trojan://pass@1.2.3.4:8443");
        assert_eq!((h.as_deref(), p), (Some("1.2.3.4"), Some(8443)));

        let (h, p) = parse_uri_host_port("vless://uuid@[2606:4700::1111]:443?type=ws");
        assert_eq!((h.as_deref(), p), (Some("2606:4700::1111"), Some(443)));

        let vmess = format!(
            "vmess://{}",
            base64::engine::general_purpose::STANDARD
                .encode(br#"{"add":"vm.example.net","port":"8443","id":"x"}"#)
        );        let (h, p) = parse_uri_host_port(&vmess);
        assert_eq!((h.as_deref(), p), (Some("vm.example.net"), Some(8443)));

        let ss_userinfo = "ss://YWVzLTI1Ni1nY206cGFzcw==@5.6.7.8:8388#name";
        let (h, p) = parse_uri_host_port(ss_userinfo);
        assert_eq!((h.as_deref(), p), (Some("5.6.7.8"), Some(8388)));
    }

    #[test]
    fn garbage_uri_yields_nulls_not_errors() {
        let (h, p) = parse_uri_host_port("not a uri");
        assert_eq!(h, None);
        assert_eq!(p, None);
        let (h, p) = parse_uri_host_port("vmess://!!!not-base64!!!");
        assert_eq!(h, None);
        assert_eq!(p, None);
    }
}
