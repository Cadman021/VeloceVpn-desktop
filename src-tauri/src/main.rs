#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    CustomMenuItem, Manager, SystemTray, SystemTrayEvent, SystemTrayMenu, SystemTrayMenuItem,
};

#[cfg(target_os = "windows")]
mod win_proxy {
    use winreg::enums::*;
    use winreg::RegKey;

    const SETTINGS_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    pub fn enable(port: u16, bypass_list: &[String]) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let settings = hkcu
            .open_subkey_with_flags(SETTINGS_PATH, KEY_WRITE)
            .map_err(|e| format!("failed to open registry key: {e}"))?;

        settings
            .set_value("ProxyEnable", &1u32)
            .map_err(|e| e.to_string())?;
        settings
            .set_value("ProxyServer", &format!("127.0.0.1:{port}"))
            .map_err(|e| e.to_string())?;

        let mut bypass = vec![
            "localhost".to_string(),
            "127.0.0.1".to_string(),
            "<local>".to_string(),
        ];
        bypass.extend(bypass_list.iter().cloned());
        settings
            .set_value("ProxyOverride", &bypass.join(";"))
            .map_err(|e| e.to_string())?;

        notify_system();
        Ok(())
    }

    pub fn disable() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let settings = hkcu
            .open_subkey_with_flags(SETTINGS_PATH, KEY_WRITE)
            .map_err(|e| format!("failed to open registry key: {e}"))?;
        settings
            .set_value("ProxyEnable", &0u32)
            .map_err(|e| e.to_string())?;
        notify_system();
        Ok(())
    }

    pub fn is_active() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(settings) = hkcu.open_subkey(SETTINGS_PATH) {
            if let Ok(val) = settings.get_value::<u32, _>("ProxyEnable") {
                return val == 1;
            }
        }
        false
    }

    pub fn proxy_server() -> Option<String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey(SETTINGS_PATH)
            .ok()?
            .get_value::<String, _>("ProxyServer")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// فقط پورتِ جفت‌شده با «127.0.0.1:port» را برمی‌گرداند؛ شکل‌های دیگر
    /// (مثل «http=…;https=…» یا پروکسیِ روی شبکه) به ما ربطی ندارند.
    pub fn loopback_proxy_port() -> Option<u16> {
        let server = proxy_server()?;
        let (host, port) = server.rsplit_once(':')?;
        if !host.eq_ignore_ascii_case("127.0.0.1") && host != "localhost" {
            return None;
        }
        port.parse().ok()
    }

    // بعد از تغییر رجیستری، ویندوز رو مجبور می‌کنیم فوراً reload کنه؛
    // وگرنه بعضی پردازه‌ها تا ری‌استارت متوجه تغییر پروکسی نمیشن.
    fn notify_system() {
        use std::ptr::null_mut;
        use winapi::um::wininet::{
            InternetSetOptionA, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
        };
        unsafe {
            InternetSetOptionA(null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, null_mut(), 0);
            InternetSetOptionA(null_mut(), INTERNET_OPTION_REFRESH, null_mut(), 0);
        }
    }
}

#[cfg(target_os = "windows")]
mod win_autostart {
    use winreg::enums::*;
    use winreg::RegKey;

    const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APP_NAME: &str = "VeloceVPN";

    pub fn set_autostart(enable: bool) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let run_key = hkcu
            .open_subkey_with_flags(RUN_KEY_PATH, KEY_WRITE)
            .map_err(|e| format!("failed to open registry key: {e}"))?;

        if enable {
            let current_exe = std::env::current_exe()
                .map_err(|e| format!("failed to get current exe path: {e}"))?;
            run_key
                .set_value(APP_NAME, &current_exe.to_string_lossy().as_ref())
                .map_err(|e| e.to_string())?;
        } else {
            let _ = run_key.delete_value(APP_NAME);
        }
        Ok(())
    }

    pub fn is_autostart_enabled() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(run_key) = hkcu.open_subkey(RUN_KEY_PATH) {
            return run_key.get_value::<String, _>(APP_NAME).is_ok();
        }
        false
    }
}

#[tauri::command]
fn set_autostart(enable: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_autostart::set_autostart(enable)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enable;
        Ok(())
    }
}

