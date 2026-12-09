//! Veloce native messaging host (فاز ۱، کار 1.7 / F-08)
//!
//! جایگزین native host قدیمی که سورسش بیرون از مخزن بود و فقط واسط
//! HTTPِ بک‌اند پایتون بود. نسخهٔ جدید همان کار دسکتاپ را انجام می‌دهد:
//! fetch استاتیک + verify امضا + اجرای xray — بدون HTTP محلی، بدون
//! توکن، بدون پورت ۸۰۰۰. همهٔ هستهٔ واقعی از `veloce_vpn` می‌آید تا
//! دو کلاینت یک مدل اعتماد داشته باشند.
//!
//! پروتکل: native messaging کروم — روی stdio، هر پیام با پیشوند طول
//! ۴ بایتی (native byte order) و بدنهٔ UTF-8 JSON.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use veloce_vpn::{locations, net, signing, speed, xray, xray_config};

/// وضعیت اتصال — مثل VpnState در اپ دسکتاپ
struct HostState {
    xray: Mutex<Option<xray::XrayHandle>>,
    config_id: Mutex<Option<String>>,
    adblock: std::sync::atomic::AtomicBool,
}

static STATE: std::sync::OnceLock<HostState> = std::sync::OnceLock::new();

fn state() -> &'static HostState {
    STATE.get_or_init(|| HostState {
        xray: Mutex::new(None),
        config_id: Mutex::new(None),
        adblock: std::sync::atomic::AtomicBool::new(false),
    })
}

fn main() {
    let stdin = std::io::stdin();
    let mut reader = stdin.lock();
    loop {
        // خروج تمیز وقتی کانال بسته شد (مرورگر خاموش شد)
        let Some(message) = read_message(&mut reader) else {
            break;
        };
        let response = handle_message(&message);
        if write_message(&response).is_err() {
            break;
        }
    }
    // مرورگر رفت؛ xray یتیم نماند
    shutdown_xray();
}

fn read_message(reader: &mut impl Read) -> Option<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).ok()?;
    let len = u32::from_ne_bytes(len_buf) as usize;
    // سقف منطقی برای ورودی — native messaging خودش ۱MB سقف دارد
    if len == 0 || len > 1_000_000 {
        return None;
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).ok()?;
    Some(body)
}

fn write_message(body: &[u8]) -> std::io::Result<()> {
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    writer.write_all(&(body.len() as u32).to_ne_bytes())?;
    writer.write_all(body)?;
    writer.flush()
}

fn handle_message(raw: &[u8]) -> Vec<u8> {
    let response = handle_inner(raw).unwrap_or_else(|e| {
        serde_json::json!({ "ok": false, "error": e })
    });
    serde_json::to_vec(&response).unwrap_or_else(|_| {
        serde_json::json!({ "ok": false, "error": "internal" }).to_string().into_bytes()
    })
}

fn handle_inner(raw: &[u8]) -> Result<serde_json::Value, String> {
    let msg: serde_json::Value =
        serde_json::from_slice(raw).map_err(|_| "bad_request".to_string())?;
    let action = msg
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing_action".to_string())?;

    match action {
        "GET_LOCATIONS" => {
            let payload = locations::fetch_locations(&data_dir()?)?;
            let mut value = payload.value;
            value["stale"] = serde_json::json!(payload.stale);
            Ok(serde_json::json!({ "ok": true, "data": value }))
        }
        "CONNECT" => {
            let config_id = msg
                .get("configId")
                .and_then(|v| v.as_str())
                .ok_or("invalid_config_id")?;
            let adblock = msg.get("adblock").and_then(|v| v.as_bool()).unwrap_or(false);
            let result = connect_blocking(config_id, adblock)?;
            Ok(serde_json::json!({ "ok": true, "data": result }))
        }
        "DISCONNECT" => {
            shutdown_xray();
            Ok(serde_json::json!({ "ok": true, "data": {} }))
        }
        "STATUS" => {
            let running = state()
                .xray
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false);
            let adblock = state()
                .adblock
                .load(std::sync::atomic::Ordering::SeqCst);
            let config_id = state().config_id.lock().ok().and_then(|g| g.clone());
            let port = state()
                .xray
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|h| h.port()));
            Ok(serde_json::json!({
                "ok": true,
                "data": { "running": running, "config_id": config_id, "adblock": adblock, "port": port }
            }))
        }
        "PING" => {
            let host = msg.get("host").and_then(|v| v.as_str()).unwrap_or("");
            let port = msg.get("port").and_then(|v| v.as_u64()).unwrap_or(443) as u16;
            let ping = measure_tcp_ping(host, port)?;
            Ok(serde_json::json!({ "ok": true, "data": { "ping": ping } }))
        }
        "SPEED" => {
            let port = state()
                .xray
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|h| h.port()));
            let (download_bps, upload_bps) = match port {
                Some(p) => (
                    speed::measure_download_bps(p, 2_000_000).ok(),
                    speed::measure_upload_bps(p, 2_000_000).ok(),
                ),
                None => (None, None),
            };
            Ok(serde_json::json!({
                "ok": true,
                "data": { "download_bps": download_bps, "upload_bps": upload_bps }
            }))
        }
        other => Err(format!("unknown_action:{other}")),
    }
}

