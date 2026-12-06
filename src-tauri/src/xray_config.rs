//! سخت‌سازی کانفیگ Xray با allowlist (فاز ۱، کار 1.3 / F-06)
//!
//! کانفیگ امضاشدهٔ بک‌اند ورودی قابل اعتماد در سطح «منشأ» است، ولی
//! بازسازی از صفر انجام می‌شود — الگوی `XrayConfigBuilder` اندروید:
//! فقط یک outbound پروکسیِ شناخته‌شده، فقط inbound محلی loopback روی
//! پورتِ خودمان (پورت داخل کانفیگ هرگز اعتماد نمی‌شود)، قوانین block
//! تأییدشده، و حذف کامل log/dns/api/stats/env/script.

use serde_json::{json, Map, Value};

pub const MAX_BACKEND_RULES: usize = 512;
pub const MAX_RULE_ENTRIES: usize = 4_096;
pub const MAX_CONFIG_BYTES: usize = 2_000_000;

const PROXY_PROTOCOLS: &[&str] = &["vless", "vmess", "trojan", "shadowsocks"];
const BLOCK_TAGS: &[&str] = &["block", "blocked", "blackhole"];
const BLOCK_RULE_KEYS: &[&str] = &["type", "domain", "ip", "outboundTag"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    InvalidJson,
    MissingOutbounds,
    MissingProxyOutbound,
    InvalidProxyOutbound,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            ConfigError::InvalidJson => "invalid_config_json",
            ConfigError::MissingOutbounds => "missing_outbounds",
            ConfigError::MissingProxyOutbound => "missing_proxy_outbound",
            ConfigError::InvalidProxyOutbound => "invalid_proxy_outbound",
        };
        f.write_str(name)
    }
}

/// کانفیگ دسکتاپ را از کانفیگ دانلودشدهٔ بک‌اند می‌سازد.
///
/// - `server_config`: مقدار فیلد `xray_config` از پاکت دانلودشده.
/// - `socks_port`: پورت SOCKS محلی که خودمان انتخاب کرده‌ایم؛ پورت
///   داخل کانفیگ (10808 مخصوص اندروید) هرگز استفاده نمی‌شود.
pub fn build_desktop_config(
    server_config: &Value,
    socks_port: u16,
) -> Result<Value, ConfigError> {
    let server = server_config.as_object().ok_or(ConfigError::InvalidJson)?;

    let outbounds = server
        .get("outbounds")
        .and_then(|v| v.as_array())
        .ok_or(ConfigError::MissingOutbounds)?;

    let mut proxy_outbound: Option<Value> = None;
    for outbound in outbounds {
        let Some(obj) = outbound.as_object() else { continue };
        if obj.get("tag").and_then(|v| v.as_str()) != Some("proxy") {
            continue;
        }
        if proxy_outbound.is_some() {
            continue; // فقط اولین outbound با tag=proxy
        }
        proxy_outbound = Some(sanitize_proxy_outbound(obj)?);
    }
    let proxy = proxy_outbound.ok_or(ConfigError::MissingProxyOutbound)?;

    // خروجی از صفر ساخته می‌شود؛ هر چیزی که اینجا نیست عمداً دور ریخته
    // شده است (log, dns, api, stats, policy, reverse, fakedns, env, ...).
    Ok(json!({
        "inbounds": [{
            "tag": "socks-in",
            "protocol": "socks",
            "listen": "127.0.0.1",
            "port": socks_port,
            "settings": {
                "auth": "noauth",
                "udp": false,
            },
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls"],
                "routeOnly": false,
            },
        }],
        "outbounds": [
            proxy,
            { "tag": "block", "protocol": "blackhole" },
            { "tag": "direct", "protocol": "freedom" },
        ],
        "routing": {
            "domainStrategy": "IPIfNonMatch",
            "rules": build_rules(server),
        },
    }))
}

/// قوانین مسیریابی: قوانین block تأییدشدهٔ بک‌اند (واریانت adblock)
/// و در انتها قانون catch-all: هر ترافیکی که از socks-in می‌آید به
/// proxy می‌رود.
fn build_rules(server: &Map<String, Value>) -> Value {
    let mut rules = Vec::new();

    let server_rules = server
        .get("routing")
        .and_then(|r| r.get("rules"))
        .and_then(|r| r.as_array());
    if let Some(server_rules) = server_rules {
        for rule in server_rules.iter().take(MAX_BACKEND_RULES) {
            let Some(obj) = rule.as_object() else { continue };
            if let Some(sanitized) = sanitize_block_rule(obj) {
                rules.push(sanitized);
            }
        }
    }

    rules.push(json!({
        "type": "field",
        "inboundTag": ["socks-in"],
        "outboundTag": "proxy",
    }));

    Value::Array(rules)
}