#[tauri::command]
fn get_autostart_state() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_autostart::is_autostart_enabled()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[tauri::command]
fn enable_system_proxy(port: u16, bypass_list: Vec<String>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_proxy::enable(port, &bypass_list)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (port, bypass_list);
        Err("این پلتفرم هنوز پشتیبانی نمیشه (فقط ویندوز فعلاً پیاده‌سازی شده)".into())
    }
}

#[tauri::command]
fn disable_system_proxy() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_proxy::disable()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

#[tauri::command]
fn get_system_proxy_state() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_proxy::is_active()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

/// فلگ یک‌بارمصرف: اگر در استارتاپ پروکسیِ یتیم پاک شد، اینجا true می‌شود
/// تا UI یک بار به کاربر هشدار بدهد.
struct StartupProxyRepair(AtomicBool);

/// (فاز ۰ / F-04) اگر اپ با kill -9 یا کرش تمام شده باشد، رجیستری پروکسی
/// سیستم روی یک پورتِ مرده باقی می‌ماند و کل ویندوز عملاً بی‌اینترنت می‌شود.
/// در استارتاپ: اگر پروکسیِ loopback روشن است ولی هیچ‌کس روی آن پورت سرو
/// نمی‌دهد، آن را خاموش می‌کنیم و true برمی‌گردانیم. اگر پورت زنده است
/// (مثلاً پروکسیِ خودِ کاربر)، دست نمی‌زنیم.
fn repair_orphan_proxy() -> bool {
    #[cfg(target_os = "windows")]
    {
        if !win_proxy::is_active() {
            return false;
        }
        let Some(port) = win_proxy::loopback_proxy_port() else {
            return false; // شکل دیگری از ProxyServer؛ مال ما نیست
        };
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let dead = std::net::TcpStream::connect_timeout(
            &addr,
            std::time::Duration::from_millis(1500),
        )
        .is_err();
        if dead {
            let _ = win_proxy::disable();
            eprintln!(
                "[startup] orphan system proxy on 127.0.0.1:{port} pointed at a dead socket — disabled"
            );
            true
        } else {
            false
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[tauri::command]
fn take_startup_repair(state: tauri::State<StartupProxyRepair>) -> bool {
    state.0.swap(false, Ordering::SeqCst)
}

#[tauri::command]
fn register_native_host(app_handle: tauri::AppHandle, extension_id: String) -> Result<(), String> {
    // ثبت native messaging در رجیستری ویندوز است؛ روی پلتفرم‌های دیگر
    // این تابع خطای واضح «پشتیبانی نمی‌شود» می‌دهد (بیلد لینوکس CI دقیقاً
    // سر همین useهای بدون گاردِ winreg می‌خوابید).
    #[cfg(target_os = "windows")]
    {
    use winreg::enums::*;
    use winreg::RegKey;
    use std::fs;

    let resource_dir = app_handle
        .path_resolver()
        .resource_dir()
        .ok_or("no resource dir")?;
    let host_exe = resource_dir.join("binaries").join("veloce-native-host.exe");

    // ID افزونه دیگر hard-code نیست: نسخه‌ی سورس‌باز با کلیدِ محلیِ هر
    // نصب بیلد می‌شود، پس ID هم متفاوت است. فرانت‌اند ID واقعی خودش را
    // (chrome.runtime.id در افزونه، .extension-id در بیلد) می‌فرستد.
    if extension_id.len() != 32
        || !extension_id.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err(format!("invalid extension id: {extension_id}"));
    }
    let allowed_origin = format!("chrome-extension://{extension_id}/");

    // resource_dir تائوری روی ویندوز با پیشوند verbatim (\\?\) برمی‌گردد؛
    // کروم چنین مسیری را در مانیفست قبول نمی‌کند و هاست لانچ نمی‌شود
    // («Error when communicating with the native messaging host»).
    let raw = host_exe.to_string_lossy().into_owned();
    let host_path = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw
    };
    if !std::path::Path::new(&host_path).exists() {
        return Err(format!("native host missing at {host_path}"));
    }

    let app_data_dir = app_handle
        .path_resolver()
        .app_data_dir()
        .ok_or("no app data dir")?;
    fs::create_dir_all(&app_data_dir).map_err(|e| e.to_string())?;
    let manifest_path = app_data_dir.join("veloce-native-host-manifest.json");

    let manifest = serde_json::json!({
        "name": "com.veloce.vpn",
        "description": "Veloce VPN native connector",
        "path": host_path,
        "type": "stdio",
        "allowed_origins": [allowed_origin]
    });
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest).unwrap())
        .map_err(|e| e.to_string())?;

    for browser_key in [
        r"Software\Google\Chrome\NativeMessagingHosts\com.veloce.vpn",
        r"Software\Microsoft\Edge\NativeMessagingHosts\com.veloce.vpn",
    ] {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(browser_key).map_err(|e| e.to_string())?;
        key.set_value("", &manifest_path.to_string_lossy().to_string())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = &app_handle;
        let _ = &extension_id;
        Err("native host registration is only supported on Windows".to_string())
    }
}
#[tauri::command]
fn set_tray_connected(app_handle: tauri::AppHandle, connected: bool) {
    let name = if connected {
        "icons/tray-on.png"
    } else {
        "icons/tray-off.png"
    };
    // مسیر نسبی ("icons/...") فقط وقتی CWD روی src-tauri باشه (tauri dev)
    // جواب میده؛ در نسخه نصبی باید مسیر مطلق resource حل بشه.
    let icon_path = app_handle
        .path_resolver()
        .resolve_resource(name)
        .unwrap_or_else(|| std::path::PathBuf::from(name));
    let icon = tauri::Icon::File(icon_path);
    let _ = app_handle.tray_handle().set_icon(icon);
}

