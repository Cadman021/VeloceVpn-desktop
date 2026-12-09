//! lifecycle کامل Xray (فاز ۱، کار 1.4)
//!
//! مسیرهای هر گونه خروج باید پاک‌سازی کنند: Drop، خطای استارت، quit از
//! tray. فایل کانفیگ موقت در پروفایل کاربر نوشته می‌شود (نوشتن اتمیک
//! + حذف در Drop) و هیچ مسیری برای یتیم‌ماندن xray باقی نمی‌گذارد.
//!
//! نکتهٔ امنیتی: این ماژول دروازهٔ اجرای xray.exe در پوشهٔ resources
//! خود اپ است — نه هیچ باینری دیگری از هیچ مسیر دیگری.

use serde_json::Value;
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// پورت پیش‌فرض SOCKS محلی دسکتاپ (اگر اشغال بود، پورت آزاد جدید)
pub const PREFERRED_SOCKS_PORT: u16 = 27080;
const SOCKS_READY_DEADLINE: Duration = Duration::from_secs(15);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub struct XrayHandle {
    child: Option<Child>,
    pid: u32,
    port: u16,
    config_path: PathBuf,
}

impl XrayHandle {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// kill درخت پردازه (xray هیچ فرزندی ندارد، ولی برای آینده امن‌تر)
    /// و حذف فایل کانفیگ موقت. Idempotent است.
    pub fn shutdown(&mut self) {
        if let Some(mut child) = self.child.take() {
            kill_tree(self.pid);
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.config_path);
    }
}

impl Drop for XrayHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// اولین پورت آزاد از `preferred` شروع می‌شود؛ اگر اشغال بود، پورت
/// موقتِ سیستم. پورت انتخابی برمی‌گردد (caller باید همان را به
/// enable_system_proxy بدهد).
pub fn find_free_port(preferred: u16) -> u16 {
    if TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], preferred))).is_ok() {
        return preferred;
    }
    // پورت موقت — bind روی 0
    if let Ok(listener) = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))) {
        if let Ok(addr) = listener.local_addr() {
            return addr.port();
        }
    }
    // آخرین fallback: preferred بعدی (بدون تضمین؛ wait_ready رد می‌کند)
    preferred.wrapping_add(1)
}

/// پورت SOCKS اعلام‌شده در کانفیگ (اولین inbound). `None` یعنی کانفیگ
/// پورت معتبری ندارد و caller باید خودش انتخاب کند.
pub fn config_socks_port(config: &Value) -> Option<u16> {
    config
        .get("inbounds")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|inb| inb.get("port"))
        .and_then(|p| p.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
}

/// آیا کسی روی 127.0.0.1:port سرو می‌دهد؟
pub fn is_port_serving(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(500),
    )
    .is_ok()
}

/// تا زمانی که SOCKS محلی واقعاً گوش بدهد صبر کن (بوت سرد xray
/// روی دیسک کند ممکن است چند ثانیه طول بکشد).
pub fn wait_for_socks(port: u16, deadline: Duration) -> Result<(), String> {
    let start = Instant::now();
    loop {
        if is_port_serving(port) {
            return Ok(());
        }
        if start.elapsed() > deadline {
            return Err(format!(
                "xray socks port 127.0.0.1:{port} not ready within {}s",
                deadline.as_secs()
            ));
        }
        std::thread::sleep(READY_POLL_INTERVAL);
    }
}

/// کانفیگ را به‌صورت اتمیک در پروفایل کاربر می‌نویسد. پروفایل کاربر
/// روی ویندوز ACL محدود به خود کاربر دارد؛ کلیدهای اتصال فقط داخل
/// همین فایل موقت زندگی می‌کنند و در shutdown حذف می‌شوند.
fn write_config_file(data_dir: &Path, config: &Value) -> Result<PathBuf, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("create config dir: {e}"))?;
    let path = data_dir.join("xray-current.json");
    let tmp = data_dir.join("xray-current.json.tmp");
    let body = serde_json::to_vec_pretty(config).map_err(|e| format!("serialize config: {e}"))?;
    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| format!("create temp config: {e}"))?;
        f.write_all(&body).map_err(|e| format!("write temp config: {e}"))?;
        f.sync_all().ok();
    }
    std::fs::rename(&tmp, &path).map_err(|e| format!("atomic config write: {e}"))?;
    Ok(path)
}

