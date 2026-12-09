//! اندازه‌گیری سرعت دانلود از داخل تونل (فاز ۱، کار 1.6)
//!
//! بک‌اند قدیمی عدد سرعت می‌داد؛ حالا خودمان می‌سنجیم: یک کلاینت
//! SOCKS5 مینیمال (بدون وابستگی) به پورت محلیِ xray وصل می‌شود و یک
//! فایل مشخص را با HTTP ساده دانلود می‌کند. نتیجه عدد واقعی «توان
//! دانلود از مسیر تونل» است؛ اگر اندازه‌گیری ممکن نشد، null
//! برمی‌گردد (UI صادقانه «—» نشان می‌دهد) — هرگز 0 B/s جعلی.
//!
//! آپلود هم با یک POST ساده سنجیده می‌شود (`/__up` کلادفلر، fallback
//! ‏httpbin) — هر دو روی HTTP ساده کار می‌کنند چون کلاینت مینیمال
//! ما TLS ندارد.
//!
//! روش اندازه‌گیری (هر دو جهت): نرخ = بایت‌های جابه‌جاشده /
//! فاصلهٔ زمانی «اولین بایت» تا «آخرین بایت» داخل یک پنجرهٔ کوتاه.
//! زمانِ اتصال، TTFB و idle‌ِ بعد از stall وارد مخرج نمی‌شوند —
//! نسخهٔ قبلی همین‌ها را می‌شمرد و عدد نهایی را به‌شدت کم نشان
//! می‌داد (مثلاً burstِ ۲۰۰KB قبل از stall، «32KB/s» گزارش می‌شد).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// طول پنجرهٔ نمونه‌برداری هر پروب؛ بعد از این مدت خواندن/نوشتن
/// قطع می‌شود و نرخ از همان تکه حساب می‌شود (منتظر EOF نمی‌مانیم).
const MEASURE_WINDOW: Duration = Duration::from_secs(2);
/// سکونِ مجاز بین دو بایت بدنه؛ بیشتر از این یعنی stall و پروب تمام است.
const IDLE_TIMEOUT: Duration = Duration::from_millis(1500);
/// مهلت رسیدن اولین بایت بدنه (TTFB تونل می‌تواند چند ثانیه باشد).
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(4);
const WRITE_TIMEOUT: Duration = Duration::from_secs(4);
/// سقف سختِ هر تلاش، مستقل از پنجره و idle.
const ATTEMPT_HARD_CAP: Duration = Duration::from_secs(12);
/// حداقل بایت برای اینکه نرخ «نمونه» حساب شود، نه نویز.
const MIN_SAMPLE_BYTES: u64 = 16_384;