use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[tauri::command]
async fn measure_ping(host: String, port: u16) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let addr_str = format!("{}:{}", host, port);
        
        let socket_addr = addr_str
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or_else(|| "Could not resolve host".to_string())?;

        let start = Instant::now();
        let timeout = Duration::from_millis(2000);

        match TcpStream::connect_timeout(&socket_addr, timeout) {
            Ok(_) => {
                let duration = start.elapsed();
                Ok(duration.as_millis() as u64)
            }
            Err(e) => Err(e.to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── هستهٔ استاتیک (فاز ۱) ────────────────────────────────────────────────
// دیگر sidecar پایتون، پورت 8000 و توکن Bearer وجود ندارند. داده از
// فایل‌های استاتیک امضاشدهٔ بک‌اند می‌آید و xray مستقیم توسط همین
// پردازه اجرا می‌شود (ADR-001 رودمپ).
use veloce_vpn::{locations, net, signing, speed, xray, xray_config};

/// وضعیت اتصال جاری: هندل xray و متادیتا برای health-check و UI
struct VpnState {
    xray: std::sync::Mutex<Option<xray::XrayHandle>>,
    config_id: std::sync::Mutex<Option<String>>,
    adblock: AtomicBool,
}

fn app_data_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    app.path_resolver()
        .app_data_dir()
        .ok_or_else(|| "no app data dir".to_string())
}

fn xray_paths(app: &tauri::AppHandle) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let res = app
        .path_resolver()
        .resource_dir()
        .ok_or_else(|| "no resource dir".to_string())?;
    let exe_name = if cfg!(windows) { "xray.exe" } else { "xray" };
    Ok((res.join("binaries").join(exe_name), res.join("binaries")))
}

#[tauri::command]
async fn fetch_locations(app_handle: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let data_dir = app_data_dir(&app_handle)?;
    tauri::async_runtime::spawn_blocking(move || {
        locations::fetch_locations(&data_dir).map(|mut payload| {
            payload.value["stale"] = serde_json::json!(payload.stale);
            payload.value
        })
    })
    .await
    .map_err(|e| format!("join: {e}"))?
}

#[derive(serde::Serialize)]
struct ConnectResult {
    port: u16,
    adblock_used: bool,
}

