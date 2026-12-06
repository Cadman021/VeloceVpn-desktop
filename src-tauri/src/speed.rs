//! اندازه‌گیری سرعت دانلود از داخل تونل (فاز ۱، کار 1.6)
//!
//! بک‌اند قدیمی عدد سرعت می‌داد؛ حالا خودمان می‌سنجیم: یک کلاینت
//! SOCKS5 مینیمال (بدون وابستگی) به پورت محلیِ xray وصل می‌شود و یک
//! فایل مشخص را با HTTP ساده دانلود می‌کند. نتیجه عدد واقعی «توان
//! دانلود از مسیر تونل» است؛ اگر اندازه‌گیری ممکن نشد، null
//! برمی‌گردد (UI صادقانه «—» نشان می‌دهد) — هرگز 0 B/s جعلی.
//!
//! آپلود: فعلاً اندازه‌گیری نمی‌شود (null). سرویس‌های public برای
//! آپلودِ plain-HTTP قابل‌اتکا نیستند؛ در فاز ۲ با probe تفکیک‌شده
//! بازطراحی می‌شود.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const PROBE_DEADLINE: Duration = Duration::from_secs(6);

/// اندازه‌گیری سرعت دانلود: از مسیر SOCKS محلی، یک GET ساده.
/// `payload_bytes` حجم درخواستی از endpoint است.
pub fn measure_download_bps(socks_port: u16, payload_bytes: usize) -> Result<f64, String> {
    // endpointهای plain-HTTP با حجم قابل‌کنترل؛ اولی که جواب داد کافی است
    let targets = [
        format!("http://speed.cloudflare.com/__down?bytes={payload_bytes}"),
        "http://speedtest.tele2.net/1MB.zip".to_string(),
    ];
    let mut last_err = String::from("no_speed_endpoint");
    for url in &targets {
        match download_via_socks(socks_port, url, payload_bytes) {
            Ok(bps) => return Ok(bps),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn download_via_socks(
    socks_port: u16,
    url: &str,
    min_payload_bytes: usize,
) -> Result<f64, String> {
    let (host, port, path) = parse_http_url(url)?;
    let mut stream = socks5_connect(socks_port, &host, port)?;
    stream
        .set_read_timeout(Some(PROBE_DEADLINE))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(4)))
        .map_err(|e| format!("speed_set_timeout: {e}"))?;

    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: veloce-desktop-speed\r\nAccept: */*\r\nConnection: close\r\n\r\n"
    );

    let start = Instant::now();
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("speed_send: {e}"))?;

    // پاسخ را تا EOF می‌خوانیم؛ فقط بایت‌های بدنه شمرده می‌شوند
    let mut buf = [0u8; 16_384];
    let mut header_part = Vec::new();
    let mut in_headers = true;
    let mut body_bytes: u64 = 0;
    loop {
        let n = stream.read(&mut buf).map_err(|e| format!("speed_recv: {e}"))?;
        if n == 0 {
            break; // EOF (Connection: close)
        }
        if in_headers {
            header_part.extend_from_slice(&buf[..n]);
            if let Some(pos) = find_header_end(&header_part) {
                body_bytes += (header_part.len() - pos) as u64;
                in_headers = false;
            }
        } else {
            body_bytes += n as u64;
        }
        // endpoint بدخواه نمی‌تواند ما را برای همیشه مشغول کند: read
        // timeout داریم و کل بدنه از سقف payload هم عبور نمی‌کند.
        if body_bytes > (min_payload_bytes as u64) * 4 {
            break;
        }
    }
    let elapsed = start.elapsed().as_secs_f64();

    if !header_part.is_empty() && in_headers {
        return Err("speed_bad_response".into());
    }
    if body_bytes < (min_payload_bytes * 3 / 4) as u64 {
        return Err("speed_short_body".into());
    }
    if elapsed <= 0.0 {
        return Err("speed_zero_elapsed".into());
    }
    Ok(body_bytes as f64 / elapsed)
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