/// xray را با کانفیگ سخت‌سازی‌شده اجرا می‌کند و منتظر SOCKS می‌ماند.
/// `asset_dir` جایی است که geoip.dat/geosite.dat زندگی می‌کنند.
///
/// پورت SOCKS همان پورتی است که caller داخل کانفیگ گذاشته
/// (`inbounds[0].port`)؛ اینجا دیگر دوباره انتخاب نمی‌شود، وگرنه
/// پورتِ گزارش‌شده به UI با پورتی که xray واقعاً گوش می‌دهد فرق
/// می‌کند و کل ترافیک به مقصد اشتباه می‌رود.
pub fn start(
    xray_exe: &Path,
    asset_dir: &Path,
    config: &Value,
    data_dir: &Path,
    preferred_port: u16,
) -> Result<XrayHandle, String> {
    if !xray_exe.exists() {
        return Err(format!(
            "xray binary missing at {} — installer is incomplete",
            xray_exe.display()
        ));
    }

    // پورت باید همان پورت داخل کانفیگ باشد؛ preferred فقط آخرین
    // fallback است.
    let port = config_socks_port(config).unwrap_or(preferred_port);
    let config_path = write_config_file(data_dir, config)?;

    let mut command = Command::new(xray_exe);
    command
        .args(["run", "-c"])
        .arg(&config_path)
        .env("XRAY_LOCATION_ASSET", asset_dir)
        .env("V2RAY_LOCATION_ASSET", asset_dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let child = command.spawn().map_err(|e| {
        let _ = std::fs::remove_file(&config_path);
        format!("spawn xray: {e}")
    })?;

    let pid = child.id();
    let mut handle = XrayHandle {
        child: Some(child),
        pid,
        port,
        config_path: config_path.clone(),
    };

    if let Err(e) = wait_for_socks(port, SOCKS_READY_DEADLINE) {
        // اگر پردازه مرده است، علت را از کد خروج بگیریم
        let detail = match &mut handle.child {
            Some(child) => match child.try_wait() {
                Ok(Some(status)) => format!("; xray exited early ({status})"),
                _ => String::new(),
            },
            None => String::new(),
        };
        handle.shutdown();
        return Err(format!("{e}{detail}"));
    }

    Ok(handle)
}

/// kill کل درخت پردازه. taskkill /T فقط روی ویندوز معنا دارد؛ روی
/// بقیهٔ پلتفرم‌ها kill ساده کافی است (xray فرزند اجرا نمی‌کنیم).
fn kill_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        // بدون CREATE_NO_WINDOW، taskkill (پردازهٔ کنسولی) یک پنجرهٔ
        // کنسول می‌سازد که موقع disconnect چشمک می‌زند؛ خودِ xray در
        // start() همین فلگ را دارد ولی اینجا جا افتاده بود.
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        // بدون libc، SIGKILL از طریق `kill` شل — مسیر اصلی ویندوز است.
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_free_port_returns_something_bindable() {
        let port = find_free_port(PREFERRED_SOCKS_PORT);
        // پورت برگشتی باید همین حالا bind شود (کم‌احتمال که کسی بین
        // این دو لحظه دزدیده باشد؛ در بدترین حالت تست flaky می‌شود).
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)));
        assert!(listener.is_ok(), "port {port} should be free");
    }

    #[test]
    fn find_free_port_falls_back_when_preferred_is_taken() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let taken = listener.local_addr().unwrap().port();
        let port = find_free_port(taken);
        assert_ne!(port, taken, "busy port must not be returned");
    }

    #[test]
    fn wait_for_socks_succeeds_on_live_listener() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        // لیسنر زنده است؛ اتصال باید بلافاصله موفق شود
        assert!(wait_for_socks(port, Duration::from_secs(2)).is_ok());
    }

    #[test]
    fn wait_for_socks_times_out_on_dead_port() {
        // پورت آزاد بگیر و ببند تا تقریباً مطمئن باشیم هیچ‌کس گوش نمی‌دهد
        let port = {
            let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
            listener.local_addr().unwrap().port()
        };
        assert!(wait_for_socks(port, Duration::from_millis(700)).is_err());
    }

    #[test]
    fn config_socks_port_reads_first_inbound_port() {
        let cfg = serde_json::json!({
            "inbounds": [{ "tag": "socks-in", "port": 27081 }]
        });
        assert_eq!(config_socks_port(&cfg), Some(27081));
        // پورت صفر یا غایب = None (caller خودش انتخاب می‌کند)
        assert_eq!(
            config_socks_port(&serde_json::json!({"inbounds":[{"port":0}]})),
            None
        );
        assert_eq!(config_socks_port(&serde_json::json!({})), None);
    }
}