/// دانلود کانفیگ + پاکت امضا. برمی‌گرداند: (کانفیگ، امضا، adblock واقعاً استفاده شد)
fn fetch_signed_config(
    config_id: &str,
    want_adblock: bool,
) -> Result<(Vec<u8>, Vec<u8>, bool), String> {
    let path = |suffix: &str| format!("api/v1/xray/{config_id}{suffix}.json");

    if want_adblock {
        match fetch_config_pair(&path(".adblock")) {
            // واریانت adblock واقعاً استفاده شد
            Ok((config_bytes, sig_bytes)) => return Ok((config_bytes, sig_bytes, true)),
            Err(net::FetchError::NotFound { .. }) => {
                // واریانت adblock برای این سرور منتشر نشده — fallback
                eprintln!("[connect] adblock variant missing for {config_id}; falling back");
            }
            Err(e) => return Err(format!("config_fetch_failed: {e}")),
        }
    }
    // کانفیگ ساده — adblock عملاً استفاده نشد (حتی اگر کاربر آن را
    // روشن کرده بود ولی واریانت وجود نداشت).
    let (config_bytes, sig_bytes) =
        fetch_config_pair(&path("")).map_err(|e| match e {
            net::FetchError::NotFound { .. } => "config_not_found".to_string(),
            other => format!("config_fetch_failed: {other}"),
        })?;
    Ok((config_bytes, sig_bytes, false))
}

/// فقط بایت‌های کانفیگ و امضا؛ اینکه واریانت adblock بود یا نه را
/// caller تصمیم می‌گیرد (نگاه کنید به fetch_signed_config).
fn fetch_config_pair(path: &str) -> Result<(Vec<u8>, Vec<u8>), net::FetchError> {
    let cfg = net::fetch_bytes(path, net::MAX_CONFIG_BYTES)?;
    let sig = net::fetch_bytes(&format!("{path}.sig"), net::MAX_SIGNATURE_BYTES)
        .map_err(|e| match e {
            // کانفیگ هست ولی امضا نیست = fail closed (آینهٔ اندروید)
            e @ net::FetchError::NotFound { .. } => net::FetchError::Network {
                origin: format!("{e}"),
                detail: "signature_missing".into(),
            },
            other => other,
        })?;
    Ok((cfg.bytes, sig.bytes))
}

#[tauri::command]
async fn connect_to_server(
    app_handle: tauri::AppHandle,
    config_id: String,
    adblock: bool,
) -> Result<ConnectResult, String> {
    if !locations::is_valid_config_id(&config_id) {
        return Err("invalid_config_id".into());
    }
    let data_dir = app_data_dir(&app_handle)?;
    let (xray_exe, asset_dir) = xray_paths(&app_handle)?;

    // اتصال قبلی را قبل از شروع جدید ببند (سوییچ لوکیشن)
    let state = app_handle.state::<VpnState>();
    if let Ok(mut guard) = state.xray.lock() {
        if let Some(mut old) = guard.take() {
            old.shutdown();
        }
    }

    let result = tauri::async_runtime::spawn_blocking(move || {
        connect_blocking(&data_dir, &xray_exe, &asset_dir, &config_id, adblock)
    })
    .await
    .map_err(|e| format!("join: {e}"))?;

    match result {
        Ok((handle, config_id, adblock_used)) => {
            let port = handle.port();
            if let Ok(mut guard) = state.xray.lock() {
                *guard = Some(handle);
            }
            if let Ok(mut id) = state.config_id.lock() {
                *id = Some(config_id);
            }
            state.adblock.store(adblock_used, std::sync::atomic::Ordering::SeqCst);
            Ok(ConnectResult {
                port,
                adblock_used,
            })
        }
        Err(e) => Err(e),
    }
}