/// اندازه‌گیری سرعت دانلود: از مسیر SOCKS محلی، یک GET ساده.
/// `payload_bytes` حجم درخواستی از endpoint است.
pub fn measure_download_bps(socks_port: u16, payload_bytes: usize) -> Result<f64, String> {
    // endpointهای plain-HTTP با حجم قابل‌کنترل. مهم: اکثر سرورها
    // درخواست http را به https (301) ریدایرکت می‌کنند و کلاینت مینیمال
    // ما TLS ندارد؛ پس فقط میزبان‌هایی که روی http هم دادهٔ واقعی
    // می‌دهند مفیدند. Cloudflare قابل‌اتکاترین است؛ دومی و سومی
    // fallback برای وقتی‌اند که مسیر تونل موقتاً به اولی نمی‌رسد.
    let targets = [
        format!("http://speed.cloudflare.com/__down?bytes={payload_bytes}"),
        format!("http://speed.cloudflare.com/__down?bytes={}", payload_bytes.min(300_000)),
        "http://cachefly.cachefly.net/10mb.test".to_string(),
    ];
    let mut last_err = String::from("no_speed_endpoint");
    for url in &targets {
        match download_via_socks(socks_port, url, payload_bytes) {
            // نرخ‌های مسخره‌ی کوچک (پاسخ redirect/خطا) را قبول نکن
            Ok(bps) if bps >= 1000.0 => return Ok(bps),
            Ok(_) => last_err = "speed_too_low".into(),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// اندازهٔ POSTی که دفعهٔ قبل مدت مناسبی (≳۱s) طول کشیده؛ پول بعدی
/// از همین‌جا شروع می‌کند تا نردبانِ حجم تکرار نشود.
static UPLOAD_PAYLOAD_HINT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// اندازه‌گیری سرعت آپلود (POST از داخل تونل) با زمان‌بندیِ مبتنی بر
/// ack سرور: نرخ = حجم بدنه / فاصلهٔ «شروع ارسال» تا «اولین بایت
/// پاسخ». اندازه‌گیریِ صرفِ write_all گمراه‌کننده است چون کرنل صدها
/// KB را در بافر قبول می‌کند و ارسال واقعی عقب می‌ماند — روی لینک
/// آپلود کند، عددِ write به‌مراتب بیشتر از نرخ واقعی می‌شد (با یک
/// پروب زنده تأیید شد). پاسخ سرور یعنی بدنه واقعاً رسیده است.
///
/// کلادفلر `__up` روی یک اتصال keep-alive چند POST متوالی می‌پذیرد
/// (پاسخ Content-Length: 0 دارد)؛ حجم از 64KB شروع و تا وقتی مدت یک
/// ارسال زیر یک ثانیه است ×۴ بزرگ می‌شود تا RTT سهم کوچکی از
/// اندازه‌گیری باشد. اگر اتصال وسط کار بسته شود، نرخِ آخرین ارسالِ
/// موفق برگردانده می‌شود.
pub fn measure_upload_bps(socks_port: u16, payload_bytes: usize) -> Result<f64, String> {
    let cap = payload_bytes.max(64 * 1024).min(8 * 1024 * 1024);
    if let Ok(bps) = upload_cf_multi(socks_port, cap) {
        if bps >= 1000.0 {
            return Ok(bps);
        }
    }
    // fallback: یک POST تکی به httpbin (بدون keep-alive)
    match upload_httpbin(socks_port) {
        Ok(bps) if bps >= 1000.0 => Ok(bps),
        Ok(_) => Err("speed_too_low".into()),
        Err(e) => Err(e),
    }
}

fn upload_cf_multi(socks_port: u16, cap: usize) -> Result<f64, String> {
    use std::sync::atomic::Ordering;
    let mut stream = socks5_connect(socks_port, "speed.cloudflare.com", 80)?;
    let hinted = UPLOAD_PAYLOAD_HINT.load(Ordering::Relaxed);
    let mut payload = if hinted == 0 {
        64 * 1024
    } else {
        hinted.clamp(64 * 1024, cap)
    };
    let started = Instant::now();
    let mut last_rate: Option<f64> = None;
    for _ in 0..5 {
        match upload_one_post(&mut stream, "speed.cloudflare.com", "/__up", payload, true) {
            Ok((rate, duration, reusable)) => {
                last_rate = Some(rate);
                UPLOAD_PAYLOAD_HINT.store(payload, Ordering::Relaxed);
                if duration >= Duration::from_secs(1) || payload >= cap || !reusable {
                    break;
                }
                payload = (payload * 4).min(cap);
                if started.elapsed() > Duration::from_secs(8) {
                    break;
                }
            }
            Err(e) => {
                if let Some(rate) = last_rate {
                    return Ok(rate);
                }
                return Err(e);
            }
        }
    }
    last_rate.ok_or_else(|| "speed_bad_response".to_string())
}

fn upload_httpbin(socks_port: u16) -> Result<f64, String> {
    let mut stream = socks5_connect(socks_port, "httpbin.org", 80)?;
    let (rate, _, _) = upload_one_post(&mut stream, "httpbin.org", "/post", 64 * 1024, false)?;
    Ok(rate)
}

/// یک POST کامل و انتظار برای اولین بایت پاسخ؛ برمی‌گرداند:
/// (نرخ B/s، مدت ارسال تا ack، قابل‌استفاده‌بودن اتصال برای POST بعدی)
fn upload_one_post(
    stream: &mut TcpStream,
    host: &str,
    path: &str,
    payload_bytes: usize,
    keep_alive: bool,
) -> Result<(f64, Duration, bool), String> {
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;

    let conn = if keep_alive { "keep-alive" } else { "close" };
    let headers = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/octet-stream\r\nContent-Length: {payload_bytes}\r\nConnection: {conn}\r\n\r\n"
    );
    let t0 = Instant::now();
    stream
        .write_all(headers.as_bytes())
        .map_err(|e| format!("speed_send: {e}"))?;
    let zeros = [0u8; 65_536];
    let mut sent = 0usize;
    while sent < payload_bytes {
        let n = zeros.len().min(payload_bytes - sent);
        stream
            .write_all(&zeros[..n])
            .map_err(|e| format!("speed_send: {e}"))?;
        sent += n;
    }
    if !keep_alive {
        let _ = stream.shutdown(std::net::Shutdown::Write);
    }

    // اولین بایت پاسخ = سرور بدنه را کامل گرفته و مصرف کرده است
    let mut acc = Vec::new();
    let mut buf = [0u8; 8192];
    let mut ack_at: Option<Instant> = None;
    let header_end = loop {
        match stream.read(&mut buf) {
            Ok(0) => break None,
            Ok(n) => {
                if ack_at.is_none() {
                    ack_at = Some(Instant::now());
                }
                acc.extend_from_slice(&buf[..n]);
                if let Some(pos) = find_header_end(&acc) {
                    break Some(pos);
                }
                if acc.len() > 65_536 {
                    break None;
                }
            }
            Err(e) if is_timeout(&e) => break None,
            Err(e) => return Err(format!("speed_recv: {e}")),
        }
    };
    let Some(header_end) = header_end else {
        return Err(if ack_at.is_some() {
            "speed_bad_response".into()
        } else {
            "speed_no_response".into()
        });
    };
    if !response_is_ok(&acc[..header_end]) {
        return Err("speed_bad_status".into());
    }
    let duration = ack_at.unwrap_or_else(Instant::now).duration_since(t0);
    if duration.is_zero() {
        return Err("speed_zero_elapsed".into());
    }

    // برای keep-alive باید بدنهٔ پاسخ دقیقاً تخلیه شود تا جریان
    // روی مرز POST بعدی بمانَد؛ هم‌ترازی ناممکن = اتصال تمام.
    let mut reusable = keep_alive;
    if reusable {
        let content_length = parse_content_length(&acc[..header_end]).unwrap_or(0);
        let already = acc.len() - header_end;
        if already > content_length {
            reusable = false;
        } else if content_length > already {
            let mut remaining = content_length - already;
            let mut sink = [0u8; 8192];
            while remaining > 0 {
                let want = remaining.min(sink.len());
                match stream.read(&mut sink[..want]) {
                    Ok(0) => {
                        reusable = false;
                        break;
                    }
                    Ok(n) => remaining -= n,
                    Err(_) => {
                        reusable = false;
                        break;
                    }
                }
            }
        }
    }
    Ok((payload_bytes as f64 / duration.as_secs_f64(), duration, reusable))
}

fn parse_content_length(head: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(head).to_lowercase();
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("content-length:"))
        .next()
        .and_then(|v| v.trim().parse().ok())
}


fn download_via_socks(
    socks_port: u16,
    url: &str,
    payload_bytes: usize,
) -> Result<f64, String> {
    download_via_socks_window(socks_port, url, payload_bytes, MEASURE_WINDOW)
}

fn download_via_socks_window(
    socks_port: u16,
    url: &str,
    payload_bytes: usize,
    window: Duration,
) -> Result<f64, String> {
    let (host, port, path) = parse_http_url(url)?;
    let mut stream = socks5_connect(socks_port, &host, port)?;
    stream
        .set_write_timeout(Some(WRITE_TIMEOUT))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;

    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: veloce-desktop-speed\r\nAccept: */*\r\nConnection: close\r\n\r\n"
    );

    let request_at = Instant::now();
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("speed_send: {e}"))?;

    // فقط بایت‌های بدنه شمرده می‌شوند و زمانِ بین اولین و آخرین
    // بایتِ بدنه مخرج نرخ است؛ TTFB و idleِ بعد از stall حذف‌اند.
    let mut buf = [0u8; 16_384];
    let mut header_part = Vec::new();
    let mut in_headers = true;
    let mut body_bytes: u64 = 0;
    let mut first_body_at: Option<Instant> = None;
    let mut last_body_at: Option<Instant> = None;
    loop {
        // قبل از اولین بایت بدنه مهلت TTFB سخاوتمندانه است؛ بعد از آن
        // فقط برای تشخیص stall به سکون بین بایت‌ها نگاه می‌کنیم.
        let read_timeout = if first_body_at.is_none() {
            FIRST_BYTE_TIMEOUT
        } else {
            IDLE_TIMEOUT
        };
        stream
            .set_read_timeout(Some(read_timeout))
            .map_err(|e| format!("speed_set_timeout: {e}"))?;
        match stream.read(&mut buf) {
            Ok(0) => break, // EOF (Connection: close)
            Ok(n) => {
                let now = Instant::now();
                if in_headers {
                    header_part.extend_from_slice(&buf[..n]);
                    if let Some(pos) = find_header_end(&header_part) {
                        if !response_is_ok(&header_part[..pos]) {
                            return Err("speed_bad_status".into());
                        }
                        let body_in_chunk = (header_part.len() - pos) as u64;
                        if body_in_chunk > 0 {
                            body_bytes += body_in_chunk;
                            if first_body_at.is_none() {
                                first_body_at = Some(now);
                            }
                            last_body_at = Some(now);
                        }
                        in_headers = false;
                    }
                } else {
                    body_bytes += n as u64;
                    if first_body_at.is_none() {
                        first_body_at = Some(now);
                    }
                    last_body_at = Some(now);
                }
            }
            // stall وسط دانلود: تمام؛ نرخ از last_body_at حساب می‌شود
            // پس زمانِ idle وارد مخرج نمی‌شود.
            Err(e) if is_timeout(&e) => break,
            Err(e) => return Err(format!("speed_recv: {e}")),
        }
        // پنجرهٔ نمونه‌برداری پر شد: منتظر EOF نمی‌مانیم تا poll بعدی
        // تازه و سریع بیاید (پروب قبلی روی نود کند تا ۹ ثانیه قفل می‌شد).
        if first_body_at.map(|f| f.elapsed() >= window).unwrap_or(false) {
            break;
        }
        if payload_bytes > 0 && body_bytes >= payload_bytes as u64 {
            break;
        }
        if request_at.elapsed() > ATTEMPT_HARD_CAP {
            break;
        }
    }

    if in_headers {
        // هیچ بدنه‌ای شروع نشد (هدر ناقص یا پاسخ خالی)
        return Err("speed_bad_response".into());
    }
    if body_bytes < MIN_SAMPLE_BYTES {
        return Err("speed_short_body".into());
    }
    let (first, last) = match (first_body_at, last_body_at) {
        (Some(f), Some(l)) => (f, l),
        _ => return Err("speed_bad_response".into()),
    };
    let mut duration = last.duration_since(first).as_secs_f64();
    if duration <= 0.0 {
        // کل بدنه در یک burst رسیده؛ از زمان درخواست حساب کن.
        duration = last.duration_since(request_at).as_secs_f64();
    }
    if duration <= 0.0 {
        return Err("speed_zero_elapsed".into());
    }
    Ok(body_bytes as f64 / duration)
}

/// آیا خط وضعیت HTTP 200 است؟ (301/403/... برای اندازه‌گیری بی‌فایده‌اند)
fn response_is_ok(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head);
    text.lines()
        .next()
        .map(|line| {
            let mut parts = line.split_whitespace();
            parts.next().map(|p| p.starts_with("HTTP/")).unwrap_or(false)
                && parts.next() == Some("200")
        })
        .unwrap_or(false)
}

fn is_timeout(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    )
}

fn find_header_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

/// فقط http:// — کلاینت مینیمال ما TLS ندارد و هدفش فقط اندازه‌گیری است
fn parse_http_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "speed_https_unsupported".to_string())?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().map_err(|_| "speed_bad_port")?),
        None => (hostport.to_string(), 80u16),
    };
    if host.is_empty() {
        return Err("speed_bad_url".into());
    }
    Ok((host, port, path.to_string()))
}

/// SOCKS5 CONNECT با نام دامنه (0x03) — رزولوشن DNS هم از داخل تونل
/// انجام می‌شود، پس سنجش ما همان مسیری را می‌بیند که ترافیک واقعی می‌رود.
fn socks5_connect(socks_port: u16, host: &str, port: u16) -> Result<TcpStream, String> {
    let mut stream = TcpStream::connect(SocketAddr::from(([127, 0, 0, 1], socks_port)))
        .map_err(|e| format!("speed_socks_unreachable: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(4)))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;

    // greeting: بدون احراز هویت
    stream
        .write_all(&[0x05, 0x01, 0x00])
        .map_err(|e| format!("speed_socks_greet: {e}"))?;
    let mut reply = [0u8; 2];
    stream
        .read_exact(&mut reply)
        .map_err(|e| format!("speed_socks_greet: {e}"))?;
    if reply != [0x05, 0x00] {
        return Err("speed_socks_auth".into());
    }

    // CONNECT به domain:port
    if host.len() > 255 {
        return Err("speed_host_too_long".into());
    }
    let mut request = Vec::with_capacity(host.len() + 7);
    request.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, host.len() as u8]);
    request.extend_from_slice(host.as_bytes());
    request.extend_from_slice(&port.to_be_bytes());
    stream
        .write_all(&request)
        .map_err(|e| format!("speed_socks_connect: {e}"))?;

    // پاسخ: VER REP RSV ATYP ADDR...
    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head)
        .map_err(|e| format!("speed_socks_connect: {e}"))?;
    if head[1] != 0x00 {
        return Err(format!("speed_socks_refused({})", head[1]));
    }
    let skip = match head[3] {
        0x01 => 4,
        0x04 => 16,
        0x03 => {
            let mut len = [0u8; 1];
            stream
                .read_exact(&mut len)
                .map_err(|e| format!("speed_socks_connect: {e}"))?;
            len[0] as usize
        }
        _ => return Err("speed_socks_bad_atyp".into()),
    };
    let mut rest = vec![0u8; skip + 2];
    stream
        .read_exact(&mut rest)
        .map_err(|e| format!("speed_socks_connect: {e}"))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// سرور SOCKS5 ساختگی که بعد از handshake، یک پاسخ HTTP ثابت
    /// می‌فرستد — برای تستِ مسیر کامل اندازه‌گیری بدون شبکهٔ واقعی.
    /// چند اتصال متوالی را سرو می‌کند (اندازه‌گیری روی دو endpoint تلاش می‌کند).
    fn fake_socks_http_server(listener: TcpListener, body: Vec<u8>) {
        std::thread::spawn(move || {
            for sock in listener.incoming().flatten() {
                serve_one(sock, &body);
            }
        });
    }

    fn serve_one(mut sock: std::net::TcpStream, body: &[u8]) {
        {
            let mut buf = [0u8; 64];
            // greeting
            let _ = sock.read_exact(&mut buf[..3]);
            let _ = sock.write_all(&[0x05, 0x00]);
            // CONNECT request: 4 بایت سر + دامنه + ۲ بایت پورت
            let mut head = [0u8; 5];
            let _ = sock.read_exact(&mut head);
            let dlen = head[4] as usize;
            let mut rest = vec![0u8; dlen + 2];
            let _ = sock.read_exact(&mut rest);
            // reply success (ipv4 bind addr)
            let _ = sock.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
            // صبر برای درخواست HTTP کلاینت و خواندنش — اگر سوکت را با
            // دادهٔ خوانده‌نشده ببندیم، ویندوز RST می‌فرستد و read
            // کلاینت با 10053 قطع می‌شود (EOF تمیز نمی‌دهد).
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut drain = [0u8; 4096];
            for _ in 0..8 {
                match sock.read(&mut drain) {
                    Ok(0) => break,
                    Ok(n) => {
                        if drain[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            // پاسخ HTTP
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
            )
            .into_bytes();
            let _ = sock.write_all(&resp);
            let _ = sock.write_all(body);
            let _ = sock.shutdown(std::net::Shutdown::Both);
            // بستن = EOF
        }
    }

    #[test]
    fn measures_throughput_through_fake_socks() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        fake_socks_http_server(listener, vec![b'x'; 100_000]);

        let bps = measure_download_bps(port, 100_000).expect("probe should succeed");
        assert!(bps > 0.0);
    }

    #[test]
    fn short_body_is_rejected() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        fake_socks_http_server(listener, vec![b'x'; 10]);

        let err = measure_download_bps(port, 100_000).unwrap_err();
        assert_eq!(err, "speed_short_body");
    }

    #[test]
    fn non_200_status_is_rejected() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for sock in listener.incoming().flatten() {
                serve_with_status(sock, "301 Moved Permanently", &[b'x'; 200_000]);
            }
        });
        let err = measure_download_bps(port, 100_000).unwrap_err();
        assert_eq!(err, "speed_bad_status");
    }

    /// همان fake socks، ولی با کد وضعیت دلخواه (برای تست رد شدن 301)
    fn serve_with_status(mut sock: std::net::TcpStream, status: &str, body: &[u8]) {
        let mut buf = [0u8; 64];
        let _ = sock.read_exact(&mut buf[..3]);
        let _ = sock.write_all(&[0x05, 0x00]);
        let mut head = [0u8; 5];
        let _ = sock.read_exact(&mut head);
        let dlen = head[4] as usize;
        let mut rest = vec![0u8; dlen + 2];
        let _ = sock.read_exact(&mut rest);
        let _ = sock.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
        let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
        let mut drain = [0u8; 4096];
        for _ in 0..8 {
            match sock.read(&mut drain) {
                Ok(0) => break,
                Ok(n) => {
                    if drain[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let resp = format!(
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = sock.write_all(resp.as_bytes());
        let _ = sock.write_all(body);
        let _ = sock.shutdown(std::net::Shutdown::Both);
    }

    /// handshake بِیکار SOCKS + خواندن درخواست HTTP؛ بدنه را caller می‌نویسد.
    fn fake_handshake(sock: &mut std::net::TcpStream) -> bool {
        let mut buf = [0u8; 3];
        if sock.read_exact(&mut buf).is_err() {
            return false;
        }
        if sock.write_all(&[0x05, 0x00]).is_err() {
            return false;
        }
        let mut head = [0u8; 5];
        if sock.read_exact(&mut head).is_err() {
            return false;
        }
        let mut rest = vec![0u8; head[4] as usize + 2];
        if sock.read_exact(&mut rest).is_err() {
            return false;
        }
        if sock
            .write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
            .is_err()
        {
            return false;
        }
        let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
        let mut drain = [0u8; 4096];
        for _ in 0..8 {
            match sock.read(&mut drain) {
                Ok(0) => break,
                Ok(n) => {
                    if drain[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        true
    }

    const OK_HEADERS: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n";

    /// بدنه را سریع می‌فرستد و بعد سوکت را باز نگه می‌دارد (stall):
    /// نرخ نباید با زمانِ idleِ بعد از داده رقیق شود.
    #[test]
    fn stall_after_fast_burst_does_not_dilute_rate() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut sock in listener.incoming().flatten() {
                if !fake_handshake(&mut sock) {
                    continue;
                }
                let _ = sock.write_all(OK_HEADERS.as_bytes());
                let _ = sock.write_all(&vec![b'x'; 200_000]);
                // عمداً چند ثانیه سوکت باز می‌ماند: stall بعد از burst
                std::thread::sleep(Duration::from_secs(8));
                let _ = sock.shutdown(std::net::Shutdown::Both);
            }
        });

        let start = Instant::now();
        let bps = measure_download_bps(port, 200_000).expect("burst should measure");
        assert!(
            bps > 1_000_000.0,
            "rate after a fast burst must not include the idle tail (bps={bps})"
        );
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "probe must give up on the stall quickly, took {:?}",
            start.elapsed()
        );
    }

    /// بدنه قطره‌قطره می‌رسد: اندازه‌گیری باید با پنجرهٔ زمانی تمام شود،
    /// نه اینکه تا EOF/سقف بدنه صبر کند (چند ثانیهٔ اضافهٔ بی‌فایده).
    #[test]
    fn trickle_is_capped_by_measurement_window() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut sock in listener.incoming().flatten() {
                if !fake_handshake(&mut sock) {
                    continue;
                }
                if sock.write_all(OK_HEADERS.as_bytes()).is_err() {
                    continue;
                }
                let chunk = vec![b'x'; 16_384];
                for _ in 0..80 {
                    if sock.write_all(&chunk).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(150));
                }
                let _ = sock.shutdown(std::net::Shutdown::Both);
            }
        });

        let start = Instant::now();
        let bps = measure_download_bps(port, 500_000).expect("trickle should measure");
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "windowed probe must return before the trickle ends, took {:?}",
            start.elapsed()
        );
        // ۱۶KB هر ۱۵۰ms ≈ ۱۰۹KB/s — با تلرانس سخاوتمندانه
        assert!(
            (50_000.0..300_000.0).contains(&bps),
            "trickle rate out of expected band: {bps}"
        );
    }

    /// سرور آپلود ساختگی: هدرها و دقیقاً Content-Length بایت بدنه را
    /// می‌خواند (بایت‌های بدنهٔ هم‌خوانده‌شده با هدر گم نمی‌شوند) و
    /// بعد 200 جواب می‌دهد.
    fn serve_upload(mut sock: std::net::TcpStream) {
        let mut greet = [0u8; 3];
        if sock.read_exact(&mut greet).is_err() {
            return;
        }
        let _ = sock.write_all(&[0x05, 0x00]);
        let mut head = [0u8; 5];
        if sock.read_exact(&mut head).is_err() {
            return;
        }
        let mut rest = vec![0u8; head[4] as usize + 2];
        if sock.read_exact(&mut rest).is_err() {
            return;
        }
        let _ = sock.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
        let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));

        let mut acc = Vec::new();
        let mut buf = [0u8; 4096];
        let header_end = loop {
            match sock.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    acc.extend_from_slice(&buf[..n]);
                    if let Some(pos) = find_header_end(&acc) {
                        break pos;
                    }
                }
                Err(_) => return,
            }
        };
        let header_text = String::from_utf8_lossy(&acc[..header_end]).to_lowercase();
        let content_length: usize = header_text
            .lines()
            .filter_map(|l| l.trim().strip_prefix("content-length:"))
            .next()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        // بخشی از بدنه ممکن است در همان read هدرها رسیده باشد
        let mut remaining = content_length.saturating_sub(acc.len() - header_end);
        let mut sink = [0u8; 8192];
        while remaining > 0 {
            let want = remaining.min(sink.len());
            match sock.read(&mut sink[..want]) {
                Ok(0) => break,
                Ok(n) => remaining -= n,
                Err(_) => break,
            }
        }
        let _ = sock.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
        );
        let _ = sock.shutdown(std::net::Shutdown::Both);
    }

    #[test]
    fn measures_upload_through_fake_socks() {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for sock in listener.incoming().flatten() {
                serve_upload(sock);
            }
        });

        let bps = measure_upload_bps(port, 100_000).expect("upload probe should succeed");
        assert!(bps > 0.0, "upload bps must be positive, got {bps}");
    }

    #[test]
    fn dead_socks_port_fails_upload_cleanly() {
        let port = {
            let l = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
            l.local_addr().unwrap().port()
        };
        let err = measure_upload_bps(port, 1000).unwrap_err();
        assert!(err.starts_with("speed_"), "unexpected error: {err}");
    }

    #[test]
    fn dead_socks_port_fails_cleanly() {
        let port = {
            let l = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
            l.local_addr().unwrap().port()
        };
        let err = measure_download_bps(port, 1000).unwrap_err();
        assert!(err.starts_with("speed_"));
    }

    #[test]
    fn parses_plain_http_urls_only() {
        assert_eq!(
            parse_http_url("http://example.com/path?x=1").unwrap(),
            ("example.com".into(), 80, "/path?x=1".into())
        );
        assert_eq!(
            parse_http_url("http://example.com:8080/").unwrap(),
            ("example.com".into(), 8080, "/".into())
        );
        assert!(parse_http_url("https://example.com/").is_err());
        assert!(parse_http_url("http:///path").is_err());
    }
}