fn connect_blocking(config_id: &str, want_adblock: bool) -> Result<serde_json::Value, String> {
    if !locations::is_valid_config_id(config_id) {
        return Err("invalid_config_id".into());
    }
    let data_dir = data_dir()?;

    // اتصال قبلی را ببند
    shutdown_xray();

    let (config_bytes, sig_bytes, adblock_used) = fetch_signed_config(config_id, want_adblock)?;
    signing::verify_config_signature(&config_bytes, &sig_bytes)
        .map_err(|e| format!("config_signature_invalid: {e}"))?;
    let envelope: serde_json::Value = serde_json::from_slice(&config_bytes)
        .map_err(|_| "config_invalid_json".to_string())?;
    if envelope.get("status").and_then(|v| v.as_str()) != Some("success") {
        return Err("config_invalid_json".into());
    }
    let server_config = envelope
        .get("xray_config")
        .cloned()
        .ok_or("config_invalid_json")?;

    let port = xray::find_free_port(xray::PREFERRED_SOCKS_PORT);
    let hardened = xray_config::build_desktop_config(&server_config, port)
        .map_err(|e| format!("config_hardening_failed: {e}"))?;

    let (xray_exe, asset_dir) = exe_relative_paths()?;
    let handle = xray::start(&xray_exe, &asset_dir, &hardened, &data_dir, port)
        .map_err(|e| format!("xray_start_failed: {e}"))?;

    let socks_port = handle.port();
    if let Ok(mut guard) = state().xray.lock() {
        *guard = Some(handle);
    }
    if let Ok(mut id) = state().config_id.lock() {
        *id = Some(config_id.to_string());
    }
    state()
        .adblock
        .store(adblock_used, std::sync::atomic::Ordering::SeqCst);

    Ok(serde_json::json!({ "port": socks_port, "adblock_used": adblock_used }))
}

fn fetch_signed_config(
    config_id: &str,
    want_adblock: bool,
) -> Result<(Vec<u8>, Vec<u8>, bool), String> {
    let path = |suffix: &str| format!("api/v1/xray/{config_id}{suffix}.json");
    if want_adblock {
        match fetch_pair(&path(".adblock")) {
            Ok(triple) => return Ok(triple),
            Err(net::FetchError::NotFound { .. }) => {
                eprintln!("[connect] adblock variant missing for {config_id}; falling back");
            }
            Err(e) => return Err(format!("config_fetch_failed: {e}")),
        }
    }
    let (config_bytes, sig_bytes, _) = fetch_pair(&path("")).map_err(|e| match e {
        net::FetchError::NotFound { .. } => "config_not_found".to_string(),
        other => format!("config_fetch_failed: {other}"),
    })?;
    Ok((config_bytes, sig_bytes, false))
}

fn fetch_pair(path: &str) -> Result<(Vec<u8>, Vec<u8>, bool), net::FetchError> {
    let cfg = net::fetch_bytes(path, net::MAX_CONFIG_BYTES)?;
    let sig = net::fetch_bytes(&format!("{path}.sig"), net::MAX_SIGNATURE_BYTES).map_err(|e| {
        match e {
            // کانفیگ هست ولی امضا نیست = fail closed (آینهٔ اندروید)
            e @ net::FetchError::NotFound { .. } => net::FetchError::Network {
                origin: format!("{e}"),
                detail: "signature_missing".into(),
            },
            other => other,
        }
    })?;
    Ok((cfg.bytes, sig.bytes, true))
}

/// xray.exe و geodata کنار خود native host زندگی می‌کنند (هر دو در
/// `binaries/` پوشهٔ نصب اپ دسکتاپ قرار دارند).
fn exe_relative_paths() -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "no exe dir".to_string())?
        .to_path_buf();
    let xray_name = if cfg!(windows) { "xray.exe" } else { "xray" };
    Ok((dir.join(xray_name), dir.clone()))
}

/// همان دایرکتوری‌ای که اپ دسکتاپ استفاده می‌کند — کش مشترک
fn data_dir() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|a| PathBuf::from(a).join("com.veloce.vpn"))
            .ok_or_else(|| "no APPDATA".to_string())
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".config").join("com.veloce.vpn"))
            .ok_or_else(|| "no HOME".to_string())
    }
}

fn shutdown_xray() {
    if let Ok(mut guard) = state().xray.lock() {
        if let Some(mut handle) = guard.take() {
            handle.shutdown();
        }
    }
    if let Ok(mut id) = state().config_id.lock() {
        *id = None;
    }
    state()
        .adblock
        .store(false, std::sync::atomic::Ordering::SeqCst);
}

fn measure_tcp_ping(host: &str, port: u16) -> Result<u64, String> {
    use std::net::ToSocketAddrs;
    use std::time::Instant;
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "resolve_failed".to_string())?;
    let start = Instant::now();
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(2000))
        .map(|_| start.elapsed().as_millis() as u64)
        .map_err(|e| e.to_string())
}