fn connect_blocking(
    data_dir: &std::path::Path,
    xray_exe: &std::path::Path,
    asset_dir: &std::path::Path,
    config_id: &str,
    want_adblock: bool,
) -> Result<(xray::XrayHandle, String, bool), String> {
    // ۱) دانلود کانفیگ و امضا (اگر واریانت adblock نبود، fallback)
    let (config_bytes, sig_bytes, adblock_used) =
        fetch_signed_config(config_id, want_adblock)?;

    // ۲) verify امضا روی بایت خام — قبل از هر parse (قرارداد §۱۱)
    signing::verify_config_signature(&config_bytes, &sig_bytes)
        .map_err(|e| format!("config_signature_invalid: {e}"))?;

    // ۳) parse پاکت و استخراج کانفیگ سرور
    let envelope: serde_json::Value = serde_json::from_slice(&config_bytes)
        .map_err(|_| "config_invalid_json".to_string())?;
    if envelope.get("status").and_then(|v| v.as_str()) != Some("success") {
        return Err("config_invalid_json".into());
    }
    let server_config = envelope
        .get("xray_config")
        .cloned()
        .ok_or("config_invalid_json")?;

    // ۴) پورت محلی خودمان را انتخاب و کانفیگ را از صفر بسازیم؛
    //    پورت داخل کانفیگ (10808 اندروید) هرگز اعتماد نمی‌شود.
    let port = xray::find_free_port(xray::PREFERRED_SOCKS_PORT);
    let hardened = xray_config::build_desktop_config(&server_config, port)
        .map_err(|e| format!("config_hardening_failed: {e}"))?;

    // ۵) اجرا و انتظار برای SOCKS
    let handle = xray::start(xray_exe, asset_dir, &hardened, data_dir, port)
        .map_err(|e| format!("xray_start_failed: {e}"))?;

    Ok((handle, config_id.to_string(), adblock_used))
}

#[tauri::command]
fn disconnect_vpn(state: tauri::State<VpnState>) -> Result<(), String> {
    if let Ok(mut guard) = state.xray.lock() {
        if let Some(mut handle) = guard.take() {
            handle.shutdown();
        }
    }
    if let Ok(mut id) = state.config_id.lock() {
        *id = None;
    }
    state.adblock.store(false, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

#[derive(serde::Serialize)]
struct VpnStatus {
    running: bool,
    config_id: Option<String>,
    adblock: bool,
    port: Option<u16>,
}

#[tauri::command]
fn get_vpn_status(state: tauri::State<VpnState>) -> VpnStatus {
    let guard = state.xray.lock().ok();
    let running = guard.as_ref().map(|g| g.is_some()).unwrap_or(false);
    let port = guard
        .as_ref()
        .and_then(|g| g.as_ref())
        .map(|h| h.port());
    drop(guard);
    VpnStatus {
        running,
        config_id: state.config_id.lock().ok().and_then(|g| g.clone()),
        adblock: state.adblock.load(std::sync::atomic::Ordering::SeqCst),
        port,
    }
}

#[cfg(target_os = "windows")]
fn ensure_single_instance() {
    // پلاگین single-instance برای Tauri v1 روی crates.io نیست، پس با
    // Named Mutex ویندوز همان کار را می‌کنیم: نمونه دوم فقط خبر می‌دهد
    // و خارج می‌شود، تا دو نمونه روی SOCKS و رجیستری نجنگند.
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use winapi::shared::winerror::ERROR_ALREADY_EXISTS;
    use winapi::um::errhandlingapi::GetLastError;
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::synchapi::CreateMutexW;
    use winapi::um::winuser::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SYSTEMMODAL};

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let name = wide("Local\\VeloceVPN-SingleInstance");
        let mutex = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
        if mutex.is_null() {
            return; // نتوانستیم تشخیص دهیم؛ بگذار ادامه بدهد
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let text = wide("Veloce VPN is already running.\nاز system tray بازش کن.");
            let caption = wide("Veloce VPN");
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONINFORMATION | MB_SYSTEMMODAL,
            );
            CloseHandle(mutex);
            std::process::exit(0);
        }
        // هندل تا پایان پردازه باز می‌ماند (عمداً بسته نمی‌شود).
    }
}

