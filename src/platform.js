// src/platform.js

export const isTauri = () => typeof window !== "undefined" && "__TAURI_METADATA__" in window;
export const isExtension = () => typeof chrome !== "undefined" && !!chrome.runtime?.id;

// ── پروکسی ────────────────────────────────────────────────────────────────
export async function enableSystemProxy(port = 27080, bypassList = [], extra = {}) {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/tauri");
    return invoke("enable_system_proxy", { port, bypassList });
  }
  if (isExtension()) {
    // نیتیو برای start به configId/adblock هم نیاز دارد (بک‌اند مستقیم id
    // را از URL می‌گیرد ولی افزونه همه‌چیز را از کانال نیتیو می‌گذراند).
    const { configId = "", adblock = false } = extra;
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "ENABLE_PROXY", port, bypassList, configId, adblock }, (res) => {
        if (chrome.runtime.lastError) {
          resolve({ success: false, error: chrome.runtime.lastError.message });
        } else {
          resolve(res || { success: true });
        }
      });
    });
  }
  return { success: false, error: "Unsupported platform" };
}

// پینگ TCP — دسکتاپ از Rust و افزونه از نیتیو-هاست (invoke در کروم نیست).
export async function measureProxyPing(rawHost, port = 443) {
  const cleanHost = (rawHost || "")
    .trim()
    .replace(/^https?:\/\//i, "")
    .replace(/\/.*$/, "")
    .split(":")[0];
  if (!cleanHost) throw new Error("no_host");
  const cleanPort = Number(port) || 443;
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/tauri");
    return invoke("measure_ping", { host: cleanHost, port: cleanPort });
  }
  if (isExtension()) {
    const res = await new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "PING", host: cleanHost, port: cleanPort }, (r) => resolve(r));
    });
    if (res && res.success && typeof res.ping === "number") return res.ping;
    throw new Error((res && res.error) || "ping_failed");
  }
  throw new Error("Unsupported platform");
}

export async function disableSystemProxy() {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/tauri");
    return invoke("disable_system_proxy");
  }
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "DISABLE_PROXY" }, (res) => {
        if (chrome.runtime.lastError) {
          resolve({ success: false, error: chrome.runtime.lastError.message });
        } else {
          resolve(res || { success: true });
        }
      });
    });
  }
  return { success: false, error: "Unsupported platform" };
}

export async function getSystemProxyState() {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/tauri");
    return invoke("get_system_proxy_state");
  }
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "GET_PROXY_STATE" }, (res) => {
        resolve({ isActive: !!res?.isActive });
      });
    });
  }
  return { isActive: false };
}

export async function ensureBackendRunning() {
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "ENSURE_BACKEND" }, (res) => {
        resolve(!!res?.success);
      });
    });
  }
  return true;
}

// صبر تا بک‌اند واقعاً سرو بده (نه فقط spawn شده باشد).
// بوت سرد (extract پای‌اینستالر + اسکن AV) ممکن است ده‌ها ثانیه طول بکشد؛
// بدون این انتظار، اولین connect/لود لوکیشن با «Backend is offline» می‌خورد.
// هر پاسخ HTTP (حتی 401) یعنی «زنده است». false = بعد از timeout هنوز مرده.
const API_BASE_URL = "http://127.0.0.1:8000/api/v1";

export async function ensureBackendReady(timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  if (isExtension()) {
    await ensureBackendRunning().catch(() => false);
  }
  while (Date.now() < deadline) {
    try {
      let headers = {};
      try {
        const token = await getApiToken();
        if (token) headers = { Authorization: `Bearer ${token}` };
      } catch {
        /* توکن هنوز نیست؛ بدون هدر پروب کن (401 هم قبوله) */
      }
      const controller = new AbortController();
      const timer = setTimeout(() => controller.abort(), 2500);
      try {
        await fetch(`${API_BASE_URL}/proxy/status?t=${Date.now()}`, {
          cache: "no-store",
          headers,
          signal: controller.signal,
        });
        return true; // هر پاسخی (200 یا 401) = بک‌اند بالا آمده
      } finally {
        clearTimeout(timer);
      }
    } catch {
      /* هنوز بوت نشده؛ ادامه بده */
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  return false;
}

// ── شناسه‌ی افزونه ────────────────────────────────────────────────────────
// ID افزونه از کلید امضای محلی مشتق می‌شود، پس در سورس hard-code نمی‌شود.
// در افزونه از chrome.runtime.id خوانده می‌شود؛ در دسکتاپ scripts/build-extension.mjs
// مقدارش را در VITE_EXTENSION_ID می‌گذارد و scripts/build-desktop.mjs آن را
// به بیلد vite می‌دهد (vite.config.desktop.js هم inline می‌کند).
export function getExtensionId() {
  if (isExtension()) {
    try {
      return chrome?.runtime?.id || null;
    } catch {
      return null;
    }
  }
  // در بیلد دسکتاپ vite این مقدار را inline می‌کند؛ اگر بیلد بدون
  // `npm run build:ext` انجام شده باشد خالی می‌ماند و ثبت نیتیو‌هاست
  // با یک هشدار رد می‌شود (به‌جای رجیستر با ID غلط).
  const id = import.meta.env.VITE_EXTENSION_ID;
  return typeof id === "string" && id.length === 32 ? id : null;
}

// ── توکن احراز هویت بک‌اند (موج ۱ امنیتی) ────────────────────────────────
// بک‌اند توکن را در %APPDATA%/Veloce VPN/api_token نگه می‌دارد؛ دسکتاپ از
// طریق invoke و پاپ‌آپ افزونه از طریق background (نیتیو-هاست) می‌خواند.
let _tauriToken = null;
let _extToken = null;

export async function getApiToken(refresh = false) {
  if (isTauri()) {
    if (!refresh && _tauriToken) return _tauriToken;
    const { invoke } = await import("@tauri-apps/api/tauri");
    // تا ~۱۵ ثانیه صبر می‌کند تا بک‌اند بوت شود و فایل را بسازد
    _tauriToken = await invoke("get_api_token");
    return _tauriToken;
  }
  if (isExtension()) {
    if (!refresh && _extToken) return _extToken;
    const res = await new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "GET_API_TOKEN" }, (r) => resolve(r));
    });
    if (res?.token) {
      _extToken = res.token;
      return _extToken;
    }
    throw new Error("no_token");
  }
  throw new Error("Unsupported platform");
}

// ── ذخیره‌سازی (Storage) ─────────────────────────────────────────────────
export async function storageGet(keys) {
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.storage.local.get(keys, (res) => resolve(res || {}));
    });
  }
  // دسکتاپ: استفاده از localStorage استاندارد
  const result = {};
  const keyArray = Array.isArray(keys) ? keys : [keys];
  keyArray.forEach((k) => {
    const val = localStorage.getItem(k);
    if (val !== null) {
      try {
        result[k] = JSON.parse(val);
      } catch {
        result[k] = val;
      }
    }
  });
  return result;
}

export async function storageSet(dataObj) {
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.storage.local.set(dataObj, () => resolve());
    });
  }
  // دسکتاپ: استفاده از localStorage استاندارد
  Object.entries(dataObj).forEach(([k, v]) => {
    localStorage.setItem(k, JSON.stringify(v));
  });
}

export const platform = {
  enableSystemProxy,
  disableSystemProxy,
  getSystemProxyState,
  getApiToken,
  ensureBackendReady,
  storageGet,
  storageSet,
};