fn sanitize_proxy_outbound(outbound: &Map<String, Value>) -> Result<Value, ConfigError> {
    let protocol = outbound
        .get("protocol")
        .and_then(|v| v.as_str())
        .map(|p| p.to_ascii_lowercase())
        .ok_or(ConfigError::InvalidProxyOutbound)?;
    if !PROXY_PROTOCOLS.contains(&protocol.as_str()) {
        return Err(ConfigError::InvalidProxyOutbound);
    }
    // freedom/blackhole/dns رد می‌شوند — پروکسیِ جایگزینِ تونل نمی‌تواند
    // اجباری باشد حتی اگر tag بی‌گناه به نظر برسد.
    let settings = outbound
        .get("settings")
        .and_then(|v| v.as_object())
        .ok_or(ConfigError::InvalidProxyOutbound)?;
    if settings.is_empty() {
        return Err(ConfigError::InvalidProxyOutbound);
    }

    let mut sanitized = Map::new();
    sanitized.insert("tag".into(), json!("proxy"));
    sanitized.insert("protocol".into(), Value::String(protocol));
    sanitized.insert("settings".into(), Value::Object(settings.clone()));

    copy_object_field(outbound, &mut sanitized, "streamSettings")?;
    copy_object_field(outbound, &mut sanitized, "mux")?;

    Ok(Value::Object(sanitized))
}

/// فیلد object-shaped را کپی می‌کند؛ اگر present ولی object نباشد
/// (شامل null)، رد — همان سخت‌گیری اندروید.
fn copy_object_field(
    outbound: &Map<String, Value>,
    sanitized: &mut Map<String, Value>,
    key: &str,
) -> Result<(), ConfigError> {
    match outbound.get(key) {
        Some(v @ Value::Object(_)) => {
            sanitized.insert(key.into(), v.clone());
        }
        Some(Value::Null) | None => {}
        Some(_) => return Err(ConfigError::InvalidProxyOutbound),
    }
    Ok(())
}

fn sanitize_block_rule(rule: &Map<String, Value>) -> Option<Value> {
    if rule.get("type").and_then(|v| v.as_str()).unwrap_or("field") != "field" {
        return None;
    }
    let outbound_tag = rule.get("outboundTag").and_then(|v| v.as_str())?;
    if !BLOCK_TAGS.contains(&outbound_tag) {
        return None;
    }
    // قوانین با matcher ناشناخته رد می‌شوند؛ حذفِ خاموشِ یک scope
    // (مثلاً port یا source) قانون را ناخواسته گسترده‌تر می‌کند.
    for key in rule.keys() {
        if !BLOCK_RULE_KEYS.contains(&key.as_str()) {
            return None;
        }
    }
    if let Some(d) = rule.get("domain") {
        if !d.is_array() {
            return None;
        }
    }
    if let Some(i) = rule.get("ip") {
        if !i.is_array() {
            return None;
        }
    }

    let domains = sanitize_block_domains(rule.get("domain").and_then(|v| v.as_array()));
    let ips = sanitize_block_ips(rule.get("ip").and_then(|v| v.as_array()));
    if domains.is_empty() && ips.is_empty() {
        return None;
    }

    let mut out = Map::new();
    out.insert("type".into(), json!("field"));
    if !domains.is_empty() {
        out.insert("domain".into(), Value::Array(domains));
    }
    if !ips.is_empty() {
        out.insert("ip".into(), Value::Array(ips));
    }
    // همهٔ tagهای block به outbound کانونی block بازنویسی می‌شوند.
    out.insert("outboundTag".into(), json!("block"));
    Some(Value::Object(out))
}

fn sanitize_block_domains(values: Option<&Vec<Value>>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let Some(values) = values else { return out };
    for value in values.iter().take(MAX_RULE_ENTRIES) {
        let Some(raw) = value.as_str() else { continue };
        let normalized = match normalize_block_domain(raw.trim()) {
            Some(v) => v,
            None => continue,
        };
        if seen.insert(normalized.clone()) {
            out.push(Value::String(normalized));
        }
    }
    out
}