/// سرعت واقعی دانلود و آپلود از داخل تونل (کار 1.6 + آپلود).
/// هر جهت مستقل null می‌شود اگر پروبش شکست بخورد.
///
/// نکته: state را از `AppHandle` داخل می‌گیریم (هم‌راستا با بقیهٔ
/// commandهای async پروژه) تا وابستگی به borrow توأم باشد.
#[tauri::command]
async fn measure_speed(app_handle: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let port = {
        let state = app_handle.state::<VpnState>();
        let guard = state.xray.lock().ok();
        guard
            .as_ref()
            .and_then(|g| g.as_ref().map(|h| h.port()))
    };
    let Some(port) = port else {
        return Ok(serde_json::json!({ "download_bps": null, "upload_bps": null }));
    };
    // یک خط وضعیت آخر برای عیب‌یابی (با هر اندازه‌گیری بازنویسی می‌شود
    // تا فایل رشد نکند)
    let log_path = app_handle
        .path_resolver()
        .app_data_dir()
        .map(|d| d.join("speed-debug.log"));
    tauri::async_runtime::spawn_blocking(move || {
        // هر پروب پنجرهٔ نمونه‌برداری ~۲ ثانیه‌ای دارد و روی نود کند
        // همان‌جا قطع می‌شود؛ حجم درخواستی فقط سقف نمونه است.
        let download = speed::measure_download_bps(port, 2_000_000);
        let upload = speed::measure_upload_bps(port, 2_000_000);
        if let Some(path) = &log_path {
            let fmt = |r: &Result<f64, String>| match r {
                Ok(b) => format!("{b:.0}"),
                Err(e) => format!("ERR:{e}"),
            };
            let _ = std::fs::write(
                path,
                format!("port={port} down={} up={}\n", fmt(&download), fmt(&upload)),
            );
        }
        if let Err(e) = &download {
            eprintln!("[speed] download probe on port {port} failed: {e}");
        }
        if let Err(e) = &upload {
            eprintln!("[speed] upload probe on port {port} failed: {e}");
        }
        serde_json::json!({
            "download_bps": download.ok(),
            "upload_bps": upload.ok(),
        })
    })
    .await
    .map_err(|e| format!("join: {e}"))
}

// ── بررسی به‌روزرسانی ────────────────────────────────────────────────
// آخرین نسخهٔ پایدار از Releases گیت‌هاب خوانده می‌شود (نه پیش‌انتشار و
// نه draft). مقایسه در Rust انجام می‌شود تا نیازی به CSP برای
// api.github.com نباشد؛ فایل‌های استاتیک هم همان‌جا verifiقه می‌شوند.
const GITHUB_OWNER_REPO: &str = "Cadman021/VeloceVpn-desktop";
const GITHUB_RELEASES_PAGE: &str = "https://github.com/Cadman021/VeloceVpn-desktop/releases/latest";

#[derive(serde::Serialize)]
struct UpdateInfo {
    current: String,
    latest: String,
    has_update: bool,
    url: String,
    release_notes: String,
}

/// «v1.2.3» → (1,2,3). هر پیش‌شمارهٔ غیرعددی (مثل -rc1) نادیده گرفته
/// می‌شود؛ برای بررسی «نسخهٔ جدیدتر هست؟» کافی است.
fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let core = raw.trim().trim_start_matches(['v', 'V']);
    // فقط بخش عددیِ ابتدای هر قطعه (قبل از - + یا حروف)
    let mut parts = core.split('.');
    let mut nums = [0u64; 3];
    for slot in nums.iter_mut() {
        let seg = parts.next()?;
        let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
        *slot = if digits.is_empty() { 0 } else { digits.parse().ok()? };
    }
    Some((nums[0], nums[1], nums[2]))
}

/// true فقط وقتی `latest` اکیداً جدیدتر از `current` باشد.
fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[tauri::command]
async fn check_for_updates() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let url = format!(
            "https://api.github.com/repos/{GITHUB_OWNER_REPO}/releases/latest"
        );
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(4))
            .timeout(std::time::Duration::from_secs(8))
            .user_agent(concat!("veloce-desktop/", env!("CARGO_PKG_VERSION")))
            .build();
        let resp = agent
            .get(&url)
            .set("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("update_check_failed: {e}"))?;
        // ureq بدون feature «json» ساخته شده؛ بدنه را خودمان parse می‌کنیم
        use std::io::Read as _;
        let mut body_bytes = Vec::new();
        resp.into_reader()
            .take(1_000_000)
            .read_to_end(&mut body_bytes)
            .map_err(|e| format!("update_check_read: {e}"))?;
        let body: serde_json::Value = serde_json::from_slice(&body_bytes)
            .map_err(|e| format!("update_check_bad_json: {e}"))?;
        // /latest هرگز پیش‌انتشار/draft برنمی‌گرداند، ولی برای اطمینان:
        if body.get("draft").and_then(|v| v.as_bool()) == Some(true)
            || body.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
        {
            return Err("update_check_no_stable".into());
        }
        let latest = body
            .get("tag_name")
            .and_then(|v| v.as_str())
            .ok_or("update_check_no_tag")?
            .to_string();
        let html_url = body
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or(GITHUB_RELEASES_PAGE)
            .to_string();
        let notes = body
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let has_update = is_newer(&latest, &current);
        Ok(UpdateInfo {
            current,
            latest,
            has_update,
            url: if has_update {
                html_url
            } else {
                GITHUB_RELEASES_PAGE.to_string()
            },
            release_notes: notes,
        })
    })
    .await
    .map_err(|e| format!("join: {e}"))?
}

