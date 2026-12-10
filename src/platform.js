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

export async function ensureBackendReady() {
  // در معماری جدید بک‌اند محلی وجود ندارد (فاز ۱). در افزونه فقط
  // بررسی می‌کنیم native host زنده است؛ در دسکتاپ همیشه آماده‌ایم.
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ action: "PING" }, (res) => {
        if (chrome.runtime.lastError) resolve(false);
        else resolve(!!res?.success);
      });
    });
  }
  return true;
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

// باز کردن یک لینک بیرونی در مرورگر سیستم. در دسکتاپ از shell.open
// تائوری استفاده می‌کنیم (فقط URLهای http/https پذیرفته می‌شوند)؛ در
// افزونه پنجرهٔ تب جدید کروم.
export async function openExternal(url) {
  if (typeof url !== "string" || !/^https?:\/\//i.test(url)) {
    throw new Error("invalid_url");
  }
  if (isTauri()) {
    const { open } = await import("@tauri-apps/api/shell");
    return open(url);
  }
  if (isExtension()) {
    return new Promise((resolve) => {
      chrome.tabs.create({ url }, () => resolve());
    });
  }
  window.open(url, "_blank", "noopener,noreferrer");
  return undefined;
}

export const platform = {
  enableSystemProxy,
  disableSystemProxy,
  getSystemProxyState,
  ensureBackendReady,
  storageGet,
  storageSet,
  openExternal,
};