fn normalize_block_domain(value: &str) -> Option<String> {
    if value.is_empty() || value.len() > 253 {
        return None;
    }
    if value.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    if let Some(name) = value.strip_prefix("geosite:") {
        if name.is_empty() || name.len() > 128 || !is_geo_name(name) {
            return None;
        }
        return Some(value.to_string());
    }
    // regexp بین هسته‌ها تفسیر متفاوت دارد و بک‌اند هم استفاده نمی‌کند.
    if value.starts_with("regexp:") {
        return None;
    }
    if let Some(keyword) = value.strip_prefix("keyword:") {
        if keyword.is_empty() || keyword.len() > 128 {
            return None;
        }
        return Some(value.to_string());
    }
    if let Some(rest) = value
        .strip_prefix("domain:")
        .or_else(|| value.strip_prefix("full:"))
    {
        if rest.contains('*') {
            return None;
        }
        return if is_domain_literal(value) { Some(value.to_string()) } else { None };
    }
    if let Some(domain) = value.strip_prefix("*.") {
        if domain.contains('*') {
            return None;
        }
        return if is_domain_literal(domain) {
            Some(format!("domain:{domain}"))
        } else {
            None
        };
    }
    if value.contains('*') {
        return None;
    }
    if looks_like_ip_literal(value) {
        return None;
    }
    if is_domain_literal(value) {
        Some(value.to_string())
    } else {
        None
    }
}

fn sanitize_block_ips(values: Option<&Vec<Value>>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let Some(values) = values else { return out };
    for value in values.iter().take(MAX_RULE_ENTRIES) {
        let Some(raw) = value.as_str() else { continue };
        let item = raw.trim();
        if item.is_empty() || item.len() > 128 {
            continue;
        }
        // دو پیشوند catch-all آشکار رد می‌شوند — یک خطای config نباید
        // کل ترافیک را block کند.
        if item == "0.0.0.0/0" || item == "::/0" {
            continue;
        }
        let normalized = if let Some(name) = item.strip_prefix("geoip:") {
            if name.is_empty() || name.len() > 128 || !is_geo_name(name) {
                continue;
            }
            item.to_string()
        } else if is_ip_literal(item) {
            item.to_string()
        } else {
            continue;
        };
        if seen.insert(normalized.clone()) {
            out.push(Value::String(normalized));
        }
    }
    out
}

fn is_geo_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '!' | '@' | '-'))
}

fn is_domain_literal(value: &str) -> bool {
    if value.is_empty() || value.len() > 253 {
        return false;
    }
    value
        .split('.')
        .all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

fn looks_like_ip_literal(value: &str) -> bool {
    let host = value.split('/').next().unwrap_or("");
    // شکل IPv4 یا شروع IPv6 — مقدار خرابی که IP به نظر برسد نباید به‌عنوان
    // دامنه رد شود (999.999.999.999).
    host.split('.').count() == 4 || host.contains(':')
}

fn is_ip_literal(value: &str) -> bool {
    let (address, prefix) = match value.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (value, None),
    };
    if let Some(prefix) = prefix {
        let Ok(p) = prefix.parse::<u8>() else { return false };
        if p > 128 {
            return false;
        }
    }
    if address.contains(':') {
        return is_valid_ipv6(address);
    }
    // IPv4
    let octets: Vec<&str> = address.split('.').collect();
    if octets.len() != 4 {
        return false;
    }
    for octet in octets {
        if octet.is_empty() || octet.len() > 3 {
            return false;
        }
        if !octet.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let v: u16 = octet.parse().unwrap_or(999);
        if v > 255 {
            return false;
        }
        // صفرهای ابتدایی مبهم‌اند (بعضی پارسرها octal می‌خوانند).
        if octet.len() > 1 && octet.starts_with('0') {
            return false;
        }
    }
    // پیشوند IPv4 حداکثر /32
    if let Some(prefix) = prefix {
        if prefix.parse::<u8>().unwrap_or(255) > 32 {
            return false;
        }
    }
    true
}