fn build_tray() -> SystemTray {
    let show = CustomMenuItem::new("show".to_string(), "Open Veloce VPN");
    let quit = CustomMenuItem::new("quit".to_string(), "Quit");
    let menu = SystemTrayMenu::new()
        .add_item(show)
        .add_native_item(SystemTrayMenuItem::Separator)
        .add_item(quit);
    SystemTray::new().with_menu(menu)
}

fn main() {
    #[cfg(target_os = "windows")]
    ensure_single_instance();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            enable_system_proxy,
            disable_system_proxy,
            get_system_proxy_state,
            take_startup_repair,
            set_tray_connected,
            set_autostart,
            get_autostart_state,
            measure_ping,
            register_native_host,
            fetch_locations,
            connect_to_server,
            disconnect_vpn,
            get_vpn_status,
            measure_speed,
            check_for_updates,
        ])
        .setup(|app| {
            app.manage(VpnState {
                xray: std::sync::Mutex::new(None),
                config_id: std::sync::Mutex::new(None),
                adblock: AtomicBool::new(false),
            });
            app.manage(StartupProxyRepair(AtomicBool::new(repair_orphan_proxy())));
            Ok(())
        })
        .system_tray(build_tray())
        .on_system_tray_event(|app, event| match event {
            SystemTrayEvent::LeftClick { .. } => {
                if let Some(window) = app.get_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            SystemTrayEvent::MenuItemClick { id, .. } => match id.as_str() {
                "show" => {
                    if let Some(window) = app.get_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "quit" => {
                    // تمیزکاری (tree-kill + رجیستری) می‌تواند یکی دو ثانیه
                    // طول بکشد؛ منوی tray نباید فریز شود، پس بلافاصله
                    // برمی‌گردیم و خروج در ترد پس‌زمینه انجام می‌شود.
                    let handle = app.clone();
                    std::thread::spawn(move || {
                        // xray را صریح ببند؛ std::process::exit دِستراکترها
                        // را اجرا نمی‌کند و xray یتیم روی SOCKS می‌ماند.
                        if let Some(state) = handle.try_state::<VpnState>() {
                            if let Ok(mut guard) = state.xray.lock() {
                                if let Some(mut h) = guard.take() {
                                    h.shutdown();
                                }
                            }
                        }
                        #[cfg(target_os = "windows")]
                        let _ = win_proxy::disable();
                        std::process::exit(0);
                    });
                }
                _ => {}
            },
            _ => {}
        })
        .on_window_event(|event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event.event() {
                let _ = event.window().hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod update_tests {
    use super::{is_newer, parse_version};

    #[test]
    fn parses_common_version_shapes() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_version("V2.10.4"), Some((2, 10, 4)));
        // پیش‌شماره/متادیتا نادیده گرفته می‌شوند
        assert_eq!(parse_version("1.2.3-rc1"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2.3+build5"), Some((1, 2, 3)));
        // قطعهٔ کاملاً غیرعددی = 0
        assert_eq!(parse_version("1.2.x"), Some((1, 2, 0)));
        assert_eq!(parse_version("garbage"), None);
    }

    #[test]
    fn only_strictly_newer_triggers_an_update() {
        assert!(is_newer("1.1.0", "1.0.0"));
        assert!(is_newer("v2.0.0", "1.9.9"));
        assert!(is_newer("1.0.10", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        // نسخهٔ نامعتبر هرگز «جدیدتر» نیست (fail-soft)
        assert!(!is_newer("garbage", "1.0.0"));
    }
}