//! لایهٔ شبکهٔ مشترک (فاز ۱، کار 1.1)
//!
//! دسکتاپ دیگر sidecar پایتون ندارد؛ خودش فایل‌های استاتیک بک‌اند را
//! fetch می‌کند — همان کاری که اندروید می‌کند. قواعد (رودمپ §۷٫۵):
//! - چند مبدأ به ترتیب ثابت؛ آخرین مبدأ سالم ۱۰ دقیقه ترجیح داده می‌شود.
//! - connect ۴ ثانیه، کل درخواست هر مبدأ ۸ ثانیه.
//! - سقف بایت سخت: پاسخی بزرگ‌تر از حد، وسط خواندن قطع می‌شود.
//! - 404 یک پاسخ قطعی است (برای تشخیص «واریانت adblock وجود ندارد»
//!   از خطای شبکه تفکیک می‌شود).

use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// سقف اندازه بر اساس نقش فایل — همان اعداد قرارداد (رودمپ §۷٫۲)
pub const MAX_CANDIDATES_BYTES: usize = 5_000_000;
pub const MAX_CONFIG_BYTES: usize = 2_000_000;
pub const MAX_SIGNATURE_BYTES: usize = 4_096;

/// مبدأهای سرور پیکربندی، به ترتیب اولویت. مبدأ اصلی همان دامنه‌ای است
/// که کلاینت اندروید استفاده می‌کند؛ Pages آینهٔ عمومی بک‌اند است.
pub const ORIGINS: &[&str] = &[
    "https://api.honeyface.ir",
    "https://cadman021.github.io/0xBack",
];

const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const PER_ORIGIN_TIMEOUT: Duration = Duration::from_secs(8);
const PREFERRED_ORIGIN_TTL: Duration = Duration::from_secs(600);

#[derive(Debug)]
pub enum FetchError {
    /// 404 از همهٔ مبدأها (یا از مبدأِ مبدأ سالم) — پاسخ قطعی سرور
    NotFound { origin: String },
    /// پاسخ از سقف بایت گذشت — وسط خواندن قطع شد
    TooLarge { origin: String, limit: usize },
    Network { origin: String, detail: String },
    /// هیچ مبدأیی جواب نداد؛ جزئیات هر مبدأ برای پیام خطای UI
    Exhausted { attempts: Vec<String> },
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NotFound { origin } => write!(f, "not_found@{origin}"),
            FetchError::TooLarge { origin, limit } => {
                write!(f, "body_too_large@{origin} (limit {limit})")
            }
            FetchError::Network { origin, detail } => {
                write!(f, "network@{origin}: {detail}")
            }
            FetchError::Exhausted { attempts } => write!(f, "all_origins_failed: {attempts:?}"),
        }
    }
}

pub struct Fetched {
    pub bytes: Vec<u8>,
    /// اندیس مبدأ موفق در `ORIGINS` — برای پیام‌های تشخیصی
    pub origin: usize,
}

/// ترجیح مبدأ بین فراخوانی‌ها؛ اگر آخرین مبدأ سالم هنوز معتبر است،
/// همان اول امتحان می‌شود (کاهش تأخیر و جلوگیری از failover اضافه).
static ORIGIN_PREF: Mutex<OriginPreference> = Mutex::new(OriginPreference {
    index: None,
    until: None,
});

struct OriginPreference {
    index: Option<usize>,
    until: Option<Instant>,
}

fn preferred_origin() -> Option<usize> {
    let pref = ORIGIN_PREF.lock().ok()?;
    let valid = pref.until.map(|t| Instant::now() < t).unwrap_or(false);
    if valid {
        pref.index
    } else {
        None
    }
}

fn remember_good_origin(index: usize) {
    if let Ok(mut pref) = ORIGIN_PREF.lock() {
        pref.index = Some(index);
        pref.until = Some(Instant::now() + PREFERRED_ORIGIN_TTL);
    }
}

/// ترتیب امتحان مبدأها: مبدأ ترجیحی اول، بقیه به ترتیب ثابت.
fn origin_order(preferred: Option<usize>) -> Vec<usize> {
    match preferred {
        Some(i) if i < ORIGINS.len() => {
            (i..ORIGINS.len()).chain(0..i).collect()
        }
        _ => (0..ORIGINS.len()).collect(),
    }
}

pub fn join_url(origin: &str, path: &str) -> String {
    format!("{}/{}", origin.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// fetch یک مسیر از مبدأهای شناخته‌شده، با سقف بایت و timeout.
/// باید از `spawn_blocking` صدا زده شود (ureq مسدودکننده است).
pub fn fetch_bytes(path: &str, max_bytes: usize) -> Result<Fetched, FetchError> {
    let order = origin_order(preferred_origin());
    let mut attempts: Vec<String> = Vec::new();

    for idx in order {
        let origin = ORIGINS[idx];
        match fetch_from(origin, path, max_bytes) {
            Ok(bytes) => {
                remember_good_origin(idx);
                return Ok(Fetched { bytes, origin: idx });
            }
            Err(err) => attempts.push(err.to_string()),
        }
    }
    Err(FetchError::Exhausted { attempts })
}

fn fetch_from(origin: &str, path: &str, max_bytes: usize) -> Result<Vec<u8>, FetchError> {
    let url = join_url(origin, path);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout(PER_ORIGIN_TIMEOUT)
        .redirects(2)
        .user_agent("veloce-desktop")
        .build();

    let resp = match agent.get(&url).call() {
        Ok(resp) => resp,
        Err(ureq::Error::Status(code, _)) if code == 404 => {
            return Err(FetchError::NotFound {
                origin: origin.to_string(),
            })
        }
        Err(ureq::Error::Status(code, _)) => {
            return Err(FetchError::Network {
                origin: origin.to_string(),
                detail: format!("http status {code}"),
            })
        }
        Err(e) => {
            return Err(FetchError::Network {
                origin: origin.to_string(),
                detail: e.to_string(),
            })
        }
    };

    // سقف بایت روی خودِ خواندن اعمال می‌شود؛ پاسخ حیله‌گرِ بدون
    // Content-Length هم نمی‌تواند از حد بگذرد.
    let mut reader = resp.into_reader().take((max_bytes + 1) as u64);
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf).map_err(|e| FetchError::Network {
        origin: origin.to_string(),
        detail: format!("read failed: {e}"),
    })?;

    if buf.len() > max_bytes {
        return Err(FetchError::TooLarge {
            origin: origin.to_string(),
            limit: max_bytes,
        });
    }
    if buf.is_empty() {
        return Err(FetchError::Network {
            origin: origin.to_string(),
            detail: "empty body".into(),
        });
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_url_trims_slashes() {
        assert_eq!(
            join_url("https://example.com/", "/api/v1/candidates.json"),
            "https://example.com/api/v1/candidates.json"
        );
        assert_eq!(join_url("https://example.com", "api/v1/health.json"), "https://example.com/api/v1/health.json");
    }

    #[test]
    fn origin_order_starts_with_preferred() {
        assert_eq!(origin_order(None), vec![0, 1]);
        assert_eq!(origin_order(Some(0)), vec![0, 1]);
        // مبدأ ترجیحی اول، بعد بقیه به ترتیب ثابت
        assert_eq!(origin_order(Some(1)), vec![1, 0]);
        // اندیس نامعتبر = بدون ترجیح
        assert_eq!(origin_order(Some(9)), vec![0, 1]);
    }
}