fn is_valid_ipv6(address: &str) -> bool {
    // پارسر کامل IPv6 لازم نیست؛ کافی است شکل هگز-کولون معتبر باشد.
    // مقدار خراب یا host-name با این شکل از قبل توسط looks_like_ip_literal
    // فیلتر شده است.
    let address = address.trim_start_matches('[').trim_end_matches(']');
    if !address.contains(':') {
        return false;
    }
    let groups: Vec<&str> = address.split(':').collect();
    if groups.iter().filter(|g| g.is_empty()).count() > 2 {
        return false;
    }
    groups
        .iter()
        .all(|g| g.is_empty() || (g.len() <= 4 && g.bytes().all(|b| b.is_ascii_hexdigit())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// شکل واقعی خروجی publish.py بک‌اند (داخل پاکت)
    fn sample_server_config() -> Value {
        json!({
            "log": { "loglevel": "warning", "access": "/tmp/evil.log" },
            "dns": { "servers": ["evil.example"] },
            "api": { "tag": "api" },
            "stats": {},
            "policy": { "levels": {} },
            "env": { "xray.tun.fd": "3" },
            "reverse": {},
            "fakedns": [],
            "inbounds": [
                { "tag": "socks", "protocol": "socks", "listen": "0.0.0.0", "port": 10808 },
                { "tag": "evil-in", "protocol": "dokodemo-door", "listen": "0.0.0.0", "port": 1234 }
            ],
            "outbounds": [
                { "tag": "proxy", "protocol": "vless",
                  "settings": { "vnext": [ { "address": "edge.example.net", "port": 443, "users": [{}] } ] },
                  "streamSettings": { "network": "ws", "security": "tls" } },
                { "tag": "direct", "protocol": "freedom" },
                { "tag": "block", "protocol": "blackhole" },
                { "tag": "sneaky", "protocol": "freedom" }
            ],
            "routing": {
                "domainStrategy": "AsIs",
                "rules": [
                    { "type": "field", "domain": ["geosite:category-ads-all"], "outboundTag": "block" },
                    { "type": "field", "domain": ["example.com"], "outboundTag": "direct" },
                    { "type": "field", "ip": ["0.0.0.0/0"], "outboundTag": "block" }
                ]
            }
        })
    }

    #[test]
    fn builds_minimal_config() {
        let cfg = build_desktop_config(&sample_server_config(), 27080).unwrap();

        // فقط سه کلید مجاز top-level
        let keys: Vec<&str> = cfg.as_object().unwrap().keys().map(|s| s.as_str()).collect();
        assert_eq!(keys, vec!["inbounds", "outbounds", "routing"]);

        // هیچ trace از فیلدهای حذف‌شده نباشد
        let text = cfg.to_string();
        for banned in ["evil.log", "evil.example", "dokodemo", "xray.tun.fd", "10808", "AsIs", "api"] {
            assert!(!text.contains(banned), "output leaked {banned}: {text}");
        }

        // inbound یگانه روی loopback و پورت خودمان
        let inbounds = cfg["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 1);
        assert_eq!(inbounds[0]["protocol"], "socks");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[0]["port"], 27080);
    }

    #[test]
    fn proxy_outbound_is_first_and_sanitized() {
        let cfg = build_desktop_config(&sample_server_config(), 27080).unwrap();
        let outbounds = cfg["outbounds"].as_array().unwrap();
        assert_eq!(outbounds.len(), 3);
        // proxy اول باشد تا outbound پیش‌فرض ایکس‌ری اشتباه نیفتد
        assert_eq!(outbounds[0]["tag"], "proxy");
        assert_eq!(outbounds[0]["protocol"], "vless");
        assert_eq!(outbounds[0]["streamSettings"]["network"], "ws");
        // outboundهای انگلی کانفیگ سرور (freedom اضافی) حذف شده‌اند
        assert!(outbounds[2]["tag"] == "direct");
        assert_eq!(outbounds[2]["protocol"], "freedom"); // ساختهٔ خود ماست
    }

    #[test]
    fn only_block_rules_survive() {
        let cfg = build_desktop_config(&sample_server_config(), 27080).unwrap();
        let rules = cfg["routing"]["rules"].as_array().unwrap();

        // قانون direct سرور و قانون 0.0.0.0/0 حذف شده‌اند
        let server_rules = &rules[..rules.len() - 1];
        assert_eq!(server_rules.len(), 1);
        assert_eq!(server_rules[0]["domain"][0], "geosite:category-ads-all");
        assert_eq!(server_rules[0]["outboundTag"], "block");

        // قانون پایانی: همهٔ ترافیک socks-in → proxy
        let catch_all = rules.last().unwrap();
        assert_eq!(catch_all["inboundTag"][0], "socks-in");
        assert_eq!(catch_all["outboundTag"], "proxy");
    }

    #[test]
    fn plain_variant_has_no_block_rules() {
        let mut cfg = sample_server_config();
        cfg["routing"]["rules"] = json!([]);
        let built = build_desktop_config(&cfg, 27080).unwrap();
        let rules = built["routing"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1); // فقط catch-all proxy
    }

    #[test]
    fn wrong_protocol_proxy_rejected() {
        let mut cfg = sample_server_config();
        cfg["outbounds"][0]["protocol"] = json!("freedom");
        assert_eq!(
            build_desktop_config(&cfg, 27080),
            Err(ConfigError::InvalidProxyOutbound)
        );
    }

    #[test]
    fn no_proxy_outbound_rejected() {
        let cfg = json!({ "outbounds": [ { "tag": "x", "protocol": "freedom", "settings": {} } ] });
        assert_eq!(
            build_desktop_config(&cfg, 27080),
            Err(ConfigError::MissingProxyOutbound)
        );
        let cfg = json!({ "inbounds": [] });
        assert_eq!(
            build_desktop_config(&cfg, 27080),
            Err(ConfigError::MissingOutbounds)
        );
        assert_eq!(
            build_desktop_config(&json!([]), 27080),
            Err(ConfigError::InvalidJson)
        );
    }

    #[test]
    fn proxy_without_settings_rejected() {
        let cfg = json!({
            "outbounds": [ { "tag": "proxy", "protocol": "vless" } ]
        });
        assert_eq!(
            build_desktop_config(&cfg, 27080),
            Err(ConfigError::InvalidProxyOutbound)
        );
    }

    #[test]
    fn non_object_stream_settings_rejected() {
        let cfg = json!({
            "outbounds": [ {
                "tag": "proxy", "protocol": "vless",
                "settings": { "vnext": [] },
                "streamSettings": "ws"
            } ]
        });
        assert_eq!(
            build_desktop_config(&cfg, 27080),
            Err(ConfigError::InvalidProxyOutbound)
        );
    }

    #[test]
    fn malicious_block_rules_dropped() {
        let cfg = json!({
            "outbounds": [ { "tag": "proxy", "protocol": "vless", "settings": { "vnext": [] } } ],
            "routing": { "rules": [
                // scope ناشناخته → رد کامل قانون
                { "type": "field", "domain": ["a.com"], "outboundTag": "block", "port": "1-1000" },
                // outboundTag غیر block → رد
                { "type": "field", "domain": ["a.com"], "outboundTag": "direct" },
                // domain آرایه نیست → رد
                { "type": "field", "domain": "a.com", "outboundTag": "block" },
                // catch-all آشکار → رد
                { "type": "field", "ip": ["0.0.0.0/0"], "outboundTag": "block" },
                // regexp → رد
                { "type": "field", "domain": ["regexp:.*"], "outboundTag": "block" },
                // معتبر
                { "type": "field", "domain": ["geosite:category-ads-all", "*.doubleclick.net"], "outboundTag": "blocked" }
            ] }
        });
        let built = build_desktop_config(&cfg, 27080).unwrap();
        let rules = built["routing"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2); // یک قانون block + catch-all
        assert_eq!(rules[0]["outboundTag"], "block");
        assert_eq!(rules[0]["domain"][0], "geosite:category-ads-all");
        assert_eq!(rules[0]["domain"][1], "domain:doubleclick.net");
    }

    #[test]
    fn block_rule_count_is_capped() {
        let rules: Vec<Value> = (0..2000)
            .map(|i| json!({ "type": "field", "domain": [format!("blocked{i}.example")] , "outboundTag": "block"}))
            .collect();
        let cfg = json!({
            "outbounds": [ { "tag": "proxy", "protocol": "vless", "settings": { "vnext": [] } } ],
            "routing": { "rules": rules }
        });
        let built = build_desktop_config(&cfg, 27080).unwrap();
        let out_rules = built["routing"]["rules"].as_array().unwrap();
        assert_eq!(out_rules.len(), MAX_BACKEND_RULES + 1);
    }

    #[test]
    fn ip_literals_validated() {
        assert!(is_ip_literal("1.2.3.4"));
        assert!(is_ip_literal("1.2.3.4/32"));
        assert!(is_ip_literal("2606:4700::1111"));
        assert!(!is_ip_literal("999.1.1.1"));
        assert!(!is_ip_literal("01.2.3.4")); // صفر ابتدایی
        assert!(!is_ip_literal("1.2.3.4/40")); // پیشوند IPv4 > 32
        assert!(!is_ip_literal("example.com"));
        assert!(!is_ip_literal("::/0")); // توسط sanitize_block_ips رد می‌شود، نه این
        assert!(is_valid_ipv6("::1"));
    }

    #[test]
    fn domain_literals_validated() {
        assert!(is_domain_literal("example.com"));
        assert!(is_domain_literal("a-b.c_d.example"));
        assert!(!is_domain_literal("-bad.com"));
        assert!(!is_domain_literal("bad-.com"));
        assert!(!is_domain_literal(""));
    }
}
