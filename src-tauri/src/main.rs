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

// هندل پردازه‌ی بک‌اند — موقع quit باید صریح kill شود چون
// std::process::exit دِستراکترها را اجرا نمی‌کند و sidecar یتیم می‌ماند.
struct BackendChild(std::sync::Mutex<Option<tauri::api::process::CommandChild>>);

fn api_token_path() -> Option<std::path::PathBuf> {
    // آینه‌ی WRITABLE_DIR بک‌اند: %APPDATA%\Veloce VPN\api_token
    // (نه app_data_dir تائوری که com.veloce.vpn است!)
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|a| {
            std::path::PathBuf::from(a)
                .join("Veloce VPN")
                .join("api_token")
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[tauri::command]
async fn get_api_token() -> Result<String, String> {
    // بک‌اند فایل توکن را موقع استارت می‌سازد؛ اگر هنوز آماده نیست
    // کمی صبر کن (این همان انتظار لازم برای boot شدن sidecar هم هست).
    tauri::async_runtime::spawn_blocking(|| {
        let path = api_token_path().ok_or("unsupported platform")?;
        for _ in 0..30 {
            if let Ok(t) = std::fs::read_to_string(&path) {
                let t = t.trim().to_string();
                if t.len() >= 16 {
                    return Ok(t);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        Err("backend token not available (is backend running?)".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "windows")]
fn ensure_single_instance() {
    // پلاگین single-instance برای Tauri v1 روی crates.io نیست، پس با
    // Named Mutex ویندوز همان کار را می‌کنیم: نمونه دوم به‌جای جنگیدن
    // سر پورت 8000، فقط خبر می‌دهد و خارج می‌شود.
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
            get_api_token,
        ])
        .setup(|app| {
            app.manage(BackendChild(std::sync::Mutex::new(None)));
            app.manage(StartupProxyRepair(AtomicBool::new(repair_orphan_proxy())));
            let log_path = app
                .path_resolver()
                .app_data_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("backend.log");
            let _ = std::fs::create_dir_all(log_path.parent().unwrap());
            // rotation ساده: اگر لاگ از ۵MB گذشت، از نو شروع کن
            if let Ok(meta) = std::fs::metadata(&log_path) {
                if meta.len() > 5 * 1024 * 1024 {
                    let _ = std::fs::write(&log_path, "");
                }
            }

            match tauri::api::process::Command::new_sidecar("backend") {
                Ok(cmd) => match cmd.spawn() {
                    Ok((mut rx, child)) => {
                        app.state::<BackendChild>().0.lock().map(|mut s| *s = Some(child)).ok();
                        let log_path = log_path.clone();
                        tauri::async_runtime::spawn(async move {
                            use tauri::api::process::CommandEvent;
                            use std::io::Write;
                            while let Some(event) = rx.recv().await {
                                let line = match &event {
                                    CommandEvent::Stdout(l) => format!("[stdout] {l}\n"),
                                    CommandEvent::Stderr(l) => format!("[stderr] {l}\n"),
                                    CommandEvent::Error(e) => format!("[error] {e}\n"),
                                    CommandEvent::Terminated(p) => format!("[terminated] {p:?}\n"),
                                    _ => continue,
                                };
                                if let Ok(mut f) = std::fs::OpenOptions::new()
                                    .create(true)
                                    .append(true)
                                    .open(&log_path)
                                {
                                    let _ = f.write_all(line.as_bytes());
                                }
                            }
                        });
                    }
                    Err(e) => eprintln!("[backend] failed to spawn sidecar: {e}"),
                },
                Err(e) => eprintln!("[backend] failed to create sidecar command: {e}"),
            }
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
                        // بک‌اند PyInstaller تک‌فایل = درخت پردازه (bootloader +
                        // worker یویکورن + نوه‌ی xray). kill ساده فقط والد را
                        // می‌کشد و پورت 8000 یتیم می‌ماند؛ پس درخت همان PID را
                        // هدفمند می‌کشیم (نه /IM سراسری که پردازه دیگران را می‌زد).
                        if let Some(state) = handle.try_state::<BackendChild>() {
                            let child = state.0.lock().map(|mut g| g.take()).unwrap_or(None);
                            if let Some(child) = child {
                                let pid = child.pid();
                                let _ = std::process::Command::new("taskkill")
                                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                                    .output();
                                let _ = child.kill();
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