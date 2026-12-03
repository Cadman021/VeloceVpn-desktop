import { getApiToken } from "./platform.js";

export const API_BASE = "http://127.0.0.1:8000/api/v1";

let cachedToken = null;

async function authHeaders() {
  if (!cachedToken) {
    try {
      cachedToken = await getApiToken();
    } catch {
      cachedToken = null;
    }
  }
  return cachedToken ? { Authorization: `Bearer ${cachedToken}` } : {};
}

// fetch بدون timeout روی کانکشنِ نیم‌باز برای همیشه قفل می‌کند (همان
// «Loading locations...» بی‌نهایت). همه‌ی فراخوانی‌ها از این مسیر می‌گذرند.
function fetchWithTimeout(url, options = {}, timeoutMs = 15000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  return fetch(url, { ...options, signal: controller.signal }).finally(() =>
    clearTimeout(timer),
  );
}

// همه‌ی فراخوانی‌های بک‌اند باید توکن loopback را بفرستند (از موج ۱ امنیتی).
// روی 401 یک بار توکن را تازه می‌کنیم و retry می‌زنیم (چرخش توکن بعد از
// ری‌استارت بک‌اند). ipify بیرونی است و از این مسیر رد نمی‌شود.
async function authedFetch(url, options = {}, timeoutMs = 15000) {
  const merged = {
    ...options,
    headers: { ...(options.headers || {}), ...(await authHeaders()) },
  };
  let res;
  try {
    res = await fetchWithTimeout(url, merged, timeoutMs);
  } catch (err) {
    if (err?.name === "AbortError") {
      const timeoutErr = new Error("request_timeout");
      timeoutErr.status = 0;
      throw timeoutErr;
    }
    throw err;
  }
  if (res.status === 401) {
    try {
      cachedToken = await getApiToken(true);
    } catch {
      cachedToken = null;
    }
    try {
      res = await fetchWithTimeout(
        url,
        {
          ...options,
          headers: {
            ...(options.headers || {}),
            ...(cachedToken ? { Authorization: `Bearer ${cachedToken}` } : {}),
          },
        },
        timeoutMs,
      );
    } catch (err) {
      if (err?.name === "AbortError") {
        const timeoutErr = new Error("request_timeout");
        timeoutErr.status = 0;
        throw timeoutErr;
      }
      throw err;
    }
  }
  return res;
}

async function asJson(res) {
  if (!res.ok) {
    const err = new Error("request_failed");
    err.status = res.status;
    throw err;
  }
  return res.json();
}

export const api = {
  getLocations: () => authedFetch(`${API_BASE}/locations`).then(asJson),

  refreshPing: () =>
    authedFetch(`${API_BASE}/locations/refresh-ping`, { method: "POST" }).then(asJson),

  startProxy: (configId, adblock) =>
    authedFetch(
      `${API_BASE}/proxy/start?config_id=${encodeURIComponent(configId)}&adblock=${adblock}`,
      { method: "POST" },
    ),

  stopProxy: () =>
    authedFetch(`${API_BASE}/proxy/stop`, { method: "POST" }).catch(() => null),

  proxyStatus: () =>
    authedFetch(`${API_BASE}/proxy/status?t=${Date.now()}`, { cache: "no-store" }).then(asJson),

  adblockAvailable: () =>
    authedFetch(`${API_BASE}/adblock/available?t=${Date.now()}`, { cache: "no-store" })
      .then(asJson)
      .then((d) => !!d.available)
      .catch(() => true), // مطمئن نیستیم؛ بذار سرور خودش تصمیم بگیره

  fetchRealIp: () =>
    fetch(`https://api.ipify.org?format=json&t=${Date.now()}`)
      .then(asJson)
      .then((d) => d.ip)
      .catch(() => "Unknown"),

  // نکته‌ی مهم: بدون cache: "no-store" و timestamp، مرورگر توی webview
  // چون URL دقیقاً یکسانه، همون پاسخ اولیه (که همیشه صفر است چون بک‌اند
  // هنوز نمونه‌ی دومی برای محاسبه‌ی delta نداره) رو برای همیشه cache
  // می‌کنه — دقیقاً همون علتِ "روی صفر گیر کردن".
  getSpeed: () =>
    authedFetch(`${API_BASE}/proxy/speed?t=${Date.now()}`, { cache: "no-store" }, 6000).then(asJson),
};
